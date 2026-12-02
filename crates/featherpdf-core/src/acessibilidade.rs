//! Verificação de acessibilidade (o destino "Leitor de tela" do preflight): o que um leitor de
//! tela precisa para ler o PDF direito. As regras são as do verificador do Acrobat que dá para
//! conferir sem pessoa olhando (tags, idioma, título, texto de verdade, texto alternativo,
//! campos, links, ordem de tabulação e marcadores). Só lê.

use std::collections::{BTreeSet, HashMap, HashSet};

use lopdf::{Document, Object, ObjectId};

use crate::{DocumentoPdf, ItemPreflight, NivelPreflight};

fn resolver<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    match o { Object::Reference(r) => doc.get_object(*r).unwrap_or(o), _ => o }
}

fn texto(doc: &Document, o: Option<&Object>) -> String {
    o.map(|o| resolver(doc, o)).and_then(|o| lopdf::decode_text_string(o).ok()).unwrap_or_default().trim().to_string()
}

/// A página escreve texto (operador de texto no conteúdo dela ou de um Form XObject dentro, até 8 níveis)?
fn tem_texto(doc: &Document, conteudo: &[u8], recursos: Option<&lopdf::Dictionary>, nivel: u8, vistos: &mut HashSet<ObjectId>) -> bool {
    let Ok(c) = lopdf::content::Content::decode(conteudo) else { return false };
    let formas = recursos.and_then(|r| r.get(b"XObject").ok()).and_then(|x| resolver(doc, x).as_dict().ok());
    c.operations.iter().any(|op| match op.operator.as_str() {
        "Tj" | "TJ" | "'" | "\"" => true,
        "Do" if nivel < 8 => {
            let Some(Object::Reference(r)) = op.operands.first().and_then(|n| n.as_name().ok()).and_then(|n| formas?.get(n).ok()) else { return false };
            if !vistos.insert(*r) { return false; }
            let Ok(Object::Stream(s)) = doc.get_object(*r) else { return false };
            if s.dict.get(b"Subtype").and_then(Object::as_name).ok() != Some(b"Form") { return false; }
            let dados = s.decompressed_content().unwrap_or_else(|_| s.content.clone());
            let res = s.dict.get(b"Resources").ok().and_then(|r| resolver(doc, r).as_dict().ok()).or(recursos);
            tem_texto(doc, &dados, res, nivel + 1, vistos)
        }
        _ => false,
    })
}

/// Elementos /Figure (também os que o /RoleMap leva a Figure): quantos são e os sem /Alt nem /ActualText,
/// cada um com o id (se é objeto à parte, o que dá para editar) e a página.
fn figuras_sem_alt(doc: &Document, raiz: &lopdf::Dictionary, paginas: &HashMap<ObjectId, u32>) -> (usize, Vec<(Option<ObjectId>, Option<u32>)>) {
    let mapa = raiz.get(b"RoleMap").ok().and_then(|m| resolver(doc, m).as_dict().ok());
    let e_figura = |s: &[u8]| s == b"Figure" || mapa.and_then(|m| m.get(s).ok()).and_then(|o| o.as_name().ok()) == Some(b"Figure");
    let (mut total, mut sem) = (0, Vec::new());
    let mut pilha: Vec<&Object> = raiz.get(b"K").ok().into_iter().collect();
    let mut vistos = HashSet::new();
    let mut passos = 0;
    while let Some(o) = pilha.pop() {
        passos += 1;
        if passos > 200_000 { break; }
        let id = if let Object::Reference(r) = o { if !vistos.insert(*r) { continue; } Some(*r) } else { None };
        match resolver(doc, o) {
            Object::Array(a) => pilha.extend(a.iter()),
            Object::Dictionary(d) if d.has(b"S") => {
                if d.get(b"S").and_then(Object::as_name).is_ok_and(e_figura) {
                    total += 1;
                    if texto(doc, d.get(b"Alt").ok()).is_empty() && texto(doc, d.get(b"ActualText").ok()).is_empty() {
                        sem.push((id, d.get(b"Pg").ok().and_then(|p| p.as_reference().ok()).and_then(|p| paginas.get(&p)).copied()));
                    }
                }
                if let Ok(k) = d.get(b"K") { pilha.push(k); }
            }
            _ => {}
        }
    }
    (total, sem)
}

impl DocumentoPdf {
    /// Regras de acessibilidade, na mesma forma do preflight (erros primeiro).
    pub(crate) fn itens_acessibilidade(&self) -> Vec<ItemPreflight> {
        use NivelPreflight::*;
        let doc = &self.documento;
        let mut v = Vec::new();
        let mut item = |regra, nivel, detalhe: String, paginas: Vec<u32>| v.push(ItemPreflight { regra, nivel, detalhe, paginas });
        let catalogo = doc.catalog().ok();
        let do_catalogo = |k: &[u8]| catalogo.and_then(|c| c.get(k).ok()).map(|o| resolver(doc, o));
        let numeros: HashMap<ObjectId, u32> = self.ids_paginas().into_iter().zip(1..).collect();
        let total = numeros.len();

        // Tags: sem elas o leitor de tela lê na ordem em que o texto foi gravado.
        let raiz = do_catalogo(b"StructTreeRoot").and_then(|r| r.as_dict().ok());
        let marcado = do_catalogo(b"MarkInfo").and_then(|m| m.as_dict().ok())
            .and_then(|m| m.get(b"Marked").ok()).and_then(|b| b.as_bool().ok()) == Some(true);
        item("Marcado com tags", if raiz.is_some() && marcado { Ok } else { Erro },
            match (raiz.is_some(), marcado) {
                (true, true) => "O PDF diz o que é título, parágrafo, lista, tabela e figura.".into(),
                (true, false) => "Tem a árvore de tags, mas não se declara marcado (/MarkInfo /Marked): alguns leitores ignoram as tags.".into(),
                _ => "Sem tags: o leitor de tela lê na ordem em que o texto foi gravado, sem títulos, listas nem tabelas.".into(),
            }, vec![]);

        let idioma = do_catalogo(b"Lang").map(|l| texto(doc, Some(l))).unwrap_or_default();
        item("Idioma do documento", if idioma.is_empty() { Erro } else { Ok },
            if idioma.is_empty() { "Sem idioma: o leitor de tela pode ler com a pronúncia de outra língua.".into() } else { idioma }, vec![]);

        let titulo = self.propriedades().titulo;
        let mostra_titulo = do_catalogo(b"ViewerPreferences").and_then(|p| p.as_dict().ok())
            .and_then(|p| p.get(b"DisplayDocTitle").ok()).and_then(|b| b.as_bool().ok()) == Some(true);
        item("Título", if titulo.trim().is_empty() { Erro } else if !mostra_titulo { Aviso } else { Ok },
            if titulo.trim().is_empty() { "Sem título: o leitor de tela anuncia só o nome do arquivo.".into() }
            else if !mostra_titulo { format!("“{}”, mas a janela mostra o nome do arquivo (falta /DisplayDocTitle).", titulo.trim()) }
            else { titulo.trim().to_string() }, vec![]);

        // Página que só desenha (digitalizada): não há o que ler.
        let mut sem_texto = Vec::new();
        for (&id, &n) in &numeros {
            let conteudo = doc.get_page_content_with_limit(id, crate::TETO_FLUXO).unwrap_or_default();
            let recursos = crate::objetos::recursos_da_pagina(doc, id).ok().and_then(|(r, ids)| r.cloned().or_else(|| ids.first().and_then(|i| doc.get_dictionary(*i).ok().cloned())));
            if !tem_texto(doc, &conteudo, recursos.as_ref(), 0, &mut HashSet::new()) { sem_texto.push(n); }
        }
        sem_texto.sort_unstable();
        item("Texto de verdade", if sem_texto.is_empty() { Ok } else { Erro },
            if sem_texto.is_empty() { "Todas as páginas têm texto que dá para ler.".into() }
            else { format!("Sem texto em {} página(s) (digitalizada ou em branco): o leitor de tela não tem o que ler. OCR resolve.", sem_texto.len()) },
            sem_texto);

        if let Some(raiz) = raiz {
            let (figuras, lista) = figuras_sem_alt(doc, raiz, &numeros);
            let (sem, pags): (usize, BTreeSet<u32>) = (lista.len(), lista.iter().filter_map(|f| f.1).collect());
            if figuras > 0 {
                item("Texto alternativo das figuras", if sem == 0 { Ok } else { Erro },
                    if sem == 0 { format!("As {figuras} figura(s) têm descrição.") }
                    else { format!("Sem descrição (/Alt) em {sem} de {figuras} figura(s): o leitor de tela só diz “imagem”.") },
                    pags.into_iter().collect());
            }
        }

        let campos = self.campos();
        if !campos.is_empty() {
            let dica = |id: ObjectId| doc.get_dictionary(id).ok().map(|d| texto(doc, d.get(b"TU").ok())).unwrap_or_default();
            let sem: Vec<_> = campos.iter().filter(|c| dica(c.campo).is_empty() && dica(c.widget).is_empty()).collect();
            item("Descrição dos campos", if sem.is_empty() { Ok } else { Aviso },
                if sem.is_empty() { format!("Os {} campo(s) têm descrição.", campos.len()) }
                else { format!("Sem descrição (/TU) em {} de {} campo(s): o leitor de tela diz só o nome interno, como “{}”.", sem.len(), campos.len(), sem[0].nome) },
                sem.iter().map(|c| c.pagina).collect::<BTreeSet<_>>().into_iter().collect());
        }

        // Links sem /Contents e páginas com anotações sem ordem de tabulação pela estrutura.
        let (mut links, mut links_sem, mut pags_links, mut sem_tabs) = (0, 0, BTreeSet::new(), Vec::new());
        for (&id, &n) in &numeros {
            let anotacoes = self.lista_anotacoes(id);
            if anotacoes.is_empty() { continue; }
            if doc.get_dictionary(id).ok().and_then(|p| p.get(b"Tabs").ok()).and_then(|t| t.as_name().ok()) != Some(b"S") { sem_tabs.push(n); }
            for a in &anotacoes {
                let Some(d) = resolver(doc, a).as_dict().ok() else { continue };
                if d.get(b"Subtype").and_then(Object::as_name).ok() != Some(b"Link") { continue; }
                links += 1;
                if texto(doc, d.get(b"Contents").ok()).is_empty() { links_sem += 1; pags_links.insert(n); }
            }
        }
        sem_tabs.sort_unstable();
        if links > 0 {
            item("Descrição dos links", if links_sem == 0 { Ok } else { Aviso },
                if links_sem == 0 { format!("Os {links} link(s) dizem para onde vão.") }
                else { format!("Sem descrição (/Contents) em {links_sem} de {links} link(s): o leitor de tela não diz para onde vão.") },
                pags_links.into_iter().collect());
        }
        if !sem_tabs.is_empty() || links > 0 || !campos.is_empty() {
            item("Ordem de tabulação", if sem_tabs.is_empty() { Ok } else { Aviso },
                if sem_tabs.is_empty() { "O Tab segue a estrutura do documento.".into() }
                else { "Nessas páginas o Tab não segue a estrutura (/Tabs /S): pode pular de um campo ou link para outro fora de ordem.".into() },
                sem_tabs);
        }

        if total > 20 {
            let tem = !self.marcadores().is_empty();
            item("Marcadores", if tem { Ok } else { Aviso },
                if tem { "Tem sumário para navegar.".into() } else { format!("Sem marcadores em {total} páginas: quem usa leitor de tela não tem como pular de seção em seção.") }, vec![]);
        }

        v.sort_by_key(|i| i.nivel);
        v
    }
}

impl DocumentoPdf {
    /// Idioma do documento (/Lang do catálogo), como "pt-BR" ou "en": letras, números e "-".
    pub fn definir_idioma(&mut self, idioma: &str) -> Result<(), String> {
        let idioma = idioma.trim();
        let valido = (2..=35).contains(&idioma.len()) && idioma.split('-').all(|p| !p.is_empty() && p.len() <= 8 && p.chars().all(|c| c.is_ascii_alphanumeric()))
            && idioma.split('-').next().is_some_and(|p| p.chars().all(|c| c.is_ascii_alphabetic()));
        if !valido { return Err(format!("Idioma inválido: “{idioma}”. Use um código como pt-BR, en-US ou es.")); }
        self.documento.catalog_mut().map_err(|e| e.to_string())?.set("Lang", Object::string_literal(idioma));
        self.modificado = true;
        Ok(())
    }

    /// A janela do leitor mostra o título do documento, não o nome do arquivo (/DisplayDocTitle).
    pub fn mostrar_titulo_na_janela(&mut self) -> Result<(), String> {
        let doc = &mut self.documento;
        let r = doc.catalog().map_err(|e| e.to_string())?.get(b"ViewerPreferences").ok().and_then(|o| o.as_reference().ok());
        let prefs = match r.and_then(|r| doc.get_dictionary_mut(r).ok()) {
            Some(d) => d,
            None => {
                let c = doc.catalog_mut().map_err(|e| e.to_string())?;
                if c.get(b"ViewerPreferences").and_then(Object::as_dict).is_err() { c.set("ViewerPreferences", lopdf::Dictionary::new()); }
                c.get_mut(b"ViewerPreferences").and_then(Object::as_dict_mut).map_err(|e| e.to_string())?
            }
        };
        prefs.set("DisplayDocTitle", true);
        self.modificado = true;
        Ok(())
    }

    /// Nas páginas com anotações, o Tab passa a seguir a estrutura (/Tabs /S). Devolve quantas mudaram.
    pub fn tab_pela_estrutura(&mut self) -> usize {
        let mudar: Vec<ObjectId> = self.ids_paginas().into_iter().filter(|&id| !self.lista_anotacoes(id).is_empty()
            && self.documento.get_dictionary(id).ok().and_then(|p| p.get(b"Tabs").ok()).and_then(|t| t.as_name().ok()) != Some(b"S")).collect();
        for &id in &mudar {
            if let Ok(p) = self.documento.get_dictionary_mut(id) { p.set("Tabs", "S"); }
        }
        if !mudar.is_empty() { self.modificado = true; }
        mudar.len()
    }
}

impl DocumentoPdf {
    /// Figuras sem descrição que dá para descrever (elemento à parte), na ordem da árvore, com a página.
    pub fn figuras_sem_descricao(&self) -> Vec<(ObjectId, u32)> {
        let doc = &self.documento;
        let Some(raiz) = doc.catalog().ok().and_then(|c| c.get(b"StructTreeRoot").ok()).and_then(|r| resolver(doc, r).as_dict().ok()) else { return vec![] };
        let numeros: HashMap<ObjectId, u32> = self.ids_paginas().into_iter().zip(1..).collect();
        let mut v: Vec<(ObjectId, u32)> = figuras_sem_alt(doc, raiz, &numeros).1.into_iter().filter_map(|(id, p)| Some((id?, p.unwrap_or(0)))).collect();
        // A pilha tira do fim: volta para a ordem da árvore.
        v.reverse();
        v
    }

    /// Põe em cada link sem descrição (/Contents) o texto que `rotulo` dá para o destino dele.
    /// Link escrito direto em /Annots vira objeto à parte antes; os de destino desconhecido ficam. Devolve quantos.
    pub fn descrever_links(&mut self, rotulo: impl Fn(&crate::Destino) -> String) -> usize {
        let mut n = 0;
        for (i, id) in self.ids_paginas().into_iter().enumerate() {
            self.promover_links_diretos(id);
            let anotacoes = self.lista_anotacoes(id);
            for l in self.links_da_pagina(i as u32 + 1) {
                let (Some(destino), Some(Object::Reference(r))) = (&l.destino, anotacoes.get(l.indice)) else { continue };
                let Ok(d) = self.documento.get_dictionary_mut(*r) else { continue };
                if d.get(b"Contents").ok().and_then(|c| lopdf::decode_text_string(c).ok()).is_some_and(|c| !c.trim().is_empty()) { continue; }
                d.set("Contents", lopdf::text_string(&rotulo(destino)));
                n += 1;
            }
        }
        if n > 0 { self.modificado = true; }
        n
    }

    /// Os /Link escritos como dicionário dentro do /Annots da página (ou do array a que ele aponta) viram objetos.
    fn promover_links_diretos(&mut self, pagina: ObjectId) {
        let onde = match self.documento.get_dictionary(pagina).ok().and_then(|d| d.get(b"Annots").ok()) {
            Some(Object::Reference(r)) => Some(*r),
            Some(Object::Array(_)) => None,
            _ => return,
        };
        let eh_link = |o: &Object| o.as_dict().is_ok_and(|d| d.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Link"));
        let lista = match onde {
            Some(r) => self.documento.get_object(r).ok().and_then(|o| o.as_array().ok()),
            None => self.documento.get_dictionary(pagina).ok().and_then(|d| d.get(b"Annots").ok()).and_then(|o| o.as_array().ok()),
        };
        let Some(mut lista) = lista.cloned() else { return };
        if !lista.iter().any(eh_link) { return; }
        for o in lista.iter_mut().filter(|o| eh_link(o)) {
            let d = std::mem::replace(o, Object::Null);
            *o = Object::Reference(self.documento.add_object(d));
        }
        match onde {
            Some(r) => { self.documento.objects.insert(r, Object::Array(lista)); }
            None => if let Ok(d) = self.documento.get_dictionary_mut(pagina) { d.set("Annots", lista); },
        }
        self.modificado = true;
    }

    /// Campos sem descrição (/TU): o campo, a página e o nome interno, na ordem de `campos`.
    pub fn campos_sem_descricao(&self) -> Vec<(ObjectId, u32, String)> {
        let doc = &self.documento;
        let dica = |id: ObjectId| doc.get_dictionary(id).ok().map(|d| texto(doc, d.get(b"TU").ok())).unwrap_or_default();
        let mut vistos = HashSet::new();
        self.campos().into_iter().filter(|c| dica(c.campo).is_empty() && dica(c.widget).is_empty() && vistos.insert(c.campo))
            .map(|c| (c.campo, c.pagina, c.nome)).collect()
    }

    /// Descrição (/TU) do campo: o que o leitor de tela fala e a dica do mouse.
    pub fn descrever_campo(&mut self, campo: ObjectId, descricao: &str) -> Result<(), String> {
        let d = descricao.trim();
        if d.is_empty() { return Err("Escreva o que o campo pede.".into()); }
        let c = self.documento.get_dictionary_mut(campo).ok().filter(|c| c.has(b"FT") || c.has(b"T"))
            .ok_or_else(|| "O campo não existe mais (o PDF mudou).".to_string())?;
        c.set("TU", lopdf::text_string(d));
        self.modificado = true;
        Ok(())
    }

    /// Texto alternativo (/Alt) da figura `elemento` (um id de `figuras_sem_descricao`).
    pub fn descrever_figura(&mut self, elemento: ObjectId, descricao: &str) -> Result<(), String> {
        let d = descricao.trim();
        if d.is_empty() { return Err("Escreva o que a figura mostra.".into()); }
        let e = self.documento.get_dictionary_mut(elemento).map_err(|_| "A figura não existe mais (o PDF mudou).".to_string())?;
        // Elemento da árvore (tem /S e o pai /P); um dicionário de ação também tem /S.
        if !e.has(b"S") || !e.has(b"P") { return Err("A figura não existe mais (o PDF mudou).".into()); }
        e.set("Alt", lopdf::text_string(d));
        self.modificado = true;
        Ok(())
    }
}

/// O que `criar_tags` fez: parágrafos e figuras marcados, e páginas que ficaram sem tags.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagsCriadas { pub paragrafos: usize, pub titulos: usize, pub itens: usize, pub figuras: usize, pub campos: usize, pub puladas: Vec<u32> }

/// Bytes de texto que o bloco mostra (≈ letras), para pesar o tamanho do texto comum.
fn letras_do_bloco(bloco: &[lopdf::content::Operation]) -> usize {
    fn conta(o: &Object) -> usize { match o { Object::String(s, _) => s.len(), Object::Array(a) => a.iter().map(conta).sum(), _ => 0 } }
    bloco.iter().filter(|o| matches!(o.operator.as_str(), "Tj" | "TJ" | "'" | "\"")).flat_map(|o| o.operands.iter()).map(conta).sum()
}

/// Item de lista pelo começo do texto do bloco: `Some(true)` se o bloco é só o marcador ("•" sozinho,
/// como o Word grava), `Some(false)` se o marcador vem junto do texto, `None` se não é item.
fn item_de_lista(texto: &str) -> Option<bool> {
    let t = texto.trim_start();
    let vazio = |r: &str| r.trim().is_empty();
    let mut letras = t.chars();
    // Marcadores: •, ·, –, ▪, ◦, ●, ■, ○ e os do Symbol/Wingdings que o Word grava na área privada.
    if let Some(c) = letras.next() {
        let resto = letras.as_str();
        if matches!(c, '•' | '·' | '–' | '▪' | '◦' | '●' | '■' | '○' | '\u{f0b7}' | '\u{f0a7}' | '\u{f0d8}' | '\u{f076}')
            && (resto.is_empty() || resto.starts_with([' ', '\t'])) { return Some(vazio(resto)); }
        if c == '-' && resto.starts_with(' ') && !vazio(resto) { return Some(false); }
    }
    // 1. 2) 10.
    let digitos = t.chars().take_while(char::is_ascii_digit).count();
    if (1..=2).contains(&digitos) && matches!(t[digitos..].chars().next(), Some('.' | ')')) {
        let resto = &t[digitos + 1..];
        if resto.is_empty() || resto.starts_with(' ') { return Some(vazio(resto)); }
    }
    None
}

/// Começo do texto do bloco (as primeiras strings), decodificado pela fonte em uso (`fonte` segue o Tf,
/// como `tf` em `tamanho_do_bloco`). Sem codificação lida, os bytes valem como WinAnsi.
fn comeco_do_texto<'a>(bloco: &[lopdf::content::Operation], fonte: &mut Vec<u8>, cods: &HashMap<Vec<u8>, lopdf::Encoding<'a>>) -> String {
    let mut saida = String::new();
    for op in bloco {
        match op.operator.as_str() {
            "Tf" => if let Some(n) = op.operands.first().and_then(|o| o.as_name().ok()) { *fonte = n.to_vec(); },
            "Tj" | "TJ" | "'" | "\"" if saida.chars().count() < 8 => {
                let mut bytes = Vec::new();
                fn junta(o: &Object, b: &mut Vec<u8>) { match o { Object::String(s, _) => b.extend_from_slice(s), Object::Array(a) => a.iter().for_each(|x| junta(x, b)), _ => {} } }
                op.operands.iter().for_each(|o| junta(o, &mut bytes));
                match cods.get(fonte.as_slice()).and_then(|e| lopdf::Document::decode_text(e, &bytes).ok()) {
                    Some(t) => saida.push_str(&t),
                    None => saida.extend(bytes.iter().map(|&b| match b { 0x95 | 0xB7 => '•', 0x96 => '–', b => b as char })),
                }
            }
            _ => {}
        }
    }
    saida
}

/// Tamanho da letra de um bloco BT…ET (Tf × escala do Tm), seguindo o Tf que vem de antes (`tf`).
fn tamanho_do_bloco(bloco: &[lopdf::content::Operation], tf: &mut f32) -> Option<f32> {
    let num = |o: &Object| o.as_float().ok().or_else(|| o.as_i64().ok().map(|i| i as f32));
    let (mut escala, mut maior) = (1.0f32, None::<f32>);
    for op in bloco {
        match op.operator.as_str() {
            "Tf" => if let Some(t) = op.operands.get(1).and_then(num) { *tf = t.abs(); },
            "Tm" => { let [a, b, c, d] = [0, 1, 2, 3].map(|i| op.operands.get(i).and_then(num).unwrap_or(0.0)); escala = (a * d - b * c).abs().sqrt(); }
            "Tj" | "TJ" | "'" | "\"" => { let t = *tf * escala; maior = Some(maior.map_or(t, |m: f32| m.max(t))); }
            _ => {}
        }
    }
    maior
}

impl DocumentoPdf {
    /// Tags automáticas num PDF que não tem nenhuma: cada bloco de texto (BT…ET) vira um /P e cada
    /// imagem desenhada uma /Figure, na ordem do conteúdo (que vira a ordem de leitura). Monta a
    /// árvore (StructTreeRoot ▸ Document), o ParentTree, /StructParents e /Tabs /S nas páginas e
    /// /MarkInfo no catálogo. Cada campo de formulário (widget) vira um /Form que aponta para ele (/OBJR),
    /// depois do conteúdo da página. Página que não dá para ler fica sem tags (listada em `puladas`).
    // Títulos pelo tamanho da letra: 1,6× o texto comum (a mediana) vira H1; 1,25×, H2.
    // Listas: bloco que começa com marcador (•, –, "- ", "1.") vira /LI; seguidos, num /L.
    // shortcut: sem tabelas, e o resto (traços, Form XObject) fica sem
    // marcar nem virar artefato; o verificador do PDF/UA reclama disso. Detectar pelo tamanho da letra se pedirem.
    pub fn criar_tags(&mut self) -> Result<TagsCriadas, String> {
        use lopdf::content::Operation;
        use lopdf::{dictionary, Dictionary};
        if self.documento.catalog().map_err(|e| e.to_string())?.has(b"StructTreeRoot") {
            return Err("Este PDF já tem tags; criar outras por cima estragaria as que existem.".into());
        }
        // Primeiro passo: o tamanho de cada bloco de texto do documento, para achar o texto comum.
        let mut tamanhos: Vec<(f32, usize)> = Vec::new();
        for id in self.ids_paginas() {
            let Ok(c) = crate::objetos::conteudo_da_pagina(&self.documento, id, crate::TETO_FLUXO) else { continue };
            let (mut tf, mut bloco) = (0.0f32, None::<Vec<Operation>>);
            for op in c.operations {
                match op.operator.as_str() {
                    "BT" => bloco = Some(vec![]),
                    "ET" => if let Some(b) = bloco.take() { tamanhos.extend(tamanho_do_bloco(&b, &mut tf).map(|t| (t, letras_do_bloco(&b)))); },
                    "Tf" if bloco.is_none() => { tamanho_do_bloco(&[op], &mut tf); }
                    _ => if let Some(b) = bloco.as_mut() { b.push(op); },
                }
            }
        }
        // Texto comum: a mediana pesada pelas letras (o corpo tem a maioria delas; rótulos e notas, muitos blocos curtos).
        tamanhos.sort_by(|a, b| a.0.total_cmp(&b.0));
        let total: usize = tamanhos.iter().map(|t| t.1).sum();
        let mut soma = 0;
        let comum = tamanhos.iter().find(|t| { soma += t.1; soma * 2 >= total }).map_or(0.0, |t| t.0);
        // Título é curto: bloco grande com muitas letras é texto em destaque, não título.
        let tipo_do_texto = |t: Option<f32>, letras: usize| match t {
            _ if letras > 200 => "P",
            Some(t) if comum > 0.0 && t >= comum * 1.6 => "H1", Some(t) if comum > 0.0 && t >= comum * 1.25 => "H2", _ => "P" };
        let raiz = self.documento.new_object_id();
        let doc_elem = self.documento.new_object_id();
        let mut feito = TagsCriadas::default();
        let mut campos_vistos: std::collections::HashSet<ObjectId> = std::collections::HashSet::new();
        let (mut filhos, mut numeros) = (Vec::new(), Vec::new());
        for (i, id) in self.ids_paginas().into_iter().enumerate() {
            let pagina = i as u32 + 1;
            let Ok(conteudo) = crate::objetos::conteudo_da_pagina(&self.documento, id, crate::TETO_FLUXO) else { feito.puladas.push(pagina); continue };
            let (fontes, xobjetos) = self.recursos(id);
            // Codificação de cada fonte da página, lida uma vez (o /ToUnicode da Type0 vale mais que o /Encoding).
            let copias: HashMap<Vec<u8>, lopdf::Dictionary> = fontes.iter().filter_map(|(n, d)| Some((n.clone(), crate::objetos::copia_para_codificar(d)?))).collect();
            let cods: HashMap<Vec<u8>, lopdf::Encoding> = fontes.iter().filter_map(|(n, d)| {
                let d = copias.get(n).unwrap_or(d);
                Some((n.clone(), d.get_font_encoding_with_limit(&self.documento, crate::TETO_FLUXO).ok()?))
            }).collect();
            let mut fonte = Vec::new();
            let imagem = |nome: &[u8]| xobjetos.get(nome).and_then(|r| self.documento.get_object(*r).ok()).and_then(|o| o.as_stream().ok())
                .is_some_and(|s| s.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image"));
            let mut ops = Vec::with_capacity(conteudo.operations.len() + 8);
            let mut elems: Vec<(&str, usize)> = Vec::new();
            // Marcas de conteúdo de tags antigas (com /MCID, sem árvore que as use) saem com o EMC delas:
            // ficariam aninhadas e repetidas com as novas. As outras (camadas /OC, artefatos) ficam.
            let mut pilha: Vec<bool> = Vec::new();
            let limpas: Vec<Operation> = conteudo.operations.into_iter().filter(|op| match op.operator.as_str() {
                "BMC" | "BDC" => {
                    let velha = op.operator == "BDC" && op.operands.get(1).and_then(|o| o.as_dict().ok()).is_some_and(|d| d.has(b"MCID"));
                    pilha.push(velha);
                    !velha
                }
                "EMC" => !pilha.pop().unwrap_or(false),
                _ => true,
            }).collect();
            let mut it = limpas.into_iter().peekable();
            let mut tf = 0.0f32;
            // O bloco depois de um marcador sozinho é o corpo do item.
            let mut depois_do_marcador = false;
            let marcar = |tipo: &str, mcid: usize| Operation::new("BDC", vec![Object::Name(tipo.into()), Object::Dictionary(dictionary! { "MCID" => mcid as i64 })]);
            while let Some(op) = it.next() {
                if op.operator == "BT" {
                    let mut bloco = vec![op];
                    while let Some(o) = it.next() { let fim = o.operator == "ET"; bloco.push(o); if fim { break } }
                    let tamanho = tamanho_do_bloco(&bloco, &mut tf);
                    if bloco.iter().any(|o| matches!(o.operator.as_str(), "Tj" | "TJ" | "'" | "\"")) {
                        let tipo = match (tipo_do_texto(tamanho, letras_do_bloco(&bloco)), item_de_lista(&comeco_do_texto(&bloco, &mut fonte, &cods))) {
                            ("P", Some(true)) => "Lbl",
                            ("P", Some(false)) => "LBody",
                            ("P", None) if depois_do_marcador => "LBody",
                            (t, _) => t,
                        };
                        depois_do_marcador = tipo == "Lbl";
                        ops.push(marcar(tipo, elems.len()));
                        elems.push((tipo, elems.len()));
                        ops.extend(bloco);
                        ops.push(Operation::new("EMC", vec![]));
                    } else { ops.extend(bloco); }
                } else if op.operator == "Tf" {
                    tamanho_do_bloco(std::slice::from_ref(&op), &mut tf);
                    comeco_do_texto(std::slice::from_ref(&op), &mut fonte, &cods);
                    ops.push(op);
                } else if op.operator == "Do" && op.operands.first().and_then(|o| o.as_name().ok()).is_some_and(imagem) {
                    depois_do_marcador = false;
                    ops.push(marcar("Figure", elems.len()));
                    elems.push(("Figure", elems.len()));
                    ops.push(op);
                    ops.push(Operation::new("EMC", vec![]));
                } else { ops.push(op); }
            }
            let widgets: Vec<ObjectId> = self.lista_anotacoes(id).iter().filter_map(|a| a.as_reference().ok())
                .filter(|a| self.documento.get_dictionary(*a).is_ok_and(|d| d.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Widget")))
                .collect();
            if elems.is_empty() && widgets.is_empty() { continue; }
            if !elems.is_empty() { self.gravar_conteudo(pagina, &ops, None)?; }
            // O /ParentTree da página vai na ordem dos MCID, que é a ordem de `elems`.
            let mut da_pagina = Vec::with_capacity(elems.len());
            let mut i = 0;
            while i < elems.len() {
                let (tipo, mcid) = elems[i];
                if !matches!(tipo, "Lbl" | "LBody") {
                    let e = self.documento.add_object(dictionary! { "Type" => "StructElem", "S" => tipo, "P" => doc_elem, "Pg" => id, "K" => mcid as i64 });
                    match tipo { "P" => feito.paragrafos += 1, "Figure" => feito.figuras += 1, _ => feito.titulos += 1 }
                    filhos.push(Object::Reference(e));
                    da_pagina.push(Object::Reference(e));
                    i += 1;
                    continue;
                }
                // Itens seguidos: L ▸ LI ▸ (Lbl, LBody).
                let l = self.documento.new_object_id();
                let mut itens = Vec::new();
                while i < elems.len() && matches!(elems[i].0, "Lbl" | "LBody") {
                    let li = self.documento.new_object_id();
                    let mut partes = Vec::new();
                    for parte in ["Lbl", "LBody"] {
                        if i < elems.len() && elems[i].0 == parte {
                            let e = self.documento.add_object(dictionary! { "Type" => "StructElem", "S" => parte, "P" => li, "Pg" => id, "K" => elems[i].1 as i64 });
                            partes.push(Object::Reference(e));
                            da_pagina.push(Object::Reference(e));
                            i += 1;
                        }
                    }
                    self.documento.objects.insert(li, Object::Dictionary(dictionary! { "Type" => "StructElem", "S" => "LI", "P" => l, "K" => partes }));
                    itens.push(Object::Reference(li));
                    feito.itens += 1;
                }
                self.documento.objects.insert(l, Object::Dictionary(dictionary! { "Type" => "StructElem", "S" => "L", "P" => doc_elem, "K" => itens }));
                filhos.push(Object::Reference(l));
            }
            if !da_pagina.is_empty() {
                let chave = numeros.len() as i64 / 2;
                numeros.push(chave.into());
                numeros.push(Object::Array(da_pagina));
                self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("StructParents", chave);
            }
            // Campos: o /Form leva o widget (OBJR) e o widget aponta de volta pelo /StructParent.
            for w in widgets {
                // Widget citado no /Annots de mais de uma página: um /Form só (o /StructParent é um só).
                if !campos_vistos.insert(w) { continue; }
                let chave = numeros.len() as i64 / 2;
                let e = self.documento.add_object(dictionary! { "Type" => "StructElem", "S" => "Form", "P" => doc_elem, "Pg" => id,
                    "K" => dictionary! { "Type" => "OBJR", "Obj" => w, "Pg" => id } });
                if let Ok(d) = self.documento.get_dictionary_mut(w) { d.set("StructParent", chave); }
                numeros.push(chave.into());
                numeros.push(Object::Reference(e));
                filhos.push(Object::Reference(e));
                feito.campos += 1;
            }
            self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Tabs", "S");
        }
        if filhos.is_empty() { return Err("Nenhum texto nem imagem para marcar (página escaneada sem OCR?).".into()); }
        let proxima = numeros.len() as i64 / 2;
        self.documento.objects.insert(doc_elem, Object::Dictionary(dictionary! { "Type" => "StructElem", "S" => "Document", "P" => raiz, "K" => filhos }));
        self.documento.objects.insert(raiz, Object::Dictionary(dictionary! {
            "Type" => "StructTreeRoot", "K" => doc_elem, "ParentTree" => dictionary! { "Nums" => numeros }, "ParentTreeNextKey" => proxima,
        }));
        let c = self.documento.catalog_mut().map_err(|e| e.to_string())?;
        c.set("StructTreeRoot", raiz);
        c.set("MarkInfo", Dictionary::from_iter([("Marked", Object::Boolean(true))]));
        self.modificado = true;
        Ok(feito)
    }
}

#[cfg(test)]
mod testes {
    use lopdf::{dictionary, Object};

    use crate::NivelPreflight::*;

    fn nivel(pdf: &crate::DocumentoPdf, regra: &str) -> Option<crate::NivelPreflight> {
        pdf.itens_acessibilidade().into_iter().find(|i| i.regra == regra).map(|i| i.nivel)
    }

    #[test]
    fn pdf_sem_nada_falha_e_com_tags_idioma_titulo_e_alt_passa() {
        let mut pdf = crate::testes::pdf_teste();
        // A página 1 escreve texto; a 2, em branco, não.
        pdf.acrescentar(1, "BT /F1 12 Tf 10 10 Td (oi) Tj ET".into(), &[]).unwrap();
        pdf.inserir_em_branco(2).unwrap();
        assert_eq!(nivel(&pdf, "Marcado com tags"), Some(Erro));
        assert_eq!(nivel(&pdf, "Idioma do documento"), Some(Erro));
        assert_eq!(nivel(&pdf, "Título"), Some(Erro));
        let sem_texto = pdf.itens_acessibilidade().into_iter().find(|i| i.regra == "Texto de verdade").unwrap();
        assert_eq!((sem_texto.nivel, sem_texto.paginas.clone()), (Erro, vec![2]), "{sem_texto:?}");
        assert_eq!(nivel(&pdf, "Texto alternativo das figuras"), None, "sem tags, a regra não aparece");

        let p1 = pdf.id_pagina(1).unwrap();
        let doc = &mut pdf.documento;
        let figura = doc.add_object(dictionary! { "S" => "Imagem", "Pg" => p1, "K" => 0 });
        let com_alt = doc.add_object(dictionary! { "S" => "Figure", "Alt" => Object::string_literal("Gráfico de vendas"), "K" => 1 });
        let raiz = doc.add_object(dictionary! { "Type" => "StructTreeRoot", "RoleMap" => dictionary! { "Imagem" => "Figure" },
            "K" => dictionary! { "S" => "Document", "K" => vec![figura.into(), com_alt.into()] } });
        let c = doc.catalog_mut().unwrap();
        c.set("StructTreeRoot", raiz);
        c.set("MarkInfo", dictionary! { "Marked" => true });
        c.set("Lang", Object::string_literal("pt-BR"));
        c.set("ViewerPreferences", dictionary! { "DisplayDocTitle" => true });
        pdf.definir_propriedades("Relatório", "", "", "").unwrap();
        assert_eq!(nivel(&pdf, "Marcado com tags"), Some(Ok));
        assert_eq!(nivel(&pdf, "Idioma do documento"), Some(Ok));
        assert_eq!(nivel(&pdf, "Título"), Some(Ok));
        let alt = pdf.itens_acessibilidade().into_iter().find(|i| i.regra == "Texto alternativo das figuras").unwrap();
        assert_eq!((alt.nivel, alt.paginas.clone()), (Erro, vec![1]), "a do RoleMap sem /Alt conta: {alt:?}");
    }

    #[test]
    fn criar_tags_marca_texto_e_figura_e_passa_na_verificacao() {
        let mut pdf = crate::objetos::testes::pdf_com("BT /F1 10 Tf 72 700 Td (Um) Tj ET BT ET q 50 0 0 40 300 500 cm /Im1 Do Q BT /F1 10 Tf 72 600 Td (Dois) Tj ET");
        assert_eq!(nivel(&pdf, "Marcado com tags"), Some(Erro));
        let feito = pdf.criar_tags().unwrap();
        assert_eq!((feito.paragrafos, feito.figuras, feito.puladas.len()), (2, 1, 0));
        let pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(nivel(&pdf, "Marcado com tags"), Some(Ok));
        assert_eq!(nivel(&pdf, "Texto alternativo das figuras"), Some(Erro), "a figura ainda pede texto alternativo");
        assert!(pdf.texto_pagina(1).unwrap().contains("Dois"), "o texto continua lá");
        let ops = crate::objetos::conteudo_da_pagina(&pdf.documento, pdf.id_pagina(1).unwrap(), 1 << 20).unwrap().operations;
        assert_eq!(ops.iter().filter(|o| o.operator == "BDC").count(), 3, "o BT ET vazio fica sem marca");
        // Marcas antigas com /MCID (tags apagadas) saem; a da camada fica.
        let mut velho = crate::objetos::testes::pdf_com("/P <</MCID 0>> BDC BT /F1 10 Tf 72 700 Td (Um) Tj ET EMC /OC /oc1 BDC BT /F1 10 Tf 72 600 Td (Dois) Tj ET EMC");
        velho.criar_tags().unwrap();
        let ops = crate::objetos::conteudo_da_pagina(&velho.documento, velho.id_pagina(1).unwrap(), 1 << 20).unwrap().operations;
        let mcids: Vec<i64> = ops.iter().filter(|o| o.operator == "BDC").filter_map(|o| o.operands.get(1)?.as_dict().ok()?.get(b"MCID").ok()?.as_i64().ok()).collect();
        assert_eq!(mcids, vec![0, 1], "sem MCID repetido");
        assert_eq!(ops.iter().filter(|o| o.operator == "BDC").count(), ops.iter().filter(|o| o.operator == "EMC").count());
        assert!(ops.iter().any(|o| o.operator == "BDC" && o.operands.first().and_then(|n| n.as_name().ok()) == Some(b"OC")), "a camada fica");
        // Títulos pelo tamanho: 24 pt e 14 pt (este com "1 Tf" + Tm 14) sobre texto de 10 pt.
        let mut t = crate::objetos::testes::pdf_com("BT /F1 24 Tf 72 750 Td (Relatorio) Tj ET BT /F1 10 Tf 72 700 Td (O texto comum do corpo vem aqui) Tj ET \
            BT /F1 1 Tf 14 0 0 14 72 650 Tm (Resumo) Tj ET BT /F1 10 Tf 72 620 Td (Mais uma linha do corpo do texto) Tj ET BT /F1 10 Tf 72 600 Td (E a terceira linha do corpo) Tj ET");
        let feito = t.criar_tags().unwrap();
        assert_eq!((feito.titulos, feito.paragrafos), (2, 3));
        let ops = crate::objetos::conteudo_da_pagina(&t.documento, t.id_pagina(1).unwrap(), 1 << 20).unwrap().operations;
        let tipos: Vec<&[u8]> = ops.iter().filter(|o| o.operator == "BDC").filter_map(|o| o.operands.first()?.as_name().ok()).collect();
        assert_eq!(tipos, [&b"H1"[..], b"P", b"H2", b"P", b"P"]);
        // Listas: marcador sozinho (Lbl + o bloco seguinte como LBody), "1." e "- " junto do texto; "-5" não é item.
        let mut l = crate::objetos::testes::pdf_com("BT /F1 10 Tf 72 700 Td (Antes da lista do texto) Tj ET BT /F1 10 Tf 72 680 Td <95> Tj ET \
            BT /F1 10 Tf 82 680 Td (primeiro item) Tj ET BT /F1 10 Tf 72 660 Td (1. segundo item) Tj ET BT /F1 10 Tf 72 640 Td (- terceiro) Tj ET \
            BT /F1 10 Tf 72 620 Td (Depois da lista) Tj ET BT /F1 10 Tf 72 600 Td (-5 graus nao e item) Tj ET");
        let feito = l.criar_tags().unwrap();
        assert_eq!((feito.itens, feito.paragrafos), (3, 3));
        let ops = crate::objetos::conteudo_da_pagina(&l.documento, l.id_pagina(1).unwrap(), 1 << 20).unwrap().operations;
        let tipos: Vec<&[u8]> = ops.iter().filter(|o| o.operator == "BDC").filter_map(|o| o.operands.first()?.as_name().ok()).collect();
        assert_eq!(tipos, [&b"P"[..], b"Lbl", b"LBody", b"LBody", b"LBody", b"P", b"P"]);
        let doc = &l.documento;
        let sub = |id: lopdf::ObjectId| doc.get_dictionary(id).unwrap();
        let raiz = doc.catalog().unwrap().get(b"StructTreeRoot").unwrap().as_reference().unwrap();
        let d = sub(sub(raiz).get(b"K").unwrap().as_reference().unwrap());
        let filhos: Vec<Vec<u8>> = d.get(b"K").unwrap().as_array().unwrap().iter().map(|k| sub(k.as_reference().unwrap()).get(b"S").unwrap().as_name().unwrap().to_vec()).collect();
        assert_eq!(filhos, [b"P".to_vec(), b"L".to_vec(), b"P".to_vec(), b"P".to_vec()]);
        // O /ParentTree da página: cada MCID aponta para o elemento que o tem no /K.
        let nums = sub(raiz).get(b"ParentTree").unwrap().as_dict().unwrap().get(b"Nums").unwrap().as_array().unwrap().clone();
        for (mcid, e) in nums[1].as_array().unwrap().iter().enumerate() {
            assert_eq!(sub(e.as_reference().unwrap()).get(b"K").unwrap().as_i64().unwrap(), mcid as i64);
        }
        // Campo de formulário: vira /Form com o widget (OBJR), e o widget aponta de volta.
        let mut ficha = crate::objetos::testes::pdf_com("BT /F1 10 Tf 72 700 Td (Nome:) Tj ET");
        ficha.criar_campo(1, [120.0, 695.0, 300.0, 712.0], &crate::CampoNovo::Texto, "Nome").unwrap();
        assert_eq!(ficha.criar_tags().unwrap().campos, 1);
        let ficha = crate::DocumentoPdf::de_bytes(&ficha.serializar().unwrap(), None).unwrap();
        let w = ficha.lista_anotacoes(ficha.id_pagina(1).unwrap())[0].as_reference().unwrap();
        let chave = ficha.documento.get_dictionary(w).unwrap().get(b"StructParent").unwrap().as_i64().unwrap();
        let raiz = ficha.documento.catalog().unwrap().get(b"StructTreeRoot").unwrap().as_reference().unwrap();
        let raiz = ficha.documento.get_dictionary(raiz).unwrap();
        let nums = raiz.get(b"ParentTree").unwrap().as_dict().unwrap().get(b"Nums").unwrap().as_array().unwrap();
        let i = nums.iter().position(|n| n.as_i64().ok() == Some(chave)).unwrap();
        let form = ficha.documento.get_dictionary(nums[i + 1].as_reference().unwrap()).unwrap();
        assert_eq!(form.get(b"S").unwrap().as_name().unwrap(), b"Form");
        assert_eq!(form.get(b"K").unwrap().as_dict().unwrap().get(b"Obj").unwrap().as_reference().unwrap(), w);
        assert!(raiz.get(b"ParentTreeNextKey").unwrap().as_i64().unwrap() > chave);
        assert_eq!(nivel(&ficha, "Marcado com tags"), Some(Ok));
        let mut pdf = pdf;
        assert!(pdf.criar_tags().is_err(), "não cria por cima");
        let figuras = pdf.figuras_sem_descricao();
        assert_eq!(figuras.iter().map(|f| f.1).collect::<Vec<_>>(), vec![1]);
        assert!(pdf.descrever_figura(figuras[0].0, "  ").is_err());
        pdf.descrever_figura(figuras[0].0, "Gráfico de vendas de março").unwrap();
        assert_eq!(nivel(&pdf, "Texto alternativo das figuras"), Some(Ok));
        assert!(pdf.figuras_sem_descricao().is_empty());
    }

    #[test]
    fn campo_sem_descricao_ganha_tu() {
        let mut pdf = crate::testes::pdf_teste();
        pdf.criar_campo(1, [100.0, 700.0, 250.0, 720.0], &crate::CampoNovo::Texto, "Text1").unwrap();
        pdf.criar_campo(1, [100.0, 600.0, 250.0, 620.0], &crate::CampoNovo::Data, "Data").unwrap();
        let sem = pdf.campos_sem_descricao();
        assert_eq!(sem.iter().map(|c| c.2.as_str()).collect::<Vec<_>>(), vec!["Text1"], "a data já vem com dica");
        assert!(pdf.descrever_campo(sem[0].0, " ").is_err());
        pdf.descrever_campo(sem[0].0, "Nome completo").unwrap();
        assert!(pdf.campos_sem_descricao().is_empty());
        assert_eq!(nivel(&pdf, "Descrição dos campos"), Some(Ok));
    }

    #[test]
    fn corrige_idioma_e_titulo_na_janela() {
        let mut pdf = crate::testes::pdf_teste();
        for ruim in ["", "p", "pt_BR", "pt-", "12-BR", "pt-BR; rm"] { assert!(pdf.definir_idioma(ruim).is_err(), "{ruim}"); }
        pdf.definir_idioma(" pt-BR ").unwrap();
        assert_eq!(nivel(&pdf, "Idioma do documento"), Some(Ok));
        pdf.definir_propriedades("Contrato", "", "", "").unwrap();
        assert_eq!(nivel(&pdf, "Título"), Some(Aviso));
        // Preferências já existentes, por referência, ficam com o que tinham.
        let prefs = pdf.documento.add_object(dictionary! { "HideToolbar" => true });
        pdf.documento.catalog_mut().unwrap().set("ViewerPreferences", prefs);
        pdf.mostrar_titulo_na_janela().unwrap();
        let pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(nivel(&pdf, "Título"), Some(Ok));
        assert_eq!(nivel(&pdf, "Idioma do documento"), Some(Ok));
        let d = pdf.documento.get_dictionary(prefs).unwrap();
        assert!(d.get(b"HideToolbar").unwrap().as_bool().unwrap());
    }

    #[test]
    fn link_sem_descricao_e_pagina_sem_ordem_de_tabulacao_avisam() {
        let mut pdf = crate::testes::pdf_teste();
        assert_eq!(nivel(&pdf, "Texto de verdade"), Some(Erro), "página só com desenho");
        pdf.acrescentar(1, "BT /F1 12 Tf 10 10 Td (oi) Tj ET".into(), &[]).unwrap();
        pdf.inserir_link(1, [10.0, 10.0, 50.0, 20.0], crate::Destino::Pagina(1)).unwrap();
        assert_eq!(nivel(&pdf, "Descrição dos links"), Some(Aviso));
        assert_eq!(nivel(&pdf, "Ordem de tabulação"), Some(Aviso));
        assert_eq!(pdf.descrever_links(|d| format!("{d:?}")), 1);
        assert_eq!(pdf.descrever_links(|_| "outro".into()), 0, "não troca o que já tem");
        // Link escrito direto no /Annots (sem objeto à parte), num array que é ele mesmo um objeto.
        let mut direto = crate::testes::pdf_teste();
        let pg = direto.id_pagina(1).unwrap();
        let link = dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![10.into(), 10.into(), 50.into(), 20.into()],
            "Dest" => vec![Object::Reference(pg), Object::Name(b"Fit".to_vec())] };
        let arr = direto.documento.add_object(Object::Array(vec![Object::Dictionary(link)]));
        direto.documento.get_dictionary_mut(pg).unwrap().set("Annots", arr);
        assert_eq!(direto.descrever_links(|_| "Página 1".into()), 1);
        let a = direto.documento.get_object(arr).unwrap().as_array().unwrap();
        let l = direto.documento.get_dictionary(a[0].as_reference().unwrap()).unwrap();
        assert_eq!(lopdf::decode_text_string(l.get(b"Contents").unwrap()).unwrap(), "Página 1");
        assert_eq!(nivel(&pdf, "Descrição dos links"), Some(Ok));
        assert_eq!(pdf.tab_pela_estrutura(), 1);
        assert_eq!(pdf.tab_pela_estrutura(), 0, "já estava");
        assert_eq!(nivel(&pdf, "Ordem de tabulação"), Some(Ok));
        assert_eq!(nivel(&pdf, "Texto de verdade"), Some(Ok), "a página de teste tem texto");
    }
}
