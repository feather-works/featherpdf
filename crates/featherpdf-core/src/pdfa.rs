//! PDF/A-2b (arquivamento): o que impede, o que dá para corrigir sozinho e a conversão.
//! A verificação cobre as regras que mais reprovam arquivo comum; não substitui um validador
//! completo (veraPDF), e a tela diz isso.

use std::collections::{HashMap, HashSet};

use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

use crate::DocumentoPdf;

/// Como cada regra está no documento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situacao { Ok, Corrige, Impede }

#[derive(Debug, Clone, PartialEq)]
pub struct ItemPdfa { pub regra: &'static str, pub situacao: Situacao, pub detalhe: String }

/// Ações que o PDF/A proíbe (ISO 19005-2, 6.5.1).
const ACOES_PROIBIDAS: &[&[u8]] = &[b"Launch", b"Sound", b"Movie", b"ResetForm", b"ImportData", b"JavaScript", b"Hide", b"SetOCGState", b"Rendition", b"Trans", b"GoTo3DView"];

fn nome<'a>(d: &'a Dictionary, k: &[u8]) -> Option<&'a [u8]> { d.get(k).and_then(Object::as_name).ok() }

/// Os prefixos de nome que o trecho de XML usa (em `<pre:` e em atributos ` pre:x=`) e os que ele declara
/// (`xmlns:pre=`). Ficam de fora os da própria sintaxe: rdf, xml, x e xmlns.
fn prefixos(xml: &str) -> (HashSet<String>, HashSet<String>) {
    let (mut usados, mut declarados) = (HashSet::new(), HashSet::new());
    let b = xml.as_bytes();
    let letra = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.';
    for i in 0..b.len() {
        if !matches!(b[i], b'<' | b' ' | b'\t' | b'\n' | b'\r' | b'/') { continue; }
        let inicio = i + 1;
        let mut j = inicio;
        while j < b.len() && letra(b[j]) { j += 1; }
        if j == inicio || j + 1 >= b.len() || b[j] != b':' || !b[j + 1].is_ascii_alphabetic() { continue; }
        let nome = &xml[inicio..j];
        if nome == "xmlns" {
            let mut k = j + 1;
            while k < b.len() && letra(b[k]) { k += 1; }
            declarados.insert(xml[j + 1..k].to_string());
        } else if !matches!(nome, "rdf" | "xml" | "x") { usados.insert(nome.to_string()); }
    }
    (usados, declarados)
}

/// Os blocos rdf:Description do XMP antigo sem nenhum dos esquemas que o PDF/A reescreve (dc, xmp, pdf, pdfaid): a
/// fatura Factur-X/ZUGFeRD (fx:) e a declaração do esquema dela (pdfaExtension) ficam; sem elas deixava de ser fatura.
// shortcut: bloco que mistura um esquema nosso com outro sai inteiro; separar as propriedades se aparecer relato.
fn descricoes_de_fora(xmp: &str) -> String {
    const NOSSOS: [&str; 4] = ["dc", "xmp", "pdf", "pdfaid"];
    const FECHA: &str = "</rdf:Description>";
    let mut saida = String::new();
    let mut resto = xmp;
    while let Some(i) = resto.find("<rdf:Description") {
        let bloco = &resto[i..];
        // O fim do mesmo nível: um rdf:Description pode ter outros dentro (nas listas do pdfaExtension).
        let (mut nivel, mut p, mut fim) = (0, 0, None);
        loop {
            let abre = bloco[p..].find("<rdf:Description").map(|x| x + p);
            let fecha = bloco[p..].find(FECHA).map(|x| x + p);
            match (abre, fecha) {
                (Some(a), f) if f.is_none_or(|f| a < f) => {
                    let Some(t) = bloco[a..].find('>').map(|t| t + a) else { break };
                    if bloco[..t].ends_with('/') { if nivel == 0 { fim = Some(t + 1); break; } } else { nivel += 1; }
                    p = t + 1;
                }
                (_, Some(f)) => {
                    nivel -= 1;
                    p = f + FECHA.len();
                    if nivel == 0 { fim = Some(p); break; }
                }
                _ => break,
            }
        }
        let Some(fim) = fim else { break };
        // Fica só o bloco que não usa nenhum esquema nosso e declara ele mesmo os prefixos que usa (com o prefixo
        // declarado só na raiz, o bloco solto no XMP novo seria XML inválido).
        let (usados, declarados) = prefixos(&bloco[..fim]);
        if usados.iter().all(|u| !NOSSOS.contains(&u.as_str()) && declarados.contains(u)) { saida += &bloco[..fim]; }
        resto = &bloco[fim..];
    }
    saida
}

fn dicionario<'a>(doc: &'a Document, o: &'a Object) -> Option<&'a Dictionary> {
    match o { Object::Reference(id) => doc.get_dictionary(*id).ok(), o => o.as_dict().ok() }
}

/// Nome do recurso → id, da categoria `cat` (/Font, /XObject) dos dicionários de recursos `recursos`.
fn mapa(doc: &Document, recursos: &[&Dictionary], cat: &[u8]) -> HashMap<Vec<u8>, ObjectId> {
    let mut saida = HashMap::new();
    for r in recursos {
        let Some(d) = r.get(cat).ok().and_then(|f| dicionario(doc, f)) else { continue };
        for (k, v) in d.iter() { if let Ok(id) = v.as_reference() { saida.entry(k.clone()).or_insert(id); } }
    }
    saida
}

/// O que [`fontes_visiveis`] leu: fontes com texto visível, fontes usadas (visível ou não) e os objetos
/// percorridos (páginas, nós, recursos e formas desenhadas), cujas fontes sem uso são sobra.
struct Leitura { visiveis: HashSet<ObjectId>, vistas: HashSet<ObjectId>, percorridos: HashSet<ObjectId> }

/// Segue o conteúdo e, por `Do`, as formas (Form XObject) que ele desenha, com os recursos delas ou os
/// herdados de quem desenha. shortcut: aparências de anotação não são lidas (as fontes delas contam como citadas fora).
fn ler_conteudo(doc: &Document, ops: &[lopdf::content::Operation], fontes: &HashMap<Vec<u8>, ObjectId>,
    xobjetos: &HashMap<Vec<u8>, ObjectId>, nivel: u8, l: &mut Leitura) {
    let (mut fonte, mut modo, mut pilha) = (None::<ObjectId>, 0i64, Vec::new());
    for op in ops {
        match op.operator.as_str() {
            "q" => pilha.push((fonte, modo)),
            "Q" => if let Some((f, m)) = pilha.pop() { fonte = f; modo = m },
            "Tf" => fonte = op.operands.first().and_then(|o| o.as_name().ok()).and_then(|n| fontes.get(n).copied()),
            "Tr" => modo = op.operands.first().and_then(|o| o.as_i64().ok()).unwrap_or(0),
            "Tj" | "TJ" | "'" | "\"" => if let Some(f) = fonte {
                l.vistas.insert(f);
                if modo != 3 { l.visiveis.insert(f); }
            },
            "Do" if nivel < 12 => {
                let Some(id) = op.operands.first().and_then(|o| o.as_name().ok()).and_then(|n| xobjetos.get(n).copied()) else { continue };
                if !l.percorridos.insert(id) { continue; }
                let Ok(s) = doc.get_object(id).and_then(Object::as_stream) else { continue };
                if nome(&s.dict, b"Subtype") != Some(b"Form") { continue; }
                let proprios = s.dict.get(b"Resources").ok().and_then(|r| doc.dereference(r).ok());
                if let Some((Some(rid), _)) = proprios { l.percorridos.insert(rid); }
                let proprios = proprios.and_then(|(_, r)| r.as_dict().ok());
                let (f, x) = match proprios { Some(r) => (mapa(doc, &[r], b"Font"), mapa(doc, &[r], b"XObject")), None => (fontes.clone(), xobjetos.clone()) };
                let conteudo = s.decompressed_content().unwrap_or_else(|_| s.content.clone());
                match lopdf::content::Content::decode(&conteudo) {
                    Ok(c) => ler_conteudo(doc, &c.operations, &f, &x, nivel + 1, l),
                    // Forma ilegível: as fontes dela contam como visíveis.
                    Err(_) => { l.vistas.extend(f.values()); l.visiveis.extend(f.values()); }
                }
            }
            _ => {}
        }
    }
}

/// Fontes usadas no conteúdo das páginas (e das formas que elas desenham) com texto visível (modo diferente de 3).
fn fontes_visiveis(doc: &Document) -> Leitura {
    let mut l = Leitura { visiveis: HashSet::new(), vistas: HashSet::new(), percorridos: HashSet::new() };
    l.percorridos.extend(doc.objects.iter().filter(|(_, o)| o.as_dict().is_ok_and(|d| nome(d, b"Type") == Some(b"Pages"))).map(|(id, _)| *id));
    for pagina in doc.get_pages().into_values() {
        l.percorridos.insert(pagina);
        let Ok((direto, ids)) = crate::objetos::recursos_da_pagina(doc, pagina) else { continue };
        l.percorridos.extend(ids.iter().copied());
        let recursos: Vec<&Dictionary> = direto.into_iter().chain(ids.iter().filter_map(|id| doc.get_dictionary(*id).ok())).collect();
        let (fontes, xobjetos) = (mapa(doc, &recursos, b"Font"), mapa(doc, &recursos, b"XObject"));
        match crate::objetos::conteudo_da_pagina(doc, pagina, crate::TETO_FLUXO) {
            Ok(c) => ler_conteudo(doc, &c.operations, &fontes, &xobjetos, 0, &mut l),
            // Página ilegível: todas as fontes dela contam como visíveis.
            Err(_) => { l.vistas.extend(fontes.values()); l.visiveis.extend(fontes.values()); }
        }
    }
    l
}

/// Fontes citadas por algum dicionário /Font de recursos (as soltas, que a gravação descarta, não contam).
fn fontes_citadas(doc: &Document) -> HashSet<ObjectId> { citadas_exceto(doc, &HashSet::new()) }

fn citadas_exceto(doc: &Document, fora: &HashSet<ObjectId>) -> HashSet<ObjectId> {
    let mut saida = HashSet::new();
    for (id, o) in &doc.objects {
        if fora.contains(id) { continue; }
        let d = match o { Object::Stream(s) => &s.dict, Object::Dictionary(d) => d, _ => continue };
        // O /Font vem no próprio dicionário de recursos ou no /Resources (direto ou por referência) da página/forma.
        let recursos = d.get(b"Resources").ok().and_then(|r| dicionario(doc, r));
        for r in std::iter::once(d).chain(recursos) {
            let Some(fontes) = r.get(b"Font").ok().and_then(|f| dicionario(doc, f)) else { continue };
            saida.extend(fontes.iter().filter_map(|(_, v)| v.as_reference().ok()));
        }
    }
    saida
}

/// O descritor da fonte (no Type0, o da descendente) tem programa embutido.
fn embutida(doc: &Document, fonte: &Dictionary) -> bool {
    if nome(fonte, b"Subtype") == Some(b"Type3") { return true; }
    let alvo = if nome(fonte, b"Subtype") == Some(b"Type0") {
        // O vetor pode vir por referência (`/DescendantFonts 12 0 R`), comum nas fontes de subconjunto.
        fonte.get(b"DescendantFonts").ok().and_then(|o| doc.dereference(o).ok()).and_then(|(_, o)| o.as_array().ok())
            .and_then(|a| a.first()).and_then(|d| dicionario(doc, d))
    } else { Some(fonte) };
    alvo.and_then(|f| f.get(b"FontDescriptor").ok()).and_then(|d| dicionario(doc, d))
        .is_some_and(|d| [&b"FontFile"[..], b"FontFile2", b"FontFile3"].iter().any(|k| d.has(k)))
}

/// Algum ponto do arquivo pinta com CMYK do dispositivo (o perfil de saída que entra é RGB).
fn usa_cmyk(doc: &Document) -> bool {
    // Também `[/Indexed /DeviceCMYK …]` e afins: o nome dentro de um vetor.
    let em_espaco = |o: &Object| match o {
        Object::Name(n) => n == b"DeviceCMYK",
        Object::Array(a) => a.iter().any(|x| matches!(x, Object::Name(n) if n == b"DeviceCMYK")),
        _ => false,
    };
    let pinta_cmyk = |bytes: &[u8]| crate::objetos::decodificar(bytes)
        .map_or(true, |c| c.operations.iter().any(pinta_em_cmyk));
    let nos_objetos = doc.objects.values().any(|o| {
        let d = match o { Object::Stream(s) => &s.dict, Object::Dictionary(d) => d, _ => return false };
        d.get(b"ColorSpace").is_ok_and(em_espaco) || d.get(b"CS").is_ok_and(em_espaco)
            || d.get(b"ColorSpace").and_then(Object::as_dict).is_ok_and(|cs| cs.iter().any(|(_, v)| em_espaco(v)))
            // Form XObject (logotipo) pinta como uma página.
            || matches!(o, Object::Stream(s) if nome(d, b"Subtype") == Some(b"Form")
                && pinta_cmyk(&s.decompressed_content_with_limit(crate::TETO_FLUXO).unwrap_or_else(|_| s.content.clone())))
    });
    nos_objetos || doc.get_pages().into_values().any(|p| {
        // Página que não dá para ler conta como CMYK: não se promete PDF/A sem olhar.
        crate::objetos::conteudo_da_pagina(doc, p, crate::TETO_FLUXO)
            .map_or(true, |c| c.operations.iter().any(pinta_em_cmyk))
    })
}

/// `k`/`K`, ou `cs`/`CS` com `/DeviceCMYK` direto (o nome nos recursos já é visto no /ColorSpace).
fn pinta_em_cmyk(op: &lopdf::content::Operation) -> bool {
    match op.operator.as_str() {
        "k" | "K" => true,
        "cs" | "CS" => op.operands.first().and_then(|o| o.as_name().ok()) == Some(b"DeviceCMYK"),
        _ => false,
    }
}

fn anotacoes(doc: &Document) -> Vec<ObjectId> {
    // `/Annots 12 0 R` (lista por referência) também.
    doc.get_pages().into_values().filter_map(|p| doc.dereference(doc.get_dictionary(p).ok()?.get(b"Annots").ok()?).ok()?.1.as_array().ok().cloned())
        .flatten().filter_map(|a| a.as_reference().ok()).collect()
}

/// Ação (ou cadeia /Next) proibida no PDF/A.
fn acao_proibida(doc: &Document, o: &Object) -> bool {
    // Laço com teto: `/Next` em ciclo (10 → 11 → 10) estourava a pilha e derrubava o app.
    let mut fila = vec![o];
    for _ in 0..1000 {
        let Some(o) = fila.pop() else { return false };
        let Some(d) = dicionario(doc, o) else { continue };
        if nome(d, b"S").is_some_and(|s| ACOES_PROIBIDAS.contains(&s)) { return true; }
        match d.get(b"Next") {
            Ok(Object::Array(v)) => fila.extend(v.iter()),
            Ok(n) => fila.push(n),
            Err(_) => {}
        }
    }
    true
}

/// "D:20261019143000-03'00'" → "2026-10-19T14:30:00-03:00" (o par que o Info e o XMP precisam ter igual).
fn data_iso(pdf: &str) -> Option<String> {
    let s = pdf.strip_prefix("D:").unwrap_or(pdf);
    let num = |a: usize, b: usize, padrao: &str| s.get(a..b).filter(|t| t.chars().all(|c| c.is_ascii_digit())).unwrap_or(padrao).to_string();
    s.get(0..4).filter(|t| t.chars().all(|c| c.is_ascii_digit()))?;
    let fuso = match s.get(14..15) {
        Some("Z") | None => "Z".to_string(),
        Some(sinal @ ("+" | "-")) => format!("{sinal}{}:{}", num(15, 17, "00"), num(18, 20, "00")),
        _ => return None,
    };
    Some(format!("{}-{}-{}T{}:{}:{}{fuso}", num(0, 4, "0000"), num(4, 6, "01"), num(6, 8, "01"), num(8, 10, "00"), num(10, 12, "00"), num(12, 14, "00")))
}

use crate::propriedades::{objeto_texto, texto as texto_pdf};
use crate::xml;


/// Especificação de arquivo escrita direto dentro de outro objeto (na árvore de nomes, no /FS de um comentário)
/// vira objeto próprio: o /AF só aceita referências.
fn promover_especificacoes(doc: &mut Document) {
    fn trocar(o: &mut Object, prox: &mut u32, novos: &mut Vec<(ObjectId, Object)>) {
        match o {
            Object::Dictionary(d) if d.has(b"EF") => {
                let id = (*prox, 0);
                *prox += 1;
                novos.push((id, std::mem::replace(o, Object::Reference(id))));
            }
            Object::Dictionary(d) => d.iter_mut().for_each(|(_, v)| trocar(v, prox, novos)),
            Object::Array(a) => a.iter_mut().for_each(|v| trocar(v, prox, novos)),
            _ => {}
        }
    }
    let mut prox = doc.max_id + 1;
    let mut novos = Vec::new();
    for o in doc.objects.values_mut() {
        // O próprio objeto pode ser a especificação: só o que está dentro dele é trocado.
        match o {
            Object::Dictionary(d) => d.iter_mut().for_each(|(_, v)| trocar(v, &mut prox, &mut novos)),
            Object::Stream(s) => s.dict.iter_mut().for_each(|(_, v)| trocar(v, &mut prox, &mut novos)),
            Object::Array(a) => a.iter_mut().for_each(|v| trocar(v, &mut prox, &mut novos)),
            _ => {}
        }
    }
    doc.max_id = prox - 1;
    doc.objects.extend(novos);
}

/// PDF/A-3: cada arquivo embutido ganha relação (/AFRelationship), tipo (/Subtype) e data (/Params), e
/// entra no /AF do catálogo.
fn preparar_anexos_pdfa3(doc: &mut Document, agora_pdf: &str) {
    // Só os anexos que o arquivo ainda cita: um removido (ou de página excluída) fica solto até a gravação, e
    // pô-lo no /AF o traria de volta.
    crate::podar(doc);
    promover_especificacoes(doc);
    let especificacoes: Vec<ObjectId> = doc.objects.iter()
        .filter(|(_, o)| o.as_dict().is_ok_and(|d| d.has(b"EF") && nome(d, b"Type").is_none_or(|t| t == b"Filespec")))
        .map(|(id, _)| *id).collect();
    for &id in &especificacoes {
        let Ok(d) = doc.get_dictionary_mut(id) else { continue };
        if !d.has(b"AFRelationship") { d.set("AFRelationship", "Unspecified"); }
        if !d.has(b"UF") { if let Ok(f) = d.get(b"F").cloned() { d.set("UF", f); } }
        let fluxo = d.get(b"EF").ok().and_then(|ef| ef.as_dict().ok()).and_then(|ef| ef.get(b"F").ok()).and_then(|f| f.as_reference().ok());
        // /Params por referência: completa o objeto dele (tamanho e checksum ficam).
        let params_ref = fluxo.and_then(|f| doc.get_object(f).ok()).and_then(|o| o.as_stream().ok())
            .and_then(|s| s.dict.get(b"Params").ok()).and_then(|p| p.as_reference().ok());
        if let Some(Ok(p)) = params_ref.map(|r| doc.get_dictionary_mut(r)) {
            if !p.has(b"ModDate") { p.set("ModDate", Object::string_literal(agora_pdf)); }
        }
        if let Some(Ok(s)) = fluxo.map(|f| doc.get_object_mut(f).and_then(Object::as_stream_mut)) {
            if !s.dict.has(b"Subtype") { s.dict.set("Subtype", Object::Name(b"application/octet-stream".to_vec())); }
            match s.dict.get_mut(b"Params") {
                Ok(Object::Dictionary(p)) => if !p.has(b"ModDate") { p.set("ModDate", Object::string_literal(agora_pdf)); },
                Ok(Object::Reference(_)) => {}
                _ => s.dict.set("Params", dictionary! { "ModDate" => Object::string_literal(agora_pdf) }),
            }
        }
    }
    // O /AF que já existia fica; entram as que faltam.
    let mut af: Vec<Object> = doc.catalog().ok().and_then(|c| c.get(b"AF").ok()).and_then(|o| doc.dereference(o).ok())
        .and_then(|(_, o)| o.as_array().ok().cloned()).unwrap_or_default();
    for id in especificacoes { if !af.iter().any(|o| o.as_reference().ok() == Some(id)) { af.push(Object::Reference(id)); } }
    if let Ok(c) = doc.catalog_mut() { if !af.is_empty() { c.set("AF", af); } }
}

impl DocumentoPdf {
    pub fn verificar_pdfa(&self) -> Vec<ItemPdfa> { self.verificar_pdfa_parte(2) }

    /// Verificação para PDF/A-2b (`parte` 2) ou PDF/A-3b (3, que guarda os anexos).
    pub fn verificar_pdfa_parte(&self, parte: u8) -> Vec<ItemPdfa> {
        let doc = &self.documento;
        let mut v = Vec::new();
        let mut item = |regra, situacao, detalhe: String| v.push(ItemPdfa { regra, situacao, detalhe });

        // O lopdf tira o /Encrypt do trailer ao abrir: sem o tem_senha, o PDF/A sairia sem senha e sem aviso.
        let criptografado = doc.trailer.has(b"Encrypt") || self.tem_senha();
        item("Sem senha nem criptografia", if criptografado { Situacao::Impede } else { Situacao::Ok },
            if criptografado { "Tire a proteção em Proteger antes.".into() } else { String::new() });

        let Leitura { visiveis, vistas, percorridos } = fontes_visiveis(doc);
        let citadas = fontes_citadas(doc);
        let citadas_fora = citadas_exceto(doc, &percorridos);
        let mut faltam: Vec<String> = doc.objects.iter()
            .filter(|(id, _)| citadas.contains(id))
            .filter_map(|(id, o)| Some((id, o.as_dict().ok()?)))
            .filter(|(_, d)| nome(d, b"Type") == Some(b"Font") && nome(d, b"Subtype") != Some(b"CIDFontType0") && nome(d, b"Subtype") != Some(b"CIDFontType2"))
            // Não vista: conta se citada fora do que foi lido (aparências, campos, formas que ninguém desenha);
            // citada só pelas páginas e formas lidas e nunca usada é sobra (o PDF em branco do FeatherIO lista as 14 padrão).
            .filter(|(id, d)| !embutida(doc, d) && (visiveis.contains(id) || !vistas.contains(id) && citadas_fora.contains(id)))
            .map(|(_, d)| d.get(b"BaseFont").and_then(Object::as_name).map_or("sem nome".into(), |n| String::from_utf8_lossy(n).into_owned()))
            .collect();
        faltam.sort();
        faltam.dedup();
        item("Todas as fontes embutidas", if faltam.is_empty() { Situacao::Ok } else { Situacao::Impede },
            if faltam.is_empty() { "Texto invisível do OCR não precisa.".into() } else { format!("Não embutidas: {}. Imprimir em PDF de novo, ou OCR com \u{201c}Trocar por texto\u{201d} desligado.", faltam.join(", ")) });

        let cmyk = usa_cmyk(doc);
        item("Cores com perfil", if cmyk { Situacao::Impede } else { Situacao::Corrige },
            if cmyk { "Usa CMYK de impressão sem perfil próprio.".into() } else { "Entra o perfil sRGB como intenção de saída.".into() });

        let lzw = doc.objects.values().any(|o| matches!(o, Object::Stream(s) if s.filters().is_ok_and(|f| f.iter().any(|x| x == b"LZWDecode"))));
        item("Sem compressão LZW", if lzw { Situacao::Corrige } else { Situacao::Ok }, if lzw { "Recomprime em Flate.".into() } else { String::new() });

        let anexos = doc.catalog().ok().and_then(|c| c.get(b"Names").ok()).and_then(|n| dicionario(doc, n)).is_some_and(|n| n.has(b"EmbeddedFiles"))
            || anotacoes(doc).iter().any(|a| doc.get_dictionary(*a).is_ok_and(|d| nome(d, b"Subtype") == Some(b"FileAttachment")));
        if parte == 3 {
            item("Anexos descritos", if anexos { Situacao::Corrige } else { Situacao::Ok }, if anexos { "Os anexos ficam, com tipo e relação (PDF/A-3).".into() } else { String::new() });
        } else {
            item("Sem anexos", if anexos { Situacao::Corrige } else { Situacao::Ok }, if anexos { "Os anexos saem (o PDF/A-3b os guarda).".into() } else { String::new() });
        }

        let js = doc.catalog().ok().and_then(|c| c.get(b"Names").ok()).and_then(|n| dicionario(doc, n)).is_some_and(|n| n.has(b"JavaScript"))
            || doc.objects.values().any(|o| {
                let Ok(d) = o.as_dict() else { return false };
                d.has(b"AA") || d.get(b"A").is_ok_and(|a| acao_proibida(doc, a)) || d.get(b"OpenAction").is_ok_and(|a| acao_proibida(doc, a))
            });
        item("Sem JavaScript nem ações automáticas", if js { Situacao::Corrige } else { Situacao::Ok }, if js { "Scripts e ações proibidas saem.".into() } else { String::new() });

        let sem_aparencia = anotacoes(doc).iter().filter(|a| doc.get_dictionary(**a).is_ok_and(|d| {
            !matches!(nome(d, b"Subtype"), Some(b"Popup" | b"Link")) && !d.has(b"AP")
                && !d.get(b"Rect").and_then(Object::as_array).is_ok_and(|r| r.len() == 4 && r[0].as_float().ok() == r[2].as_float().ok())
        })).count();
        item("Anotações com aparência própria", if sem_aparencia > 0 { Situacao::Impede } else { Situacao::Ok },
            if sem_aparencia > 0 { format!("{sem_aparencia} anotação(ões) ou campo(s) sem desenho próprio.") } else { String::new() });

        let bandeiras = anotacoes(doc).iter().any(|a| doc.get_dictionary(*a).is_ok_and(|d| {
            nome(d, b"Subtype") != Some(b"Popup") && d.get(b"F").and_then(Object::as_i64).map_or(true, |f| f & 4 == 0 || f & 0b100011 != 0)
        }));
        let midia = anotacoes(doc).iter().filter(|a| doc.get_dictionary(**a).is_ok_and(|d|
            matches!(nome(d, b"Subtype"), Some(b"Screen" | b"Movie" | b"Sound" | b"3D" | b"RichMedia")))).count();
        item("Sem vídeo, som nem 3D", if midia > 0 { Situacao::Impede } else { Situacao::Ok },
            if midia > 0 { format!("{midia} anotação(ões) de mídia (vídeo, som ou 3D): o PDF/A não aceita.") } else { String::new() });

        item("Anotações imprimíveis", if bandeiras { Situacao::Corrige } else { Situacao::Ok }, if bandeiras { "Marca \u{201c}imprimir\u{201d} nelas.".into() } else { String::new() });

        let versao = doc.version.as_str() > "1.7";
        item("Versão até PDF 1.7", if versao { Situacao::Corrige } else { Situacao::Ok }, if versao { format!("Está em {}.", doc.version) } else { String::new() });

        item("Identificação e metadados XMP", Situacao::Corrige, format!("Grava o XMP de PDF/A-{parte}b e o ID do arquivo."));
        v
    }

    /// Converte para PDF/A-2b se nada impedir; `icc` é o perfil sRGB da intenção de saída.
    pub fn converter_pdfa(&mut self, icc: &[u8]) -> Result<(), String> { self.converter_pdfa_parte(icc, 2) }

    /// Anotação e campo escondidos (Hidden, NoView; seção condicional de formulário, carimbo oculto): o PDF/A
    /// pede todas visíveis e imprimíveis, e mostrá-las cobriria o resto da página. Saem do arquivo.
    fn tirar_escondidas(&mut self) {
        let mut campos = HashSet::new();
        for (_, pg) in self.documento.get_pages() {
            let lista = self.lista_anotacoes(pg);
            let escondida = |o: &Object| o.as_reference().ok().and_then(|r| self.documento.get_dictionary(r).ok())
                .is_some_and(|d| nome(d, b"Subtype") != Some(b"Popup") && d.get(b"F").and_then(Object::as_i64).unwrap_or(0) & 0b100010 != 0);
            let (sai, fica): (Vec<Object>, Vec<Object>) = lista.into_iter().partition(escondida);
            if sai.is_empty() { continue; }
            for r in sai.iter().filter_map(|o| o.as_reference().ok()) {
                if self.documento.get_dictionary(r).ok().and_then(|d| nome(d, b"Subtype")) == Some(b"Widget") { campos.insert(r); }
            }
            if let Ok(d) = self.documento.get_dictionary_mut(pg) { d.set("Annots", fica); }
        }
        if !campos.is_empty() { self.tirar_campos(&campos); }
    }

    /// Converte para PDF/A-2b (`parte` 2: os anexos saem) ou PDF/A-3b (3: os anexos ficam, descritos).
    pub fn converter_pdfa_parte(&mut self, icc: &[u8], parte: u8) -> Result<(), String> {
        let parte = if parte == 3 { 3 } else { 2 };
        if let Some(i) = self.verificar_pdfa_parte(parte).into_iter().find(|i| i.situacao == Situacao::Impede) {
            return Err(format!("{}: {}", i.regra, i.detalhe));
        }
        // O PDF/A tira o /NeedAppearances: campo preenchido por site ou pdftk (só o /V) sairia vazio.
        self.aparencias_antes_de_achatar()?;
        self.tirar_escondidas();
        let doc = &mut self.documento;
        if doc.version.as_str() > "1.7" { doc.version = "1.7".into(); }

        crate::otimizar::lzw_para_flate(doc, true)?;
        if parte == 2 { crate::otimizar::tirar_anexos(doc); }
        // Scripts, ações automáticas e ações proibidas.
        // Ação que é ou encadeia (por /Next, também dentro do /A de um link) uma proibida. A própria
        // proibida (ou um vetor /Next) sai inteira; uma permitida (URI, GoTo) fica e perde só o /Next.
        let mut ruins: Vec<(ObjectId, &'static [u8], bool)> = Vec::new();
        for (id, o) in &doc.objects {
            let Ok(d) = o.as_dict() else { continue };
            for k in [&b"A"[..], b"OpenAction", b"Next"] {
                let Ok(v) = d.get(k) else { continue };
                if !acao_proibida(doc, v) { continue; }
                let propria = matches!(v, Object::Array(_)) || dicionario(doc, v).and_then(|a| nome(a, b"S")).is_some_and(|s| ACOES_PROIBIDAS.contains(&s));
                ruins.push((*id, k, propria));
            }
        }
        for o in doc.objects.values_mut() {
            let d = match o { Object::Dictionary(d) => d, Object::Stream(s) => &mut s.dict, _ => continue };
            d.remove(b"AA");
        }
        for (id, k, propria) in ruins {
            let Ok(d) = doc.get_object_mut(id).and_then(Object::as_dict_mut) else { continue };
            if propria { d.remove(k); continue; }
            // Embutida: o /Next dela sai aqui. Por referência: o objeto da ação tem o próprio /Next na lista.
            if let Ok(Object::Dictionary(a)) = d.get_mut(k) { a.remove(b"Next"); }
        }
        if let Some(Ok(id)) = doc.catalog().ok().and_then(|c| c.get(b"Names").ok()).map(|n| n.as_reference()) {
            if let Ok(n) = doc.get_dictionary_mut(id) { n.remove(b"JavaScript"); }
        } else if let Ok(n) = doc.catalog_mut().and_then(|c| c.get_mut(b"Names")).and_then(Object::as_dict_mut) {
            n.remove(b"JavaScript");
        }
        if let Some(form) = doc.catalog().ok().and_then(|c| c.get(b"AcroForm").ok()).and_then(|f| f.as_reference().ok()) {
            if let Ok(f) = doc.get_dictionary_mut(form) { f.remove(b"NeedAppearances"); }
        } else if let Ok(f) = doc.catalog_mut().and_then(|c| c.get_mut(b"AcroForm")).and_then(Object::as_dict_mut) {
            f.remove(b"NeedAppearances");
        }
        // Anotação imprimível e visível.
        for a in anotacoes(doc) {
            if let Ok(d) = doc.get_dictionary_mut(a) {
                if nome(d, b"Subtype") == Some(b"Popup") { continue; }
                let f = d.get(b"F").and_then(Object::as_i64).unwrap_or(0);
                d.set("F", (f | 4) & !0b100011);
            }
        }
        // Intenção de saída sRGB.
        let perfil = doc.add_object(Stream::new(dictionary! { "N" => 3 }, icc.to_vec()));
        let intencao = doc.add_object(dictionary! {
            "Type" => "OutputIntent", "S" => "GTS_PDFA1", "OutputConditionIdentifier" => Object::string_literal("sRGB IEC61966-2.1"),
            "Info" => Object::string_literal("sRGB IEC61966-2.1"), "DestOutputProfile" => perfil,
        });
        // Info e XMP com os mesmos valores.
        let info_id = doc.trailer.get(b"Info").and_then(Object::as_reference).ok();
        let info = info_id.and_then(|id| doc.get_dictionary(id).ok()).cloned().unwrap_or_default();
        let campo = |k: &[u8]| info.get(k).ok().and_then(texto_pdf).filter(|t| !t.trim().is_empty());
        let (titulo, autor, assunto) = (campo(b"Title"), campo(b"Author"), campo(b"Subject"));
        // Palavras-chave e programa de origem também passam (antes saíam do PDF/A sem aviso).
        let (chaves, criador) = (campo(b"Keywords"), campo(b"Creator"));
        let criado = campo(b"CreationDate").and_then(|d| data_iso(&d).map(|iso| (d, iso)));
        let agora_pdf = crate::anotacoes::data_pdf();
        let agora_iso = data_iso(&agora_pdf).unwrap_or_default();
        let produtor = "FeatherPDF";
        let mut novo = Dictionary::new();
        let mut extra = String::new();
        if let Some(t) = &titulo { novo.set("Title", Object::string_literal(t.as_str())); extra += &format!("<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:title>", xml(t)); }
        if let Some(t) = &autor { novo.set("Author", Object::string_literal(t.as_str())); extra += &format!("<dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>", xml(t)); }
        if let Some(t) = &assunto { novo.set("Subject", Object::string_literal(t.as_str())); extra += &format!("<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:description>", xml(t)); }
        if let Some(t) = &chaves { novo.set("Keywords", Object::string_literal(t.as_str())); extra += &format!("<pdf:Keywords>{}</pdf:Keywords>", xml(t)); }
        if let Some(t) = &criador { novo.set("Creator", Object::string_literal(t.as_str())); extra += &format!("<xmp:CreatorTool>{}</xmp:CreatorTool>", xml(t)); }
        if let Some((pdf, iso)) = &criado { novo.set("CreationDate", Object::string_literal(pdf.as_str())); extra += &format!("<xmp:CreateDate>{iso}</xmp:CreateDate>"); }
        novo.set("ModDate", Object::string_literal(agora_pdf.as_str()));
        novo.set("Producer", Object::string_literal(produtor));
        // Texto não-ASCII no Info precisa ir em UTF-16 para casar com o XMP.
        for (_, v) in novo.iter_mut() {
            if let Some(t) = texto_pdf(v).filter(|t| !t.is_ascii()) { *v = objeto_texto(&t); }
        }
        let de_fora = doc.catalog().ok().and_then(|c| c.get(b"Metadata").ok())
            .and_then(|m| match m { Object::Reference(r) => doc.get_object(*r).ok(), o => Some(o) }).and_then(|o| o.as_stream().ok())
            .map(|s| descricoes_de_fora(&String::from_utf8_lossy(&s.decompressed_content_with_limit(crate::TETO_FLUXO).unwrap_or_else(|_| s.content.clone()))))
            .unwrap_or_default();
        let xmp = format!(concat!(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?><x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
            "<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
            "xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">",
            "<pdfaid:part>{parte}</pdfaid:part><pdfaid:conformance>B</pdfaid:conformance><pdf:Producer>{produtor}</pdf:Producer>",
            "<xmp:ModifyDate>{agora}</xmp:ModifyDate>{extra}</rdf:Description>{de_fora}</rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"),
            produtor = produtor, agora = agora_iso, extra = extra, parte = parte, de_fora = de_fora);
        let mut fluxo = Stream::new(dictionary! { "Type" => "Metadata", "Subtype" => "XML" }, xmp.into_bytes());
        fluxo.allows_compression = false;
        let metadados = doc.add_object(fluxo);
        let info_novo = doc.add_object(novo);
        doc.trailer.set("Info", info_novo);
        let catalogo = doc.catalog_mut().map_err(|e| e.to_string())?;
        catalogo.set("Metadata", metadados);
        catalogo.set("OutputIntents", vec![Object::Reference(intencao)]);
        if parte == 3 { preparar_anexos_pdfa3(doc, &agora_pdf); }
        // ID do arquivo: dois valores iguais quando não havia.
        if !doc.trailer.has(b"ID") {
            let semente: Vec<u8> = format!("{agora_pdf}{}", doc.objects.len()).bytes().collect();
            let id: Vec<u8> = (0..16).map(|i| semente.iter().enumerate().fold(i as u8, |h, (j, b)| h.wrapping_mul(31).wrapping_add(b ^ j as u8))).collect();
            doc.trailer.set("ID", vec![Object::String(id.clone(), lopdf::StringFormat::Hexadecimal), Object::String(id, lopdf::StringFormat::Hexadecimal)]);
        }
        self.modificado = true;
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Página 1 com "Oi" em Helvetica não embutida, no modo de texto `modo` (3 = invisível).
    fn com_texto(pdf: &mut DocumentoPdf, modo: i64) {
        let doc = &mut pdf.documento;
        let pagina = doc.get_pages()[&1];
        let fonte = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
        let conteudo = doc.add_object(Stream::new(dictionary! {}, format!("BT /F9 12 Tf {modo} Tr 10 10 Td (Oi) Tj ET").into_bytes()));
        let p = doc.get_dictionary_mut(pagina).unwrap();
        p.set("Resources", dictionary! { "Font" => dictionary! { "F9" => fonte } });
        p.set("Contents", conteudo);
    }

    #[test]
    fn fatura_factur_x_continua_fatura_no_pdfa3() {
        let xmp = concat!("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF>",
            "<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>velho</dc:title></rdf:Description>",
            "<rdf:Description rdf:about=\"\" xmlns:pdfaExtension=\"e\"><pdfaExtension:schemas><rdf:Bag><rdf:li>",
            "<rdf:Description><x>dentro</x></rdf:Description></rdf:li></rdf:Bag></pdfaExtension:schemas></rdf:Description>",
            "<rdf:Description rdf:about=\"\" xmlns:fx=\"urn:factur-x\" fx:DocumentType=\"INVOICE\"/>",
            "</rdf:RDF></x:xmpmeta>");
        let fora = descricoes_de_fora(xmp);
        assert!(!fora.contains("velho") && fora.contains("<x>dentro</x></rdf:Description></rdf:li>") && fora.ends_with("fx:DocumentType=\"INVOICE\"/>"), "{fora}");
        assert_eq!(fora.matches("<rdf:Description").count(), 3);
        // Prefixo declarado só na raiz: o bloco sai (solto no XMP novo seria XML inválido), também o dc repetido.
        let raiz = concat!("<rdf:RDF xmlns:dc=\"d\" xmlns:fx=\"f\"><rdf:Description rdf:about=\"\"><dc:title>t</dc:title></rdf:Description>",
            "<rdf:Description rdf:about=\"\" fx:DocumentType=\"INVOICE\"/></rdf:RDF>");
        assert_eq!(descricoes_de_fora(raiz), "");
        // O esquema próprio com uma propriedade dc no meio: sai (o dc ficaria duas vezes).
        assert_eq!(descricoes_de_fora("<rdf:Description xmlns:fx=\"f\" xmlns:dc=\"d\"><fx:A>1</fx:A><dc:title>t</dc:title></rdf:Description>"), "");
        let mut pdf = crate::testes::pdf_teste();
        let m = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "Metadata" }, xmp.as_bytes().to_vec()));
        pdf.documento.catalog_mut().unwrap().set("Metadata", m);
        pdf.converter_pdfa_parte(b"icc", 3).unwrap();
        let novo = pdf.xmp_do_catalogo().unwrap();
        assert!(novo.contains("fx:DocumentType=\"INVOICE\"") && novo.contains("<pdfaid:part>3</pdfaid:part>") && !novo.contains("velho"));
    }

    #[test]
    fn datas_do_pdf_viram_iso() {
        assert_eq!(data_iso("D:20261019143000-03'00'").as_deref(), Some("2026-10-19T14:30:00-03:00"));
        assert_eq!(data_iso("D:2026").as_deref(), Some("2026-01-01T00:00:00Z"));
        assert_eq!(data_iso("lixo"), None);
    }

    #[test]
    fn documento_aberto_com_senha_impede() {
        let p = crate::otimizar::Protecao { senha_abrir: "abre".into(), limitar: None, aes256: true };
        let bytes = crate::testes::pdf_teste().protegido(&p).unwrap();
        let aberto = DocumentoPdf::de_bytes_com_senha(&bytes, None, Some("abre")).unwrap();
        let item = aberto.verificar_pdfa().into_iter().find(|i| i.regra == "Sem senha nem criptografia").unwrap();
        assert!(item.situacao == Situacao::Impede);
    }

    #[test]
    fn escondidas_saem_em_vez_de_aparecer() {
        let mut pdf = crate::testes::pdf_teste();
        pdf.criar_campo(1, [100.0, 700.0, 250.0, 720.0], &crate::CampoNovo::Texto, "Visivel").unwrap();
        pdf.criar_campo(1, [100.0, 600.0, 250.0, 620.0], &crate::CampoNovo::Texto, "Condicional").unwrap();
        let cond = pdf.campos().into_iter().find(|c| c.nome == "Condicional").unwrap();
        pdf.documento.get_dictionary_mut(cond.widget).unwrap().set("F", 2);
        let id = pdf.id_pagina(1).unwrap();
        let carimbo = pdf.documento.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Stamp", "F" => 32, "Rect" => vec![0.into(); 4] });
        let mut lista = pdf.lista_anotacoes(id);
        lista.push(carimbo.into());
        pdf.documento.get_dictionary_mut(id).unwrap().set("Annots", lista);
        pdf.tirar_escondidas();
        let nomes: Vec<String> = pdf.campos().into_iter().map(|c| c.nome).collect();
        assert_eq!(nomes, ["Visivel"]);
        assert_eq!(pdf.lista_anotacoes(id).len(), 1, "o carimbo escondido e o campo condicional saem");
    }

    #[test]
    fn fonte_nao_embutida_impede_e_conversao_grava_xmp() {
        // Helvetica não embutida com texto visível: impede.
        let mut pdf = crate::testes::pdf_teste();
        let mut ocr = pdf.clone();
        com_texto(&mut pdf, 0);
        let i = pdf.verificar_pdfa();
        assert!(i.iter().any(|x| x.regra == "Todas as fontes embutidas" && x.situacao == Situacao::Impede), "{i:?}");
        assert!(pdf.converter_pdfa(b"icc").is_err());
        // Mesmo texto só invisível (camada do OCR): passa e ganha XMP, perfil e ID.
        com_texto(&mut ocr, 3);
        let info = ocr.documento.add_object(dictionary! { "Keywords" => Object::string_literal("contrato; 2026"), "Creator" => Object::string_literal("Writer") });
        ocr.documento.trailer.set("Info", info);
        ocr.converter_pdfa(b"icc").unwrap();
        let bytes = ocr.serializar().unwrap();
        let texto = String::from_utf8_lossy(&bytes);
        assert!(texto.contains("<pdfaid:part>2</pdfaid:part>") && texto.contains("GTS_PDFA1"));
        assert!(texto.contains("<pdf:Keywords>contrato; 2026</pdf:Keywords>") && texto.contains("<xmp:CreatorTool>Writer</xmp:CreatorTool>"));
        let lido = DocumentoPdf::de_bytes(&bytes, None).unwrap();
        assert!(lido.documento.trailer.has(b"ID") && lido.documento.version.as_str() <= "1.7");
    }

    #[test]
    fn type0_com_descendentes_por_referencia_conta_como_embutida() {
        let mut pdf = crate::testes::pdf_teste();
        let doc = &mut pdf.documento;
        let programa = doc.add_object(lopdf::Stream::new(dictionary! {}, vec![0; 8]));
        let descritor = doc.add_object(dictionary! { "Type" => "FontDescriptor", "FontName" => "ABCDEF+Calibri", "FontFile2" => programa });
        let cid = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "ABCDEF+Calibri", "FontDescriptor" => descritor });
        let vetor = doc.add_object(vec![Object::Reference(cid)]);
        let fonte = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "ABCDEF+Calibri", "Encoding" => "Identity-H", "DescendantFonts" => vetor });
        let pagina = doc.get_pages()[&1];
        let conteudo = doc.add_object(lopdf::Stream::new(dictionary! {}, b"BT /F1 9 Tf <0001> Tj ET".to_vec()));
        let p = doc.get_dictionary_mut(pagina).unwrap();
        p.set("Resources", dictionary! { "Font" => dictionary! { "F1" => fonte } });
        p.set("Contents", conteudo);
        assert!(!pdf.verificar_pdfa().iter().any(|i| i.regra == "Todas as fontes embutidas" && i.situacao == Situacao::Impede));
    }

    #[test]
    fn fonte_desenhada_por_forma_impede() {
        let impede = |p: &DocumentoPdf| p.verificar_pdfa().iter().any(|i| i.regra == "Todas as fontes embutidas" && i.situacao == Situacao::Impede);
        for herdada in [false, true] {
            let mut pdf = crate::testes::pdf_teste();
            let doc = &mut pdf.documento;
            let fonte = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
            // (a) o mesmo /Resources por referência na página e na forma; (b) forma sem /Resources, herdando os da página.
            let recursos = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => fonte } });
            let mut d = dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 100.into(), 100.into()] };
            if !herdada { d.set("Resources", recursos); }
            let forma = doc.add_object(lopdf::Stream::new(d, b"BT /F1 9 Tf 10 10 Td (oi) Tj ET".to_vec()));
            if let Ok(Object::Dictionary(r)) = doc.get_object_mut(recursos) { r.set("XObject", dictionary! { "Fm1" => forma }); }
            let conteudo = doc.add_object(lopdf::Stream::new(dictionary! {}, b"q /Fm1 Do Q".to_vec()));
            let pagina = doc.get_pages()[&1];
            let p = doc.get_dictionary_mut(pagina).unwrap();
            p.set("Resources", recursos);
            p.set("Contents", conteudo);
            assert!(impede(&pdf), "forma desenhada pela página com Helvetica visível (herdada: {herdada})");
        }
    }

    #[test]
    fn fonte_sem_uso_so_na_pagina_nao_impede() {
        // Como o PDF em branco do FeatherIO: Helvetica nos recursos da página, nenhum texto.
        let mut pdf = crate::testes::pdf_teste();
        let doc = &mut pdf.documento;
        let fonte = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
        let pagina = doc.get_pages()[&1];
        doc.get_dictionary_mut(pagina).unwrap().set("Resources", dictionary! { "Font" => dictionary! { "F1" => fonte } });
        let impede = |p: &DocumentoPdf| p.verificar_pdfa().iter().any(|i| i.regra == "Todas as fontes embutidas" && i.situacao == Situacao::Impede);
        assert!(!impede(&pdf), "sobra nos recursos da página não impede");
        // A mesma fonte numa forma (conteúdo que a verificação não segue) continua contando.
        pdf.documento.add_object(lopdf::Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form",
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => fonte } } }, b"BT /F1 9 Tf (x) Tj ET".to_vec()));
        assert!(impede(&pdf));
    }

    #[test]
    fn pdfa3_promove_especificacao_direta() {
        let mut pdf = crate::testes::pdf_teste();
        com_texto(&mut pdf, 3);
        let doc = &mut pdf.documento;
        let arquivo = doc.add_object(Stream::new(dictionary! { "Type" => "EmbeddedFile" }, b"<x/>".to_vec()));
        let ap = doc.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 10.into(), 10.into()] }, b"".to_vec()));
        let nota = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "FileAttachment", "Rect" => vec![0.into(), 0.into(), 10.into(), 10.into()],
            "F" => 4, "AP" => dictionary! { "N" => ap },
            "FS" => dictionary! { "Type" => "Filespec", "F" => Object::string_literal("x.xml"), "EF" => dictionary! { "F" => arquivo } } });
        let pagina = doc.get_pages()[&1];
        doc.get_dictionary_mut(pagina).unwrap().set("Annots", vec![Object::Reference(nota)]);
        pdf.converter_pdfa_parte(b"icc", 3).unwrap();
        let doc = &pdf.documento;
        let fs = doc.get_dictionary(nota).unwrap().get(b"FS").unwrap().as_reference().expect("virou objeto próprio");
        assert_eq!(doc.get_dictionary(fs).unwrap().get(b"AFRelationship").unwrap().as_name().unwrap(), b"Unspecified");
        let af = doc.catalog().unwrap().get(b"AF").unwrap().as_array().unwrap();
        assert!(af.iter().any(|o| o.as_reference().ok() == Some(fs)));
    }

    #[test]
    fn pdfa3_guarda_os_anexos_descritos() {
        let mut base = crate::testes::pdf_teste();
        com_texto(&mut base, 3);
        base.anexar("nota.xml", b"<nfe/>".to_vec()).unwrap();
        // Anexo removido antes não volta no /AF.
        base.anexar("segredo.txt", b"apagado".to_vec()).unwrap();
        let i = base.anexos().iter().position(|a| a.nome == "segredo.txt").unwrap();
        base.remover_anexo(i).unwrap();
        let mut a2 = base.clone();
        a2.converter_pdfa(b"icc").unwrap();
        assert!(a2.anexos().is_empty(), "PDF/A-2b tira os anexos");
        assert!(base.verificar_pdfa_parte(3).iter().any(|i| i.regra == "Anexos descritos" && i.situacao == Situacao::Corrige));
        base.converter_pdfa_parte(b"icc", 3).unwrap();
        let lido = DocumentoPdf::de_bytes(&base.serializar().unwrap(), None).unwrap();
        assert_eq!(lido.anexos().len(), 1, "PDF/A-3b guarda");
        assert!(!String::from_utf8_lossy(&lido.serializar().unwrap()).contains("segredo"), "o anexo removido não volta");
        let af = lido.documento.catalog().unwrap().get(b"AF").unwrap().as_array().unwrap().clone();
        let fs = lido.documento.get_dictionary(af[0].as_reference().unwrap()).unwrap();
        assert_eq!(fs.get(b"AFRelationship").unwrap().as_name().unwrap(), b"Unspecified");
        let ef = fs.get(b"EF").unwrap().as_dict().unwrap().get(b"F").unwrap().as_reference().unwrap();
        let f = lido.documento.get_object(ef).unwrap().as_stream().unwrap();
        assert!(f.dict.has(b"Subtype") && f.dict.has(b"Params"));
        assert!(String::from_utf8_lossy(&lido.serializar().unwrap()).contains("<pdfaid:part>3</pdfaid:part>"));
    }

    #[test]
    fn link_com_javascript_encadeado_perde_o_script_e_fica_com_o_endereco() {
        let mut pdf = crate::testes::pdf_teste();
        com_texto(&mut pdf, 3);
        let js = pdf.documento.add_object(dictionary! { "S" => "JavaScript", "JS" => Object::string_literal("app.alert(1)") });
        let link = pdf.documento.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link",
            "A" => dictionary! { "S" => "URI", "URI" => Object::string_literal("https://a.b"), "Next" => js } });
        pdf.converter_pdfa(b"icc").unwrap();
        let a = pdf.documento.get_dictionary(link).unwrap().get(b"A").unwrap().as_dict().unwrap();
        assert!(a.has(b"URI") && !a.has(b"Next"), "{a:?}");
    }

    #[test]
    fn ciclo_de_acoes_cmyk_no_xobjeto_e_midia_por_referencia_impedem() {
        let mut pdf = crate::testes::pdf_teste();
        let doc = &mut pdf.documento;
        let (a, b) = (doc.new_object_id(), doc.new_object_id());
        doc.objects.insert(a, Object::Dictionary(dictionary! { "S" => "GoTo", "Next" => b }));
        doc.objects.insert(b, Object::Dictionary(dictionary! { "S" => "GoTo", "Next" => a }));
        let raiz = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        doc.get_dictionary_mut(raiz).unwrap().set("OpenAction", a);
        doc.add_object(lopdf::Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form" }, b"0 0 0 1 k 0 0 10 10 re f".to_vec()));
        let tela = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Screen", "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()], "AP" => dictionary! {}, "F" => 4 });
        let lista = doc.add_object(vec![Object::Reference(tela)]);
        let id = pdf.id_pagina(1).unwrap();
        pdf.documento.get_dictionary_mut(id).unwrap().set("Annots", lista);
        let i = pdf.verificar_pdfa();
        let impede = |r: &str| i.iter().any(|x| x.regra == r && x.situacao == Situacao::Impede);
        assert!(impede("Cores com perfil") && impede("Sem vídeo, som nem 3D"), "{i:?}");
    }

    #[test]
    fn cmyk_escolhido_com_cs_tambem_impede() {
        let mut pdf = crate::testes::pdf_teste();
        pdf.documento.add_object(lopdf::Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form" }, b"/DeviceCMYK cs 0 0 0 1 sc 0 0 10 10 re f".to_vec()));
        assert!(super::usa_cmyk(&pdf.documento));
    }
}
