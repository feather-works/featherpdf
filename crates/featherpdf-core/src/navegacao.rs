//! Marcadores (o sumário do PDF) e arquivos anexados, para os painéis laterais.

use std::collections::{HashMap, HashSet};

use lopdf::{dictionary, Dictionary, Object};

use super::DocumentoPdf;

#[derive(Debug, Clone, PartialEq)]
pub struct Marcador {
    /// 1 = primeiro nível.
    pub nivel: usize,
    pub titulo: String,
    pub pagina: u32,
    /// Altura (pontos do PDF) que o destino põe no topo da tela: /XYZ, /FitH, /FitBH e /FitR. `None`: a página inteira.
    pub topo: Option<f32>,
}

/// Um link da página: o índice dele em /Annots, a área clicável e para onde vai.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkPdf {
    pub indice: usize,
    pub caixa: [f32; 4],
    pub destino: Option<crate::Destino>,
    /// Destino dentro do documento com altura (/XYZ, /FitH…): onde fica o topo da tela, em pontos do PDF.
    pub topo: Option<f32>,
    /// Contorno visível do link (`None` = invisível, o comum).
    pub borda: Option<BordaLink>,
}

/// Como o contorno do link aparece: cor (0–1), largura em pontos e o traço.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BordaLink {
    pub cor: [f32; 3],
    pub largura: f32,
    pub estilo: EstiloBorda,
}

/// Destino com nome (o que outro PDF ou um link usa como "arquivo.pdf#nome").
#[derive(Debug, Clone, PartialEq)]
pub struct DestinoNomeado {
    pub nome: String,
    /// `None`: aponta para página que não existe mais.
    pub pagina: Option<u32>,
    /// Altura do topo (/XYZ, /FitH…), em pontos do PDF.
    pub topo: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstiloBorda { Cheia, Tracejada, Sublinhado }

/// Para onde [`DocumentoPdf::mover_marcador`] leva o item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoverMarcador {
    /// Troca de lugar com o irmão de cima.
    Subir,
    /// Troca de lugar com o irmão de baixo.
    Descer,
    /// Vira o último filho do irmão de cima.
    Dentro,
    /// Sai do pai e fica logo depois dele.
    Fora,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Anexo {
    pub nome: String,
    pub tamanho: usize,
    /// Página do comentário de clipe (/FileAttachment) que traz o arquivo; `None`: anexo do documento.
    pub pagina: Option<u32>,
}

fn resolver<'a>(doc: &'a lopdf::Document, o: &'a Object) -> Option<&'a Object> {
    match o { Object::Reference(r) => doc.get_object(*r).ok(), o => Some(o) }
}

/// Um `/FPJuntar` que já vem no arquivo (página, objeto qualquer) seria tratado como marcador do PDF que
/// entrou: ganharia /Parent do sumário e quebraria a árvore de páginas.
fn tirar_marcas_de_juntar(doc: &mut lopdf::Document) {
    for o in doc.objects.values_mut() {
        match o { Object::Dictionary(d) => { d.remove(b"FPJuntar"); } Object::Stream(s) => { s.dict.remove(b"FPJuntar"); } _ => {} }
    }
}

/// Nome de destino para mostrar: UTF-16 com BOM, senão UTF-8 (como gravamos), senão PDFDocEncoding.
/// Troca o nome do destino nos /Dest (link, marcador) e nos /D das ações GoTo, também dentro de outros
/// dicionários (a /A de um link, a /Next de uma ação). O GoToR aponta para outro arquivo: fica.
pub(crate) fn trocar_destino(o: &mut Object, trocas: &HashMap<Vec<u8>, Vec<u8>>) {
    match o {
        Object::Dictionary(d) => {
            let goto = d.get(b"S").and_then(Object::as_name).ok() == Some(b"GoTo");
            for (k, v) in d.iter_mut() {
                let nome = match v { Object::String(s, _) | Object::Name(s) => trocas.get(s), _ => None };
                match nome {
                    Some(novo) if k == b"Dest" || (k == b"D" && goto) => *v = Object::String(novo.clone(), lopdf::StringFormat::Hexadecimal),
                    _ => trocar_destino(v, trocas),
                }
            }
        }
        Object::Array(a) => for x in a { trocar_destino(x, trocas) },
        _ => {}
    }
}

pub(crate) fn nome_legivel(nome: &[u8]) -> String {
    let texto = || lopdf::decode_text_string(&Object::String(nome.to_vec(), lopdf::StringFormat::Literal)).ok();
    if nome.starts_with(&[0xFE, 0xFF]) { if let Some(t) = texto() { return t; } }
    String::from_utf8(nome.to_vec()).ok().or_else(texto).unwrap_or_else(|| String::from_utf8_lossy(nome).into_owned())
}

/// O contorno que o link mostra: largura de /BS /W ou do 3º número de /Border, cor de /C.
/// Sem /C ou com largura 0, nada aparece (o padrão de /Border é largura 1, mas sem cor não há traço).
fn borda_do_link(doc: &lopdf::Document, d: &Dictionary) -> Option<BordaLink> {
    let num = |o: &Object| resolver(doc, o).and_then(|n| n.as_float().ok());
    let bs = d.get(b"BS").ok().and_then(|b| resolver(doc, b)).and_then(|b| b.as_dict().ok());
    let borda = d.get(b"Border").ok().and_then(|b| resolver(doc, b)).and_then(|b| b.as_array().ok());
    let largura = bs.and_then(|b| b.get(b"W").ok()).and_then(num)
        .or_else(|| borda.and_then(|b| b.get(2)).and_then(num)).unwrap_or(0.0);
    let cor: Vec<f32> = d.get(b"C").ok().and_then(|c| resolver(doc, c)).and_then(|c| c.as_array().ok())?.iter().filter_map(num).collect();
    let cor = match cor[..] { [r, g, b] => [r, g, b], [c] => [c; 3], _ => return None };
    if largura <= 0.0 { return None; }
    let estilo = match bs.and_then(|b| b.get(b"S").ok()).and_then(|s| s.as_name().ok()) {
        Some(b"D") => EstiloBorda::Tracejada,
        Some(b"U") => EstiloBorda::Sublinhado,
        Some(_) => EstiloBorda::Cheia,
        None if borda.is_some_and(|b| b.len() > 3) => EstiloBorda::Tracejada,
        None => EstiloBorda::Cheia,
    };
    Some(BordaLink { cor, largura, estilo })
}

/// O outro PDF de um `/GoToR`: o caminho (`/F` direto ou o /UF ou /F do dicionário de arquivo) e a
/// página (por número) ou o nome do destino de lá.
fn arquivo_do_link(doc: &lopdf::Document, a: &Dictionary) -> Option<crate::Destino> {
    let f = resolver(doc, a.get(b"F").ok()?)?;
    let caminho = match f {
        Object::Dictionary(d) => d.get(b"UF").or_else(|_| d.get(b"F")).ok().and_then(|x| resolver(doc, x)).and_then(|x| lopdf::decode_text_string(x).ok()),
        outro => lopdf::decode_text_string(outro).ok(),
    }?;
    let caminho = caminho.trim().to_string();
    if caminho.is_empty() { return None; }
    let d = a.get(b"D").ok().and_then(|d| resolver(doc, d));
    if let Some(Object::Name(n) | Object::String(n, _)) = d {
        let nome = nome_legivel(n);
        if !nome.trim().is_empty() { return Some(crate::Destino::ArquivoNomeado(caminho, nome)); }
    }
    let pagina = d.and_then(|d| d.as_array().ok()).and_then(|v| v.first())
        .and_then(|n| n.as_i64().ok()).and_then(|n| u32::try_from(n).ok()).map_or(1, |n| n.saturating_add(1));
    Some(crate::Destino::Arquivo(caminho, pagina))
}

impl DocumentoPdf {
    /// O sumário na ordem do PDF (vazio quando o arquivo não tem). Item sem destino na
    /// página do documento sai com `pagina` 0; o índice na lista é o que as edições recebem.
    pub fn marcadores(&self) -> Vec<Marcador> {
        let doc = &self.documento;
        let numeros: std::collections::HashMap<lopdf::ObjectId, u32> = self.ids_paginas().into_iter().zip(1..).collect();
        self.itens_do_sumario().into_iter().filter_map(|(id, nivel)| {
            let d = doc.get_dictionary(id).ok()?;
            let titulo = d.get(b"Title").ok().and_then(|t| resolver(doc, t)).and_then(|t| lopdf::decode_text_string(t).ok()).unwrap_or_default();
            let destino = d.get(b"Dest").ok().or_else(|| d.get(b"A").ok().and_then(|a| resolver(doc, a)).and_then(|a| a.as_dict().ok())
                .filter(|a| a.get(b"S").and_then(Object::as_name).ok() == Some(b"GoTo")).and_then(|a| a.get(b"D").ok()));
            let (pagina, topo) = destino.and_then(|x| self.ponto_do_destino(x, &numeros)).unwrap_or((0, None));
            Some(Marcador { nivel, titulo, pagina, topo })
        }).collect()
    }

    /// Marcadores sem filhos que levam a uma das páginas `saem` (excluídas): ficariam na lista
    /// sem levar a lugar nenhum.
    pub(crate) fn tirar_marcadores_de(&mut self, saem: &std::collections::HashSet<lopdf::ObjectId>) {
        let doc = &self.documento;
        let alvo = |id: lopdf::ObjectId| -> Option<lopdf::ObjectId> {
            let d = doc.get_dictionary(id).ok()?;
            let destino = d.get(b"Dest").ok().or_else(|| d.get(b"A").ok().and_then(|a| resolver(doc, a)).and_then(|a| a.as_dict().ok())
                .filter(|a| a.get(b"S").and_then(Object::as_name).ok() == Some(b"GoTo")).and_then(|a| a.get(b"D").ok()))?;
            let mut atual = resolver(doc, destino)?;
            for _ in 0..4 {
                match atual {
                    Object::Array(v) => return v.first()?.as_reference().ok(),
                    Object::Dictionary(d) => atual = d.get(b"D").ok().and_then(|x| resolver(doc, x))?,
                    Object::Name(n) | Object::String(n, _) => atual = self.destino_com_nome(n)?,
                    _ => return None,
                }
            }
            None
        };
        let mortos: Vec<lopdf::ObjectId> = self.itens_do_sumario().into_iter().map(|(id, _)| id)
            .filter(|&id| self.filhos_do_sumario(id).is_empty() && alvo(id).is_some_and(|p| saem.contains(&p))).collect();
        if mortos.is_empty() { return; }
        self.soltar_sumario_do_catalogo();
        for id in mortos { let _ = self.desligar_do_sumario(id); }
        self.recontar_sumario();
    }

    /// Tira os links e os marcadores sem filhos cujo destino é uma página que não existe
    /// neste PDF (sobra de páginas excluídas em outro programa). Link para endereço, arquivo
    /// ou programa e marcador sem destino (só título) ficam. Devolve (links, marcadores).
    pub(crate) fn tirar_destinos_quebrados(&mut self) -> (usize, usize) {
        let numeros: std::collections::HashMap<lopdf::ObjectId, u32> = self.ids_paginas().into_iter().zip(1..).collect();
        let total = numeros.len() as u32;
        let doc = &self.documento;
        // Destino interno de um dicionário de link ou marcador: /Dest ou ação GoTo /D.
        let destino = |d: &Dictionary| -> Option<Object> {
            d.get(b"Dest").ok().or_else(|| d.get(b"A").ok().and_then(|a| resolver(doc, a)).and_then(|a| a.as_dict().ok())
                .filter(|a| a.get(b"S").and_then(Object::as_name).ok() == Some(b"GoTo")).and_then(|a| a.get(b"D").ok())).cloned()
        };
        let quebrado = |d: &Dictionary| destino(d).is_some_and(|x| !self.pagina_do_destino(&x, &numeros).is_some_and(|p| (1..=total).contains(&p)));
        let mut paginas_mudam = Vec::new();
        let mut links = 0;
        for &pagina in numeros.keys() {
            let lista = self.lista_anotacoes(pagina);
            let ficam: Vec<Object> = lista.iter().filter(|a| !resolver(doc, a).and_then(|o| o.as_dict().ok())
                .is_some_and(|d| d.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Link") && quebrado(d))).cloned().collect();
            if ficam.len() < lista.len() { links += lista.len() - ficam.len(); paginas_mudam.push((pagina, ficam)); }
        }
        let mortos: Vec<lopdf::ObjectId> = self.itens_do_sumario().into_iter().map(|(id, _)| id)
            .filter(|&id| self.filhos_do_sumario(id).is_empty() && doc.get_dictionary(id).is_ok_and(|d| quebrado(d))).collect();
        for (pagina, ficam) in paginas_mudam {
            if let Ok(p) = self.documento.get_dictionary_mut(pagina) { p.set("Annots", ficam); }
        }
        let marcadores = mortos.len();
        if !mortos.is_empty() {
            self.soltar_sumario_do_catalogo();
            for id in mortos { let _ = self.desligar_do_sumario(id); }
            self.recontar_sumario();
        }
        (links, marcadores)
    }

    /// Raiz do sumário (/Outlines do catálogo), quando é uma referência.
    fn raiz_do_sumario(&self) -> Option<lopdf::ObjectId> {
        self.documento.catalog().ok()?.get(b"Outlines").ok()?.as_reference().ok()
    }

    /// Alguns programas gravam o /Outlines dentro do catálogo: vira objeto próprio, senão
    /// criar um marcador gravaria uma raiz nova por cima do sumário que já existe.
    fn soltar_sumario_do_catalogo(&mut self) {
        let dentro = self.documento.catalog().ok().and_then(|c| c.get(b"Outlines").ok()).and_then(|o| o.as_dict().ok()).cloned();
        if let Some(d) = dentro {
            let id = self.documento.add_object(d);
            if let Ok(c) = self.documento.catalog_mut() { c.set("Outlines", id); }
        }
    }

    /// Filhos de um nó do sumário, pela corrente First → Next (com guarda contra volta em círculo).
    fn filhos_do_sumario(&self, id: lopdf::ObjectId) -> Vec<lopdf::ObjectId> {
        let doc = &self.documento;
        let primeiro = doc.get_dictionary(id).ok().and_then(|d| d.get(b"First").ok()).and_then(|o| o.as_reference().ok());
        self.corrente_do_sumario(primeiro)
    }

    /// A corrente de irmãos a partir de `primeiro` (Next → Next…).
    fn corrente_do_sumario(&self, primeiro: Option<lopdf::ObjectId>) -> Vec<lopdf::ObjectId> {
        let doc = &self.documento;
        let mut saida = Vec::new();
        let mut vistos = std::collections::HashSet::new();
        let mut proximo = primeiro;
        while let Some(f) = proximo {
            // Referência solta (/Next para objeto que não existe) para a corrente: senão o índice
            // das edições contaria um item que a lista da tela não mostra.
            if !vistos.insert(f) || saida.len() >= 100_000 || doc.get_dictionary(f).is_err() { break; }
            saida.push(f);
            proximo = doc.get_dictionary(f).ok().and_then(|d| d.get(b"Next").ok()).and_then(|o| o.as_reference().ok());
        }
        saida
    }

    /// Todos os itens do sumário em ordem de leitura, com o nível (1 = primeiro).
    fn itens_do_sumario(&self) -> Vec<(lopdf::ObjectId, usize)> {
        // O /Outlines pode ser objeto próprio ou estar dentro do catálogo (só leitura aqui).
        let (topo, raiz) = match self.raiz_do_sumario() {
            Some(r) => (self.filhos_do_sumario(r), Some(r)),
            None => (self.corrente_do_sumario(self.documento.catalog().ok().and_then(|c| c.get(b"Outlines").ok())
                .and_then(|o| o.as_dict().ok()).and_then(|d| d.get(b"First").ok()).and_then(|o| o.as_reference().ok())), None),
        };
        let mut saida = Vec::new();
        let mut vistos: std::collections::HashSet<lopdf::ObjectId> = raiz.into_iter().collect();
        let mut pilha: Vec<(lopdf::ObjectId, usize)> = topo.into_iter().rev().map(|f| (f, 1)).collect();
        while let Some((id, nivel)) = pilha.pop() {
            if !vistos.insert(id) || saida.len() >= 100_000 { continue; }
            saida.push((id, nivel));
            pilha.extend(self.filhos_do_sumario(id).into_iter().rev().map(|f| (f, nivel + 1)));
        }
        saida
    }

    /// Só nas edições: antes de mexer, o sumário embutido no catálogo vira objeto próprio.
    fn item_do_sumario(&mut self, i: usize) -> Result<lopdf::ObjectId, String> {
        self.soltar_sumario_do_catalogo();
        self.itens_do_sumario().get(i).map(|(id, _)| *id).ok_or_else(|| "Marcador inexistente.".to_string())
    }

    /// Refaz o /Count de cada nó (aberto = positivo, fechado = negativo) depois de mudar a árvore.
    fn recontar_sumario(&mut self) {
        // `vistos`: um nó que aparece de novo (sumário em círculo) não é contado outra vez;
        // sem isso dois irmãos apontando para o pai davam 2^64 chamadas.
        fn contar(pdf: &mut DocumentoPdf, id: lopdf::ObjectId, raiz: bool, fundo: usize,
            vistos: &mut std::collections::HashSet<lopdf::ObjectId>) -> i64 {
            let filhos: Vec<_> = pdf.filhos_do_sumario(id).into_iter().filter(|f| vistos.insert(*f)).collect();
            let n: i64 = if fundo > 64 { 0 } else { filhos.iter().map(|&f| 1 + contar(pdf, f, false, fundo + 1, vistos)).sum() };
            let Ok(d) = pdf.documento.get_dictionary_mut(id) else { return 0 };
            let aberto = raiz || d.get(b"Count").and_then(Object::as_i64).is_ok_and(|c| c > 0);
            if filhos.is_empty() { d.remove(b"Count"); } else { d.set("Count", if aberto { n } else { -n }); }
            if aberto { n } else { 0 }
        }
        if let Some(raiz) = self.raiz_do_sumario() { contar(self, raiz, true, 0, &mut std::iter::once(raiz).collect()); }
    }

    /// Troca o título do marcador `i` (na ordem de [`Self::marcadores`]).
    pub fn renomear_marcador(&mut self, i: usize, titulo: &str) -> Result<(), String> {
        let titulo = titulo.trim();
        if titulo.is_empty() { return Err("Escreva o nome do marcador.".into()); }
        let id = self.item_do_sumario(i)?;
        self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Title", lopdf::text_string(titulo));
        self.modificado = true;
        Ok(())
    }

    fn referencia(&self, id: lopdf::ObjectId, chave: &[u8]) -> Option<lopdf::ObjectId> {
        self.documento.get_dictionary(id).ok()?.get(chave).ok()?.as_reference().ok()
    }

    fn por_ou_tirar(&mut self, alvo: lopdf::ObjectId, chave: &str, valor: Option<lopdf::ObjectId>) {
        if let Ok(d) = self.documento.get_dictionary_mut(alvo) {
            match valor { Some(v) => d.set(chave, v), None => { d.remove(chave.as_bytes()); } }
        }
    }

    /// Antes de juntar este PDF a outro: destino por nome vira o vetor da página (os nomes são
    /// deste arquivo; no outro, `section.1` levaria à seção dele) e os marcadores de primeiro
    /// nível ganham `/FPJuntar` com a ordem, para o outro pendurá-los depois de renumerar.
    pub(crate) fn preparar_para_juntar(&mut self) {
        let nomeado = |o: &Object| matches!(o, Object::Name(_) | Object::String(..));
        let mut trocas: Vec<(lopdf::ObjectId, Option<&'static str>, &'static str, Object)> = Vec::new();
        for (&id, o) in &self.documento.objects {
            let Ok(d) = o.as_dict() else { continue };
            let vetor = |n: &Object| {
                let nome = match n { Object::Name(b) | Object::String(b, _) => b.as_slice(), _ => return None };
                let v = self.destino_com_nome(nome)?;
                match v { Object::Dictionary(x) => x.get(b"D").ok().and_then(|d| resolver(&self.documento, d)).cloned(), o => Some(o.clone()) }
            };
            if let Some(v) = d.get(b"Dest").ok().filter(|o| nomeado(o)).and_then(vetor) { trocas.push((id, None, "Dest", v)); }
            if d.get(b"S").and_then(Object::as_name).is_ok_and(|s| s == b"GoTo") {
                if let Some(v) = d.get(b"D").ok().filter(|o| nomeado(o)).and_then(vetor) { trocas.push((id, None, "D", v)); }
            }
            if let Ok(a) = d.get(b"A").and_then(Object::as_dict) {
                if a.get(b"S").and_then(Object::as_name).is_ok_and(|s| s == b"GoTo") {
                    if let Some(v) = a.get(b"D").ok().filter(|o| nomeado(o)).and_then(vetor) { trocas.push((id, Some("A"), "D", v)); }
                }
            }
        }
        for (id, dentro, chave, v) in trocas {
            let Ok(d) = self.documento.get_dictionary_mut(id) else { continue };
            match dentro {
                Some(k) => if let Ok(a) = d.get_mut(k.as_bytes()).and_then(Object::as_dict_mut) { a.set(chave, v); },
                None => d.set(chave, v),
            }
        }
        self.soltar_sumario_do_catalogo();
        tirar_marcas_de_juntar(&mut self.documento);
        if let Some(raiz) = self.raiz_do_sumario() {
            for (i, f) in self.filhos_do_sumario(raiz).into_iter().enumerate() {
                if let Ok(d) = self.documento.get_dictionary_mut(f) { d.set("FPJuntar", i as i64); }
            }
        }
    }

    /// Antes de juntar, no documento que recebe: um `/FPJuntar` que já viesse no arquivo seria pendurado no sumário.
    pub(crate) fn tirar_marcas_de_juntar(&mut self) { tirar_marcas_de_juntar(&mut self.documento); }

    /// Depois de juntar: os marcadores com `/FPJuntar` (do PDF que entrou) vão para o fim do
    /// primeiro nível deste sumário, na ordem que tinham.
    pub(crate) fn pendurar_marcadores_juntados(&mut self) {
        let mut vindos: Vec<(i64, lopdf::ObjectId)> = self.documento.objects.iter()
            .filter_map(|(&id, o)| Some((o.as_dict().ok()?.get(b"FPJuntar").ok()?.as_i64().ok()?, id))).collect();
        if vindos.is_empty() { return; }
        vindos.sort();
        for &(_, id) in &vindos { if let Ok(d) = self.documento.get_dictionary_mut(id) { d.remove(b"FPJuntar"); } }
        self.soltar_sumario_do_catalogo();
        let raiz = match self.raiz_do_sumario() {
            Some(r) => r,
            None => {
                let r = self.documento.add_object(dictionary! { "Type" => "Outlines" });
                let Ok(c) = self.documento.catalog_mut() else { return };
                c.set("Outlines", r);
                r
            }
        };
        for (_, id) in vindos {
            let ultimo = self.filhos_do_sumario(raiz).last().copied();
            self.ligar_no_sumario(id, raiz, ultimo);
        }
        self.recontar_sumario();
    }

    /// O pai e os irmãos de antes e de depois do nó, tirados do percurso First → Next (o que
    /// a tela mostra), não do /Parent e do /Prev do arquivo: há geradores que não os gravam,
    /// e confiar neles apagava marcadores ao excluir ou mover.
    fn lugar_no_sumario(&self, id: lopdf::ObjectId) -> Result<(lopdf::ObjectId, Option<lopdf::ObjectId>, Option<lopdf::ObjectId>), String> {
        let raiz = self.raiz_do_sumario().ok_or("Sumário sem raiz.")?;
        let mut vistos = std::collections::HashSet::from([raiz]);
        let mut pilha = vec![raiz];
        while let Some(pai) = pilha.pop() {
            let irmaos = self.filhos_do_sumario(pai);
            if let Some(p) = irmaos.iter().position(|&f| f == id) {
                return Ok((pai, p.checked_sub(1).map(|a| irmaos[a]), irmaos.get(p + 1).copied()));
            }
            pilha.extend(irmaos.into_iter().filter(|f| vistos.insert(*f)));
        }
        Err("O marcador saiu do sumário.".into())
    }

    /// Solta o nó da corrente dos irmãos (ele e os de dentro continuam no arquivo, sem pai).
    fn desligar_do_sumario(&mut self, id: lopdf::ObjectId) -> Result<(), String> {
        let (pai, antes, depois) = self.lugar_no_sumario(id)?;
        match antes { Some(a) => self.por_ou_tirar(a, "Next", depois), None => self.por_ou_tirar(pai, "First", depois) }
        match depois { Some(n) => self.por_ou_tirar(n, "Prev", antes), None => self.por_ou_tirar(pai, "Last", antes) }
        Ok(())
    }

    /// Põe o nó dentro de `pai`, logo depois de `anterior` (ou como primeiro filho).
    fn ligar_no_sumario(&mut self, id: lopdf::ObjectId, pai: lopdf::ObjectId, anterior: Option<lopdf::ObjectId>) {
        let seguinte = match anterior { Some(a) => self.referencia(a, b"Next"), None => self.referencia(pai, b"First") };
        self.por_ou_tirar(id, "Parent", Some(pai));
        self.por_ou_tirar(id, "Prev", anterior);
        self.por_ou_tirar(id, "Next", seguinte);
        match anterior { Some(a) => self.por_ou_tirar(a, "Next", Some(id)), None => self.por_ou_tirar(pai, "First", Some(id)) }
        match seguinte { Some(n) => self.por_ou_tirar(n, "Prev", Some(id)), None => self.por_ou_tirar(pai, "Last", Some(id)) }
        // O pai fechado esconderia o item: abre (Count positivo; o recontar acerta o número).
        if Some(pai) != self.raiz_do_sumario() {
            if let Ok(d) = self.documento.get_dictionary_mut(pai) { d.set("Count", 1); }
        }
    }

    fn posicao_no_sumario(&self, id: lopdf::ObjectId) -> Result<usize, String> {
        self.itens_do_sumario().iter().position(|(x, _)| *x == id).ok_or_else(|| "O marcador saiu do sumário.".into())
    }

    /// Tira o marcador `i` e os que estão dentro dele.
    pub fn excluir_marcador(&mut self, i: usize) -> Result<(), String> {
        let id = self.item_do_sumario(i)?;
        self.desligar_do_sumario(id)?;
        self.recontar_sumario();
        self.modificado = true;
        Ok(())
    }

    /// Marcador novo para a página `pagina`: logo depois do marcador `depois_de`, no mesmo
    /// nível, ou no fim do primeiro nível. Devolve o índice dele na lista.
    pub fn criar_marcador(&mut self, titulo: &str, pagina: u32, depois_de: Option<usize>) -> Result<usize, String> {
        let (id, raiz) = self.novo_marcador(titulo, pagina)?;
        let (pai, anterior) = match depois_de {
            Some(i) => { let a = self.item_do_sumario(i)?; (self.lugar_no_sumario(a).map_or(raiz, |l| l.0), Some(a)) }
            None => (raiz, self.filhos_do_sumario(raiz).last().copied()),
        };
        self.ligar_no_sumario(id, pai, anterior);
        self.recontar_sumario();
        self.modificado = true;
        self.posicao_no_sumario(id)
    }

    /// Marcadores tirados dos títulos (letra maior que o texto comum, a mesma régua do Criar tags): 1,6× vira
    /// marcador de primeiro nível; 1,25×, de segundo, dentro do último de primeiro. Só num PDF sem marcadores.
    /// Linhas seguidas do mesmo tamanho viram um título só. Devolve quantos criou.
    pub fn marcadores_dos_titulos(&mut self) -> Result<usize, String> {
        if !self.itens_do_sumario().is_empty() { return Err("Este PDF já tem marcadores; apague-os antes para criar pelos títulos.".into()); }
        // Linhas de cada página: texto, tamanho e o topo da caixa.
        let mut linhas: Vec<(u32, String, f32, f32)> = Vec::new();
        for p in 1..=self.total_paginas() {
            let Ok((mut itens, _, _)) = self.conteudo(p) else { continue };
            itens.sort_by(|a, b| b.caixa[3].total_cmp(&a.caixa[3]).then(a.caixa[0].total_cmp(&b.caixa[0])));
            let mut da_pagina: Vec<(u32, String, f32, f32)> = Vec::new();
            // Texto em pé (nota de margem girada, página com /Rotate): a altura da caixa não é o tamanho da letra.
            for i in itens.into_iter().filter(|i| i.caixa[3] - i.caixa[1] <= (i.caixa[2] - i.caixa[0]).max(1.0) * 1.5 || i.texto.chars().count() < 2) {
                match da_pagina.last_mut() {
                    Some(l) if (l.2 - i.tamanho).abs() < 0.6 && (l.3 - i.caixa[3]).abs() < i.tamanho * 0.4 => { l.1.push(' '); l.1.push_str(&i.texto); }
                    _ => da_pagina.push((p, i.texto, i.tamanho, i.caixa[3])),
                }
            }
            linhas.extend(da_pagina);
        }
        let letras = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).count();
        let mut tamanhos: Vec<(f32, usize)> = linhas.iter().map(|l| (l.2, letras(&l.1))).collect();
        tamanhos.sort_by(|a, b| a.0.total_cmp(&b.0));
        let total: usize = tamanhos.iter().map(|t| t.1).sum();
        let mut soma = 0;
        let comum = tamanhos.iter().find(|t| { soma += t.1; soma * 2 >= total }).map_or(0.0, |t| t.0);
        if comum <= 0.0 { return Err("Nenhum texto para achar títulos (página escaneada sem OCR?).".into()); }
        // Título: curto, com letra, e maior que o comum. Duas linhas seguidas do mesmo título se juntam.
        let mut titulos: Vec<(u32, String, u8, f32)> = Vec::new();
        let mut anterior: Option<(u32, f32, f32)> = None;
        for (p, t, tam, topo) in linhas {
            let nivel = if tam >= comum * 1.6 { 1 } else if tam >= comum * 1.25 { 2 } else { anterior = None; continue };
            if !(2..=120).contains(&letras(&t)) { anterior = None; continue; }
            match (titulos.last_mut(), anterior) {
                (Some(u), Some((ap, at, atopo))) if ap == p && (at - tam).abs() < 0.6 && atopo - topo < tam * 1.8 && u.1.len() < 160 => { u.1.push(' '); u.1.push_str(&t); }
                _ => titulos.push((p, t, nivel, topo)),
            }
            anterior = Some((p, tam, topo));
        }
        // Cabeçalho corrido (o mesmo texto grande na mesma altura em várias páginas) não é sumário; o mesmo
        // título em capítulos diferentes ("Introdução" em cada um) cai em alturas diferentes e fica.
        let chave = |t: &(u32, String, u8, f32)| (t.1.clone(), (t.3 / 4.0).round() as i32);
        let mut contagem: HashMap<(String, i32), usize> = HashMap::new();
        for t in &titulos { *contagem.entry(chave(t)).or_default() += 1; }
        let repetidos: HashSet<(String, i32)> = contagem.into_iter().filter(|&(_, n)| n > 3).map(|(k, _)| k).collect();
        titulos.retain(|t| !repetidos.contains(&chave(t)));
        // Muitos de segundo nível: fica só o primeiro.
        if titulos.len() > 200 { titulos.retain(|t| t.2 == 1); }
        if titulos.is_empty() { return Err("Não achei títulos: o texto todo tem o mesmo tamanho de letra.".into()); }
        let mut pai: Option<usize> = None;
        for (p, t, nivel, topo) in &titulos {
            let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
            let i = match (nivel, pai) {
                (2, Some(i)) => self.criar_marcador_dentro(&t, *p, i)?,
                (1, _) => { let i = self.criar_marcador(&t, *p, None)?; pai = Some(i); i }
                _ => self.criar_marcador(&t, *p, None)?,
            };
            // Leva ao título (topo da linha com folga), mantendo o zoom de quem lê.
            let (id, pg) = (self.item_do_sumario(i)?, self.id_pagina(*p)?);
            if let Ok(d) = self.documento.get_dictionary_mut(id) {
                d.set("Dest", vec![Object::Reference(pg), Object::Name(b"XYZ".to_vec()), Object::Null, Object::Real(topo + 6.0), Object::Null]);
            }
        }
        Ok(titulos.len())
    }

    /// Marcador novo dentro do marcador `pai` (o último dos filhos dele). Devolve o índice.
    pub fn criar_marcador_dentro(&mut self, titulo: &str, pagina: u32, pai: usize) -> Result<usize, String> {
        let pai = self.item_do_sumario(pai)?;
        let (id, _) = self.novo_marcador(titulo, pagina)?;
        let ultimo = self.filhos_do_sumario(pai).last().copied();
        self.ligar_no_sumario(id, pai, ultimo);
        self.recontar_sumario();
        self.modificado = true;
        self.posicao_no_sumario(id)
    }

    /// O dicionário do item novo (ainda fora da árvore) e a raiz, criada se o PDF não tinha sumário.
    fn novo_marcador(&mut self, titulo: &str, pagina: u32) -> Result<(lopdf::ObjectId, lopdf::ObjectId), String> {
        let titulo = titulo.trim();
        if titulo.is_empty() { return Err("Escreva o nome do marcador.".into()); }
        let pagina_id = self.id_pagina(pagina)?;
        self.soltar_sumario_do_catalogo();
        let raiz = match self.raiz_do_sumario() {
            Some(r) => r,
            None => {
                let r = self.documento.add_object(dictionary! { "Type" => "Outlines" });
                self.documento.catalog_mut().map_err(|e| e.to_string())?.set("Outlines", r);
                r
            }
        };
        let id = self.documento.add_object(dictionary! {
            "Title" => lopdf::text_string(titulo),
            "Dest" => vec![Object::Reference(pagina_id), Object::Name(b"Fit".to_vec())],
        });
        Ok((id, raiz))
    }

    /// O marcador `i` passa a levar à página `pagina` (troca o destino ou a ação que tinha).
    pub fn trocar_pagina_marcador(&mut self, i: usize, pagina: u32) -> Result<(), String> {
        let id = self.item_do_sumario(i)?;
        let pagina_id = self.id_pagina(pagina)?;
        let d = self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?;
        d.remove(b"A");
        d.set("Dest", vec![Object::Reference(pagina_id), Object::Name(b"Fit".to_vec())]);
        self.modificado = true;
        Ok(())
    }

    /// Muda o marcador `i` de lugar (com os de dentro) e devolve o índice novo.
    pub fn mover_marcador(&mut self, i: usize, para: MoverMarcador) -> Result<usize, String> {
        let id = self.item_do_sumario(i)?;
        let raiz = self.raiz_do_sumario().ok_or("Sumário sem raiz.")?;
        let (pai, antes, depois) = self.lugar_no_sumario(id)?;
        let (novo_pai, anterior) = match para {
            MoverMarcador::Subir => {
                let a = antes.ok_or("Já é o primeiro do nível.")?;
                (pai, self.lugar_no_sumario(a)?.1)
            }
            MoverMarcador::Descer => (pai, Some(depois.ok_or("Já é o último do nível.")?)),
            MoverMarcador::Dentro => {
                let a = antes.ok_or("Não há marcador acima, no mesmo nível, para entrar.")?;
                (a, self.filhos_do_sumario(a).last().copied())
            }
            MoverMarcador::Fora => {
                if pai == raiz { return Err("Já está no primeiro nível.".into()); }
                (self.lugar_no_sumario(pai)?.0, Some(pai))
            }
        };
        self.desligar_do_sumario(id)?;
        self.ligar_no_sumario(id, novo_pai, anterior);
        self.recontar_sumario();
        self.modificado = true;
        self.posicao_no_sumario(id)
    }

    /// Links da página (começando em 1): caixa em pontos do PDF e para onde vão. Só endereço
    /// http(s)/mailto e página do próprio documento; o resto (abrir arquivo, rodar programa) fica de fora.
    pub fn links(&self, pagina: u32) -> Vec<([f32; 4], crate::Destino)> {
        self.links_da_pagina(pagina).into_iter().filter_map(|l| Some((l.caixa, l.destino?))).collect()
    }

    /// Como [`links`](Self::links), com a altura do destino interno (o clique rola até ela).
    pub fn links_com_topo(&self, pagina: u32) -> Vec<([f32; 4], crate::Destino, Option<f32>)> {
        self.links_da_pagina(pagina).into_iter().filter_map(|l| Some((l.caixa, l.destino?, l.topo))).collect()
    }

    /// Todos os links da página, com o índice na lista de anotações (para apagar ou trocar o
    /// destino). `destino` fica `None` no que não abrimos (arquivo, programa, script…).
    pub fn links_da_pagina(&self, pagina: u32) -> Vec<LinkPdf> {
        let doc = &self.documento;
        let Ok(id) = self.id_pagina(pagina) else { return Vec::new() };
        let numeros: std::collections::HashMap<lopdf::ObjectId, u32> = self.ids_paginas().into_iter().zip(1..).collect();
        let mut saida = Vec::new();
        for (indice, anotacao) in self.lista_anotacoes(id).into_iter().enumerate() {
            let Some(d) = resolver(doc, &anotacao).and_then(|o| o.as_dict().ok()) else { continue };
            if d.get(b"Subtype").and_then(Object::as_name).ok() != Some(b"Link") { continue; }
            let Ok(caixa) = d.get(b"Rect").and_then(Object::as_array) else { continue };
            let v: Vec<f32> = caixa.iter().filter_map(|n| resolver(doc, n)).filter_map(|n| n.as_float().ok()).collect();
            let [x0, y0, x1, y1] = v[..] else { continue };
            let caixa = [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)];
            let acao = d.get(b"A").ok().and_then(|a| resolver(doc, a)).and_then(|a| a.as_dict().ok());
            let mut topo = None;
            let mut interno = |x: &Object| self.ponto_do_destino(x, &numeros).map(|(p, t)| { topo = t; crate::Destino::Pagina(p) });
            let destino = match acao {
                Some(a) => match a.get(b"S").and_then(Object::as_name).ok() {
                    Some(b"URI") => a.get(b"URI").ok().and_then(|u| resolver(doc, u)).and_then(|u| u.as_str().ok())
                        .map(|u| String::from_utf8_lossy(u).trim().to_string())
                        .filter(|u| ["http://", "https://", "mailto:"].iter().any(|e| u.to_ascii_lowercase().starts_with(e)))
                        .map(crate::Destino::Endereco),
                    Some(b"GoTo") => a.get(b"D").ok().and_then(&mut interno),
                    Some(b"GoToR") => arquivo_do_link(doc, a),
                    _ => None,
                },
                None => d.get(b"Dest").ok().and_then(&mut interno),
            };
            saida.push(LinkPdf { indice, caixa, destino, topo, borda: borda_do_link(doc, d) });
        }
        saida
    }

    fn link_existe(&self, pagina: u32, indice: usize) -> Result<(), String> {
        if self.links_da_pagina(pagina).iter().any(|l| l.indice == indice) { Ok(()) } else { Err("Esse link não existe mais.".into()) }
    }

    /// Apaga o link `indice` (índice na lista de anotações, de [`Self::links_da_pagina`]).
    pub fn apagar_link(&mut self, pagina: u32, indice: usize) -> Result<(), String> {
        self.link_existe(pagina, indice)?;
        self.apagar_anotacao(pagina, indice)
    }

    /// O link `indice` passa a abrir `destino` (endereço ou página); a área clicável fica.
    pub fn trocar_destino_link(&mut self, pagina: u32, indice: usize, destino: crate::Destino) -> Result<(), String> {
        self.link_existe(pagina, indice)?;
        let acao = self.acao_do_link(destino)?;
        let d = self.link_mut(pagina, indice)?;
        d.remove(b"Dest");
        d.set("A", acao);
        self.modificado = true;
        Ok(())
    }

    /// Nova área clicável do link (em pontos da página); o contorno, se houver, vem junto.
    pub fn trocar_caixa_link(&mut self, pagina: u32, indice: usize, caixa: [f32; 4]) -> Result<(), String> {
        let borda = self.links_da_pagina(pagina).into_iter().find(|l| l.indice == indice).ok_or("Esse link não existe mais.")?.borda;
        let caixa = [caixa[0].min(caixa[2]), caixa[1].min(caixa[3]), caixa[0].max(caixa[2]), caixa[1].max(caixa[3])];
        if caixa[2] - caixa[0] < 1.0 || caixa[3] - caixa[1] < 1.0 { return Err("Área do link pequena demais.".into()); }
        self.link_mut(pagina, indice)?.set("Rect", crate::anotacoes::retangulo(caixa));
        self.modificado = true;
        self.trocar_borda_link(pagina, indice, borda)
    }

    /// Mostra (cor, largura, traço) ou esconde o contorno do link. Grava /Border, /BS e /C para
    /// os outros leitores e a aparência (/AP) que este e os demais desenham.
    pub fn trocar_borda_link(&mut self, pagina: u32, indice: usize, borda: Option<BordaLink>) -> Result<(), String> {
        let caixa = self.links_da_pagina(pagina).into_iter().find(|l| l.indice == indice).ok_or("Esse link não existe mais.")?.caixa;
        let ap = borda.map(|b| {
            let [r, g, bl] = b.cor.map(|c| c.clamp(0.0, 1.0));
            let w = b.largura.clamp(0.25, 12.0);
            let m = w / 2.0;
            let [x0, y0, x1, y1] = caixa;
            let traco = match b.estilo {
                EstiloBorda::Cheia => format!("{} {} {} {} re S", x0 + m, y0 + m, (x1 - x0 - w).max(0.0), (y1 - y0 - w).max(0.0)),
                EstiloBorda::Tracejada => format!("[3 2] 0 d {} {} {} {} re S", x0 + m, y0 + m, (x1 - x0 - w).max(0.0), (y1 - y0 - w).max(0.0)),
                EstiloBorda::Sublinhado => format!("{x0} {} m {x1} {} l S", y0 + m, y0 + m),
            };
            self.aparencia(caixa, format!("{r} {g} {bl} RG {w} w {traco}"), Dictionary::new())
        });
        let d = self.link_mut(pagina, indice)?;
        match (borda, ap) {
            (Some(b), Some(ap)) => {
                let w = b.largura.clamp(0.25, 12.0);
                let s = match b.estilo { EstiloBorda::Cheia => "S", EstiloBorda::Tracejada => "D", EstiloBorda::Sublinhado => "U" };
                let traco: Option<Object> = (b.estilo == EstiloBorda::Tracejada).then(|| vec![3.into(), 2.into()].into());
                let mut borda_antiga: Vec<Object> = vec![0.into(), 0.into(), w.into()];
                let mut estilo = dictionary! { "Type" => "Border", "W" => w, "S" => s };
                if let Some(t) = traco { borda_antiga.push(t.clone()); estilo.set("D", t); }
                d.set("Border", borda_antiga);
                d.set("BS", estilo);
                d.set("C", b.cor.iter().map(|&c| c.clamp(0.0, 1.0).into()).collect::<Vec<Object>>());
                d.set("AP", dictionary! { "N" => Object::Reference(ap) });
            }
            _ => {
                d.set("Border", vec![0.into(), 0.into(), 0.into()]);
                for k in [&b"BS"[..], b"C", b"AP"] { d.remove(k); }
            }
        }
        self.modificado = true;
        Ok(())
    }

    /// Os destinos nomeados, em ordem de nome: do catálogo (/Dests, o jeito antigo) e da árvore
    /// /Names /Dests; com o mesmo nome nos dois, vale o do catálogo, como na hora de seguir o link.
    pub fn destinos_nomeados(&self) -> Vec<DestinoNomeado> {
        let numeros: std::collections::HashMap<lopdf::ObjectId, u32> = self.ids_paginas().into_iter().zip(1..).collect();
        self.pares_destinos().into_iter().map(|(nome, valor)| {
            let ponto = self.ponto_do_destino(&valor, &numeros);
            DestinoNomeado { nome: nome_legivel(&nome), pagina: ponto.map(|p| p.0), topo: ponto.and_then(|p| p.1) }
        }).collect()
    }

    /// Todos os pares (nome em bytes, valor), sem repetir nome, em ordem de bytes.
    fn pares_destinos(&self) -> Vec<(Vec<u8>, Object)> {
        let doc = &self.documento;
        let mut pares: std::collections::BTreeMap<Vec<u8>, Object> = self.pares_da_arvore(b"Dests").into_iter()
            .filter_map(|(k, v)| Some((resolver(doc, k)?.as_str().ok()?.to_vec(), v.clone()))).collect();
        let antigo = doc.catalog().ok().and_then(|c| c.get(b"Dests").ok()).and_then(|d| resolver(doc, d)).and_then(|d| d.as_dict().ok());
        for (k, v) in antigo.into_iter().flat_map(|d| d.iter()) { pares.insert(k.clone(), v.clone()); }
        pares.into_iter().collect()
    }

    /// Muda os destinos e grava tudo na árvore /Names /Dests (o /Dests do catálogo sai, já incluído).
    pub(crate) fn mudar_destinos(&mut self, f: impl FnOnce(&mut Vec<(Vec<u8>, Object)>) -> Result<(), String>) -> Result<(), String> {
        let mut pares = self.pares_destinos();
        f(&mut pares)?;
        // O /Dests do catálogo sai e tudo vai para a árvore, que é por texto: link escrito com nome PDF (/Dest /sec1),
        // que pela norma só procura no /Dests, passa a texto com os mesmos bytes (senão leitor estrito o perdia).
        let mesmos: HashMap<Vec<u8>, Vec<u8>> = pares.iter().map(|(k, _)| (k.clone(), k.clone())).collect();
        self.gravar_arvore("Dests", pares.into_iter().map(|(k, v)| (Object::String(k, lopdf::StringFormat::Literal), v)).collect())?;
        self.documento.catalog_mut().map_err(|e| e.to_string())?.remove(b"Dests");
        for o in self.documento.objects.values_mut() { trocar_destino(o, &mesmos); }
        Ok(())
    }

    fn posicao_destino(pares: &[(Vec<u8>, Object)], nome: &str) -> Result<usize, String> {
        pares.iter().position(|(k, _)| nome_legivel(k) == nome).ok_or_else(|| "Esse destino não existe mais.".into())
    }

    /// Novo destino `nome` na página (a página inteira na tela). Nome repetido é recusado.
    pub fn criar_destino_nomeado(&mut self, nome: &str, pagina: u32) -> Result<(), String> {
        let nome = nome.trim();
        if nome.is_empty() { return Err("O destino precisa de um nome.".into()); }
        let id = self.id_pagina(pagina)?;
        self.mudar_destinos(|pares| {
            if pares.iter().any(|(k, _)| nome_legivel(k) == nome) { return Err("Já existe um destino com esse nome.".into()); }
            pares.push((nome.as_bytes().to_vec(), vec![Object::Reference(id), "Fit".into()].into()));
            Ok(())
        })
    }

    /// O destino `nome` passa a levar à página.
    pub fn trocar_pagina_destino_nomeado(&mut self, nome: &str, pagina: u32) -> Result<(), String> {
        let id = self.id_pagina(pagina)?;
        self.mudar_destinos(|pares| {
            let i = Self::posicao_destino(pares, nome)?;
            pares[i].1 = vec![Object::Reference(id), "Fit".into()].into();
            Ok(())
        })
    }

    /// Apaga o destino `nome` (links que usam o nome deixam de levar a algum lugar).
    pub fn apagar_destino_nomeado(&mut self, nome: &str) -> Result<(), String> {
        self.mudar_destinos(|pares| { let i = Self::posicao_destino(pares, nome)?; pares.remove(i); Ok(()) })
    }

    /// O dicionário do link `indice` para mudar (o escrito direto na lista vira objeto próprio).
    fn link_mut(&mut self, pagina: u32, indice: usize) -> Result<&mut Dictionary, String> {
        let id = self.id_pagina(pagina)?;
        let alvo = self.lista_anotacoes(id).get(indice).cloned().ok_or("Esse link não existe mais.")?;
        let d = match alvo {
            Object::Reference(r) => self.documento.get_dictionary_mut(r).map_err(|e| e.to_string())?,
            // Link escrito direto na lista: vira objeto próprio para dar para mudar.
            Object::Dictionary(d) => {
                let r = self.documento.add_object(d);
                let mut lista = self.lista_anotacoes(id);
                lista[indice] = Object::Reference(r);
                self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Annots", lista);
                self.documento.get_dictionary_mut(r).map_err(|e| e.to_string())?
            }
            _ => return Err("Esse link não existe mais.".into()),
        };
        Ok(d)
    }

    /// Página de um destino: `[página /Fit…]`, `<< /D [...] >>` ou um nome (catálogo `/Dests` ou árvore `/Names /Dests`).
    fn pagina_do_destino(&self, destino: &Object, numeros: &std::collections::HashMap<lopdf::ObjectId, u32>) -> Option<u32> {
        self.ponto_do_destino(destino, numeros).map(|(p, _)| p)
    }

    /// A página e a altura do topo, se o destino tiver uma (`[p /XYZ esq topo zoom]`, `[p /FitH topo]`, `[p /FitR e b d topo]`).
    fn ponto_do_destino(&self, destino: &Object, numeros: &std::collections::HashMap<lopdf::ObjectId, u32>) -> Option<(u32, Option<f32>)> {
        let doc = &self.documento;
        let mut atual = resolver(doc, destino)?;
        // Nome → valor → (dicionário com /D) → vetor; o limite evita volta em círculo.
        for _ in 0..4 {
            match atual {
                Object::Array(v) => {
                    let pagina = v.first().and_then(|p| p.as_reference().ok()).and_then(|p| numeros.get(&p).copied())
                        .or_else(|| v.first().and_then(|p| p.as_i64().ok()).and_then(|i| u32::try_from(i + 1).ok()))?;
                    let posicao = match v.get(1).and_then(|n| n.as_name().ok()) {
                        Some(b"XYZ") => 3, Some(b"FitH" | b"FitBH") => 2, Some(b"FitR") => 5, _ => usize::MAX,
                    };
                    // null (ou nada) no lugar do topo: fica onde está, que aqui é o topo da página.
                    let topo = v.get(posicao).and_then(|t| resolver(doc, t)).and_then(|t| t.as_float().ok());
                    return Some((pagina, topo));
                }
                Object::Dictionary(d) => atual = d.get(b"D").ok().and_then(|x| resolver(doc, x))?,
                Object::Name(n) | Object::String(n, _) => atual = self.destino_com_nome(n)?,
                _ => return None,
            }
        }
        None
    }

    fn destino_com_nome(&self, nome: &[u8]) -> Option<&Object> {
        let doc = &self.documento;
        let catalogo = doc.catalog().ok()?;
        let antigo = catalogo.get(b"Dests").ok().and_then(|d| resolver(doc, d)).and_then(|d| d.as_dict().ok())
            .and_then(|d| d.get(nome).ok()).and_then(|o| resolver(doc, o));
        if antigo.is_some() { return antigo; }
        self.pares_da_arvore(b"Dests").into_iter()
            .find(|(chave, _)| resolver(doc, chave).and_then(|c| c.as_str().ok()) == Some(nome))
            .and_then(|(_, valor)| resolver(doc, valor))
    }

    /// Pares (nome, especificação) da árvore EmbeddedFiles, na ordem dos nomes; só os que
    /// apontam para um dicionário (o índice é o mesmo de `anexos`).
    fn pares_anexos(&self) -> Vec<(&Object, &Object)> {
        let doc = &self.documento;
        self.pares_da_arvore(b"EmbeddedFiles").into_iter().filter(|(_, spec)| resolver(doc, spec).is_some_and(|s| s.as_dict().is_ok())).collect()
    }

    /// Pares (chave, valor) da árvore de nomes `/Names /<chave>`, na ordem em que estão.
    fn pares_da_arvore(&self, chave: &[u8]) -> Vec<(&Object, &Object)> {
        let doc = &self.documento;
        let resolver = |o| resolver(doc, o);
        let Some(raiz) = doc.catalog().ok().and_then(|c| c.get(b"Names").ok()).and_then(resolver)
            .and_then(|n| n.as_dict().ok()).and_then(|n| n.get(chave).ok()).and_then(resolver)
            .and_then(|e| e.as_dict().ok()) else { return Vec::new() };
        let mut saida = Vec::new();
        let mut pilha = vec![raiz];
        // Cada nó de /Kids uma vez: um nó que se lista sem ter /Names girava para sempre.
        let mut vistos = std::collections::HashSet::new();
        let mut nos = 0;
        while let (Some(no), true) = (pilha.pop(), saida.len() < 100_000 && nos < 10_000) {
            nos += 1;
            if let Ok(nomes) = no.get(b"Names").and_then(Object::as_array) {
                saida.extend(nomes.chunks(2).filter_map(|par| match par { [a, b] => Some((a, b)), _ => None }));
            }
            if let Ok(filhos) = no.get(b"Kids").and_then(Object::as_array) {
                let novos = filhos.iter().rev().filter(|k| match k { Object::Reference(r) => vistos.insert(*r), _ => true });
                pilha.extend(novos.filter_map(resolver).filter_map(|k| k.as_dict().ok()));
            }
        }
        saida
    }

    /// Especificações de arquivo da árvore EmbeddedFiles, na ordem dos nomes, e depois as dos comentários de
    /// clipe (/FileAttachment), página a página, com a página.
    fn especificacoes(&self) -> Vec<(String, &Dictionary, Option<u32>)> {
        let doc = &self.documento;
        let nome_de = |spec: &Dictionary, outro: Option<&Object>| spec.get(b"UF").or_else(|_| spec.get(b"F")).ok()
            .and_then(|n| lopdf::decode_text_string(n).ok())
            .or_else(|| outro.and_then(|o| lopdf::decode_text_string(o).ok()))
            .unwrap_or_else(|| "anexo".into());
        let mut v: Vec<(String, &Dictionary, Option<u32>)> = self.pares_anexos().into_iter().filter_map(|(nome, spec)| {
            let spec = resolver(doc, spec)?.as_dict().ok()?;
            Some((nome_de(spec, Some(nome)), spec, None))
        }).collect();
        v.extend(self.anexos_em_comentarios().into_iter().map(|(p, _, spec)| (nome_de(spec, None), spec, Some(p))));
        v
    }

    /// Comentários de clipe com arquivo dentro: página, posição no /Annots e a especificação.
    fn anexos_em_comentarios(&self) -> Vec<(u32, usize, &Dictionary)> {
        let doc = &self.documento;
        let mut v = Vec::new();
        for (i, id) in self.ids_paginas().into_iter().enumerate() {
            let anots = match doc.get_dictionary(id).ok().and_then(|p| p.get(b"Annots").ok()).and_then(|a| resolver(doc, a)) {
                Some(Object::Array(a)) => a,
                _ => continue,
            };
            for (k, a) in anots.iter().enumerate() {
                let Some(d) = resolver(doc, a).and_then(|o| o.as_dict().ok()) else { continue };
                if d.get(b"Subtype").and_then(Object::as_name).ok() != Some(b"FileAttachment") { continue; }
                let Some(spec) = d.get(b"FS").ok().and_then(|f| resolver(doc, f)).and_then(|f| f.as_dict().ok()) else { continue };
                if spec.has(b"EF") { v.push((i as u32 + 1, k, spec)); }
            }
        }
        v
    }

    /// Anexa o arquivo `nome` ao PDF (painel Anexos). Nome repetido ganha " (2)", " (3)"…
    /// Devolve o nome com que ficou.
    pub fn anexar(&mut self, nome: &str, bytes: Vec<u8>) -> Result<String, String> {
        let nome = nome.trim();
        if nome.is_empty() { return Err("O anexo precisa de um nome.".into()); }
        let usados: std::collections::HashSet<String> = self.especificacoes().into_iter().map(|(n, ..)| n).collect();
        let (base, ext) = match nome.rfind('.') { Some(i) if i > 0 => (&nome[..i], &nome[i..]), _ => (nome, "") };
        let unico = (1..).map(|k| if k == 1 { nome.to_string() } else { format!("{base} ({k}){ext}") })
            .find(|n| !usados.contains(n)).unwrap_or_default();
        let tamanho = bytes.len() as i64;
        let mut fluxo = lopdf::Stream::new(dictionary! { "Type" => "EmbeddedFile", "Params" => dictionary! { "Size" => tamanho } }, bytes);
        let _ = fluxo.compress();
        let doc = &mut self.documento;
        let arquivo = doc.add_object(fluxo);
        let spec = doc.add_object(dictionary! {
            "Type" => "Filespec", "F" => lopdf::text_string(&unico), "UF" => lopdf::text_string(&unico),
            "EF" => dictionary! { "F" => arquivo, "UF" => arquivo },
        });
        let mut pares: Vec<(Object, Object)> = self.pares_anexos().into_iter().map(|(a, b)| (a.clone(), b.clone())).collect();
        pares.push((lopdf::text_string(&unico), spec.into()));
        self.gravar_anexos(pares)?;
        Ok(unico)
    }

    /// Arquivo preso num comentário de clipe (/FileAttachment) no canto de cima à direita da página `pagina`,
    /// com aparência própria (o desenho do clipe). Aparece no painel Anexos com a página.
    pub fn anexar_em_comentario(&mut self, pagina: u32, nome: &str, bytes: Vec<u8>) -> Result<(), String> {
        let nome = nome.trim();
        if nome.is_empty() { return Err("O anexo precisa de um nome.".into()); }
        let id_pg = self.id_pagina(pagina)?;
        let (x0, y0, x1, y1) = self.caixa(id_pg);
        // O canto de cima à direita como a página aparece: com /Rotate ele é outro canto da caixa.
        let giro = self.herdado(id_pg, b"Rotate").and_then(|r| r.as_i64().ok()).unwrap_or(0).rem_euclid(360);
        let (ax, ay) = match giro { 90 => (x0 + 16.0, y1 - 36.0), 180 => (x0 + 20.0, y0 + 16.0), 270 => (x1 - 40.0, y0 + 20.0), _ => (x1 - 36.0, y1 - 40.0) };
        let tamanho = bytes.len() as i64;
        let mut fluxo = lopdf::Stream::new(dictionary! { "Type" => "EmbeddedFile", "Params" => dictionary! { "Size" => tamanho } }, bytes);
        let _ = fluxo.compress();
        let doc = &mut self.documento;
        let arquivo = doc.add_object(fluxo);
        let spec = doc.add_object(dictionary! {
            "Type" => "Filespec", "F" => lopdf::text_string(nome), "UF" => lopdf::text_string(nome), "EF" => dictionary! { "F" => arquivo, "UF" => arquivo },
        });
        // O clipe: 16 × 24 pt, traço cinza-escuro.
        let desenho = "0.25 0.25 0.3 RG 1.6 w 1 J 1 j 5 4 m 5 18 l 5 22.5 11 22.5 11 18 c 11 7 l 11 4.5 8 4.5 8 7 c 8 16 l S";
        let ap = doc.add_object(lopdf::Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 16.into(), 24.into()] }, desenho.as_bytes().to_vec()));
        let anotacao = doc.add_object(dictionary! {
            // F 4|16: imprime e não gira com a página (o clipe fica em pé).
            "Type" => "Annot", "Subtype" => "FileAttachment", "F" => 20, "Name" => "Paperclip",
            "Rect" => vec![Object::Real(ax), Object::Real(ay), Object::Real(ax + 16.0), Object::Real(ay + 24.0)],
            "FS" => spec, "Contents" => lopdf::text_string(nome), "AP" => dictionary! { "N" => ap },
        });
        self.por_anotacao(id_pg, anotacao)
    }

    /// Tira o anexo `i` (na ordem de `anexos`) da lista do PDF.
    pub fn remover_anexo(&mut self, i: usize) -> Result<(), String> {
        let mut pares: Vec<(Object, Object)> = self.pares_anexos().into_iter().map(|(a, b)| (a.clone(), b.clone())).collect();
        // Depois dos do documento vêm os dos comentários de clipe: sai o comentário.
        if i >= pares.len() {
            let (pagina, k, _) = *self.anexos_em_comentarios().get(i - pares.len()).ok_or("Anexo inexistente.")?;
            // Como apagar o comentário: leva junto o balão (Popup) e as respostas.
            return self.apagar_anotacao(pagina, k);
        }
        let (_, spec) = pares.remove(i);
        // Fatura PDF/A-3: o mesmo anexo pode estar também no /AF do catálogo.
        if let Ok(r) = spec.as_reference() {
            let af = self.documento.catalog().ok().and_then(|c| c.get(b"AF").ok()).and_then(|o| o.as_reference().ok());
            let lista = match af {
                Some(id) => self.documento.get_object_mut(id).ok(),
                None => self.documento.catalog_mut().ok().and_then(|c| c.get_mut(b"AF").ok()),
            };
            if let Some(Object::Array(v)) = lista { v.retain(|o| o.as_reference().ok() != Some(r)); }
        }
        self.gravar_anexos(pares)
    }

    /// Regrava a árvore EmbeddedFiles como uma folha só, em ordem de nome (como a norma pede).
    fn gravar_anexos(&mut self, pares: Vec<(Object, Object)>) -> Result<(), String> {
        self.gravar_arvore("EmbeddedFiles", pares)
    }

    /// Regrava a árvore `/Names /<chave>` inteira, plana e em ordem de nome (vazia: sai).
    fn gravar_arvore(&mut self, chave: &str, mut pares: Vec<(Object, Object)>) -> Result<(), String> {
        pares.sort_by(|(a, _), (b, _)| a.as_str().unwrap_or_default().cmp(b.as_str().unwrap_or_default()));
        let doc = &mut self.documento;
        let names = match doc.catalog().map_err(|e| e.to_string())?.get(b"Names") {
            Ok(Object::Reference(r)) => Some(*r),
            _ => None,
        };
        let dicionario = match names {
            Some(r) => doc.get_dictionary_mut(r).map_err(|e| e.to_string())?,
            None => {
                let c = doc.catalog_mut().map_err(|e| e.to_string())?;
                if c.get(b"Names").and_then(Object::as_dict).is_err() { c.set("Names", Dictionary::new()); }
                c.get_mut(b"Names").and_then(Object::as_dict_mut).map_err(|e| e.to_string())?
            }
        };
        if pares.is_empty() {
            dicionario.remove(chave.as_bytes());
        } else {
            let lista: Vec<Object> = pares.into_iter().flat_map(|(a, b)| [a, b]).collect();
            dicionario.set(chave, dictionary! { "Names" => lista });
        }
        self.modificado = true;
        Ok(())
    }

    /// O fluxo do arquivo anexado (sem descomprimir).
    fn fluxo_anexo(&self, spec: &Dictionary) -> Option<&lopdf::Stream> {
        let ef = spec.get(b"EF").ok()?;
        let ef = match ef { Object::Reference(r) => self.documento.get_object(*r).ok()?, o => o }.as_dict().ok()?;
        let id = ef.get(b"UF").or_else(|_| ef.get(b"F")).ok()?.as_reference().ok()?;
        self.documento.get_object(id).ok()?.as_stream().ok()
    }

    /// Os bytes do anexo só se couberem em `teto` (descomprime parando no teto).
    fn conteudo_anexo_ate(&self, spec: &Dictionary, teto: u64) -> Option<Vec<u8>> {
        let s = self.fluxo_anexo(spec)?;
        match s.filters().unwrap_or_default()[..] {
            [] => (s.content.len() as u64 <= teto).then(|| s.content.clone()),
            [f] if f == b"FlateDecode" && !s.dict.has(b"DecodeParms") => crate::inflar_com_teto(&s.content, teto),
            _ => None,
        }
    }

    /// Nome e bytes do anexo `i`, só se couber em `teto` (a busca lê assim, sem descomprimir
    /// anexo gigante na thread da tela).
    pub fn anexo_ate(&self, i: usize, teto: u64) -> Option<(String, Vec<u8>)> {
        let (nome, spec, _) = self.especificacoes().into_iter().nth(i)?;
        let bytes = self.conteudo_anexo_ate(spec, teto)?;
        Some((nome, bytes))
    }

    fn conteudo_anexo(&self, spec: &Dictionary) -> Option<Vec<u8>> {
        let s = self.fluxo_anexo(spec)?;
        s.decompressed_content_with_limit(crate::TETO_FLUXO).ok().or_else(|| s.filters().ok().filter(|f| f.is_empty()).map(|_| s.content.clone()))
    }

    pub fn anexos(&self) -> Vec<Anexo> {
        // O tamanho vem de /Params /Size, sem descomprimir; sem ele, do fluxo sem filtro ou
        // descomprimido, com 64 MB para todos juntos (mil anexos apontando para uma bomba
        // descomprimiam cada um). Sem como medir: usize::MAX.
        let mut orcamento: u64 = 64 << 20;
        self.especificacoes().into_iter().map(|(nome, spec, pagina)| {
            let declarado = self.fluxo_anexo(spec).and_then(|s| s.dict.get(b"Params").ok())
                .and_then(|p| match p { Object::Reference(r) => self.documento.get_dictionary(*r).ok(), o => o.as_dict().ok() })
                .and_then(|p| p.get(b"Size").and_then(Object::as_i64).ok()).and_then(|n| usize::try_from(n).ok());
            let tamanho = declarado.unwrap_or_else(|| match self.conteudo_anexo_ate(spec, orcamento) {
                Some(b) => { orcamento -= b.len() as u64; b.len() }
                None => { orcamento = 0; usize::MAX }
            });
            Anexo { nome, tamanho, pagina }
        }).collect()
    }

    /// Nome e bytes do anexo `i` (na ordem de `anexos`).
    pub fn anexo(&self, i: usize) -> Result<(String, Vec<u8>), String> {
        let (nome, spec, _) = self.especificacoes().into_iter().nth(i).ok_or("Anexo inexistente.")?;
        let bytes = self.conteudo_anexo(spec).ok_or_else(|| format!("Não consegui ler o anexo {nome}."))?;
        Ok((nome, bytes))
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn anexo_em_comentario_de_clipe_entra_na_lista() {
        use lopdf::{dictionary, Object, Stream};
        let mut pdf = crate::testes::pdf_teste();
        pdf.anexar("doc.txt", b"do documento".to_vec()).unwrap();
        let doc = &mut pdf.documento;
        let arquivo = doc.add_object(Stream::new(dictionary! { "Type" => "EmbeddedFile" }, b"do comentario".to_vec()));
        let spec = doc.add_object(dictionary! { "Type" => "Filespec", "F" => Object::string_literal("nota.txt"), "EF" => dictionary! { "F" => arquivo } });
        let clipe = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "FileAttachment", "FS" => spec,
            "Rect" => vec![10.into(), 10.into(), 30.into(), 30.into()] });
        let pg = pdf.id_pagina(1).unwrap();
        pdf.documento.get_dictionary_mut(pg).unwrap().set("Annots", vec![Object::Reference(clipe)]);
        let lista = pdf.anexos();
        assert_eq!(lista.iter().map(|a| (a.nome.as_str(), a.pagina)).collect::<Vec<_>>(), [("doc.txt", None), ("nota.txt", Some(1))]);
        assert_eq!(pdf.anexo(1).unwrap().1, b"do comentario");
        pdf.remover_anexo(1).unwrap();
        assert!(pdf.lista_anotacoes(pg).is_empty(), "o comentário saiu");
        assert_eq!(pdf.anexos().len(), 1);
        // Criado pelo app: entra na lista com a página e sobrevive a gravar e reler.
        pdf.anexar_em_comentario(1, "planilha.csv", b"a;b".to_vec()).unwrap();
        let pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(pdf.anexos().last().map(|a| (a.nome.clone(), a.pagina)), Some(("planilha.csv".into(), Some(1))));
        assert_eq!(pdf.anexo(1).unwrap().1, b"a;b");
        // Página deitada (/Rotate 90): o clipe vai para o canto que aparece em cima à direita (o de cima à esquerda da caixa).
        let mut pdf = crate::testes::pdf_teste();
        let pg = pdf.id_pagina(1).unwrap();
        pdf.documento.get_dictionary_mut(pg).unwrap().set("Rotate", 90);
        pdf.anexar_em_comentario(1, "x.txt", b"x".to_vec()).unwrap();
        let a = pdf.lista_anotacoes(pg)[0].as_reference().unwrap();
        let r: Vec<f32> = pdf.documento.get_dictionary(a).unwrap().get(b"Rect").unwrap().as_array().unwrap().iter().map(|v| v.as_float().unwrap()).collect();
        let (x0, _, _, y1) = pdf.caixa(pg);
        assert!(r[0] - x0 < 40.0 && y1 - r[3] < 40.0, "{r:?}");
    }

    #[test]
    fn marcadores_pelos_titulos() {
        let mut pdf = crate::objetos::testes::pdf_com("BT /F1 24 Tf 72 750 Td (Capitulo Um) Tj ET \
            BT /F1 10 Tf 72 720 Td (O texto comum do corpo vem aqui e tem muitas letras) Tj ET \
            BT /F1 14 Tf 72 690 Td (Secao A) Tj ET BT /F1 10 Tf 72 670 Td (Mais texto comum do corpo para pesar a mediana) Tj ET \
            BT /F1 24 Tf 72 600 Td (Capitulo Dois) Tj ET BT /F1 10 Tf 72 570 Td (E o resto do texto comum do corpo, bem longo) Tj ET");
        assert_eq!(pdf.marcadores_dos_titulos(), Ok(3));
        let m: Vec<(usize, String)> = pdf.marcadores().into_iter().map(|m| (m.nivel, m.titulo)).collect();
        assert_eq!(m, vec![(1, "Capitulo Um".into()), (2, "Secao A".into()), (1, "Capitulo Dois".into())]);
        let raiz = pdf.raiz_do_sumario().unwrap();
        let primeiro = pdf.documento.get_dictionary(raiz).unwrap().get(b"First").unwrap().as_reference().unwrap();
        let dest = pdf.documento.get_dictionary(primeiro).unwrap().get(b"Dest").unwrap().as_array().unwrap().clone();
        assert_eq!(dest[1].as_name().unwrap(), b"XYZ");
        assert!(dest[3].as_float().unwrap() > 750.0, "o topo do título, com folga");
        // A leitura devolve a mesma altura (o clique rola até ela); /Fit sem altura fica None.
        assert_eq!(pdf.marcadores()[0].topo, Some(dest[3].as_float().unwrap()));
        let numeros = pdf.ids_paginas().into_iter().zip(1..).collect();
        let pg = Object::Reference(pdf.id_pagina(1).unwrap());
        assert_eq!(pdf.ponto_do_destino(&Object::Array(vec![pg.clone(), Object::Name(b"Fit".to_vec())]), &numeros), Some((1, None)));
        assert_eq!(pdf.ponto_do_destino(&Object::Array(vec![pg.clone(), Object::Name(b"FitH".to_vec()), Object::Integer(500)]), &numeros), Some((1, Some(500.0))));
        assert_eq!(pdf.ponto_do_destino(&Object::Array(vec![pg, Object::Name(b"XYZ".to_vec()), Object::Null, Object::Null, Object::Null]), &numeros), Some((1, None)));
        assert!(pdf.marcadores_dos_titulos().is_err(), "não cria por cima dos que existem");
        // "Introducao" em quatro capítulos fica; nota de margem girada (em pé) não vira marcador.
        let mut c = String::new();
        for (k, y) in [760, 580, 400, 220].iter().enumerate() {
            c += &format!("BT /F1 24 Tf 72 {y} Td (Capitulo {k}) Tj ET BT /F1 14 Tf 72 {} Td (Introducao) Tj ET \
                BT /F1 10 Tf 72 {} Td (Texto comum do corpo, com bastante letra para a mediana) Tj ET ", y - 40, y - 70);
        }
        c += "BT /F1 10 Tf 0 1 -1 0 30 300 Tm (Documento confidencial em pe) Tj ET";
        let mut caps = crate::objetos::testes::pdf_com(&c);
        assert_eq!(caps.marcadores_dos_titulos(), Ok(8));
        assert_eq!(caps.marcadores().iter().filter(|m| m.titulo == "Introducao").count(), 4);
        assert!(!caps.marcadores().iter().any(|m| m.titulo.contains("confidencial")));
        let mut liso = crate::objetos::testes::pdf_com("BT /F1 10 Tf 72 700 Td (Tudo do mesmo tamanho) Tj ET");
        assert!(liso.marcadores_dos_titulos().is_err());
    }

    use lopdf::{dictionary, Object, Stream};
    use super::{resolver, BordaLink, EstiloBorda};

    #[test]
    fn le_anexo_e_marcador() {
        let mut pdf = crate::testes::pdf_teste();
        let doc = &mut pdf.documento;
        let arquivo = doc.add_object(Stream::new(dictionary! { "Type" => "EmbeddedFile" }, b"a;b\n1;2".to_vec()));
        let spec = doc.add_object(dictionary! { "Type" => "Filespec", "F" => Object::string_literal("dados.csv"), "EF" => dictionary! { "F" => arquivo } });
        let pagina = *doc.get_pages().get(&1).unwrap();
        let item = doc.new_object_id();
        let raiz = doc.add_object(dictionary! { "Type" => "Outlines", "First" => item, "Last" => item, "Count" => 1 });
        doc.objects.insert(item, Object::Dictionary(dictionary! {
            "Title" => Object::string_literal(b"POL\xCDCIA".to_vec()), "Parent" => raiz, "Dest" => vec![pagina.into(), "Fit".into()],
        }));
        let c = doc.catalog_mut().unwrap();
        c.set("Names", dictionary! { "EmbeddedFiles" => dictionary! { "Names" => vec![Object::string_literal("dados.csv"), spec.into()] } });
        c.set("Outlines", raiz);
        assert_eq!(pdf.anexos(), [crate::Anexo { nome: "dados.csv".into(), tamanho: 7, pagina: None }]);
        assert_eq!(pdf.anexo(0).unwrap().1, b"a;b\n1;2");
        assert_eq!(pdf.marcadores(), [crate::Marcador { nivel: 1, titulo: "POLÍCIA".into(), pagina: 1, topo: None }]);
    }

    #[test]
    fn anexar_nome_repetido_e_remover() {
        let mut pdf = crate::testes::pdf_teste();
        assert_eq!(pdf.anexar("planilha.csv", b"a;b".to_vec()).unwrap(), "planilha.csv");
        assert_eq!(pdf.anexar("planilha.csv", b"x".to_vec()).unwrap(), "planilha (2).csv");
        assert_eq!(pdf.anexar("contrato ç.txt", b"oi".to_vec()).unwrap(), "contrato ç.txt");
        // Volta do arquivo gravado com os três, em ordem de nome.
        let mut pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let nomes: Vec<String> = pdf.anexos().into_iter().map(|a| a.nome).collect();
        assert_eq!(nomes.len(), 3);
        let i = nomes.iter().position(|n| n == "planilha (2).csv").unwrap();
        assert_eq!(pdf.anexo(i).unwrap().1, b"x");
        // Também no /AF (PDF/A-3): tirar o anexo tira dali.
        let spec = pdf.pares_anexos()[i].1.as_reference().unwrap();
        pdf.documento.catalog_mut().unwrap().set("AF", vec![Object::Reference(spec)]);
        pdf.remover_anexo(i).unwrap();
        assert!(pdf.documento.catalog().unwrap().get(b"AF").unwrap().as_array().unwrap().is_empty());
        assert!(pdf.anexos().iter().all(|a| a.nome != "planilha (2).csv") && pdf.anexos().len() == 2);
        for _ in 0..2 { pdf.remover_anexo(0).unwrap(); }
        assert!(pdf.anexos().is_empty() && pdf.remover_anexo(0).is_err());
    }

    /// Audit: sumário sem /Prev e /Parent (há geradores assim) e com volta em círculo.
    #[test]
    fn sumario_sem_prev_nem_parent_e_em_circulo_nao_perde_marcador_nem_trava() {
        let mut pdf = crate::testes::pdf_teste();
        for t in ["A", "B", "C", "D"] { pdf.criar_marcador(t, 1, None).unwrap(); }
        let ids: Vec<_> = pdf.itens_do_sumario().into_iter().map(|(id, _)| id).collect();
        for &id in &ids {
            let d = pdf.documento.get_dictionary_mut(id).unwrap();
            d.remove(b"Prev");
            d.remove(b"Parent");
        }
        let titulos = |p: &crate::DocumentoPdf| p.marcadores().into_iter().map(|m| m.titulo).collect::<Vec<_>>();
        pdf.excluir_marcador(2).unwrap();
        assert_eq!(titulos(&pdf), ["A", "B", "D"], "excluir C não leva A e B junto");
        pdf.mover_marcador(2, crate::MoverMarcador::Subir).unwrap();
        assert_eq!(titulos(&pdf), ["A", "D", "B"]);
        // B aponta para A como filho: a árvore volta em círculo.
        pdf.documento.get_dictionary_mut(ids[1]).unwrap().set("First", ids[0]);
        pdf.criar_marcador("E", 1, None).unwrap();
        assert_eq!(titulos(&pdf), ["A", "D", "B", "E"]);
    }

    #[test]
    fn cria_renomeia_e_exclui_marcador() {
        let mut pdf = crate::testes::pdf_teste();
        pdf.inserir_em_branco(2).unwrap();
        assert!(pdf.marcadores().is_empty());
        assert_eq!(pdf.criar_marcador("Introdução", 1, None).unwrap(), 0);
        assert_eq!(pdf.criar_marcador("Conclusão", 2, None).unwrap(), 1);
        assert_eq!(pdf.criar_marcador("Método", 2, Some(0)).unwrap(), 1);
        assert!(pdf.criar_marcador("  ", 1, None).is_err());
        let titulos = |p: &crate::DocumentoPdf| p.marcadores().into_iter().map(|m| (m.titulo, m.pagina)).collect::<Vec<_>>();
        assert_eq!(titulos(&pdf), [("Introdução".to_string(), 1u32), ("Método".to_string(), 2u32), ("Conclusão".to_string(), 2u32)]);
        pdf.renomear_marcador(2, "Fim").unwrap();
        pdf.excluir_marcador(1).unwrap();
        let mut pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(titulos(&pdf), [("Introdução".to_string(), 1u32), ("Fim".to_string(), 2u32)]);
        let raiz = pdf.raiz_do_sumario().unwrap();
        assert_eq!(pdf.documento.get_dictionary(raiz).unwrap().get(b"Count").unwrap().as_i64().unwrap(), 2);
        pdf.excluir_marcador(0).unwrap();
        pdf.excluir_marcador(0).unwrap();
        assert!(pdf.marcadores().is_empty());
        assert!(pdf.excluir_marcador(0).is_err());
    }

    #[test]
    fn sumario_dentro_do_catalogo_aparece_e_nao_e_apagado() {
        let mut pdf = crate::testes::pdf_teste();
        pdf.criar_marcador("Antigo", 1, None).unwrap();
        // Como alguns programas gravam: o /Outlines direto no catálogo.
        let raiz = pdf.raiz_do_sumario().unwrap();
        let d = pdf.documento.get_dictionary(raiz).unwrap().clone();
        pdf.documento.catalog_mut().unwrap().set("Outlines", d);
        assert_eq!(pdf.marcadores().len(), 1, "a leitura acha o sumário embutido");
        pdf.criar_marcador("Novo", 1, None).unwrap();
        let titulos: Vec<String> = pdf.marcadores().into_iter().map(|m| m.titulo).collect();
        assert_eq!(titulos, ["Antigo", "Novo"]);
    }

    #[test]
    fn marcador_dentro_mover_e_trocar_pagina() {
        use crate::MoverMarcador as M;
        let mut pdf = crate::testes::pdf_teste();
        pdf.inserir_em_branco(2).unwrap();
        pdf.criar_marcador("A", 1, None).unwrap();
        pdf.criar_marcador("B", 1, None).unwrap();
        assert_eq!(pdf.criar_marcador_dentro("A1", 2, 0).unwrap(), 1);
        let arvore = |p: &crate::DocumentoPdf| p.marcadores().into_iter().map(|m| (m.titulo, m.nivel)).collect::<Vec<_>>();
        let par = |t: &str, n: usize| (t.to_string(), n);
        assert_eq!(arvore(&pdf), [par("A", 1), par("A1", 2), par("B", 1)]);
        // B entra em A (depois de A1), sai de novo, sobe acima de A e A desce de volta.
        assert_eq!(pdf.mover_marcador(2, M::Dentro).unwrap(), 2);
        assert_eq!(arvore(&pdf), [par("A", 1), par("A1", 2), par("B", 2)]);
        assert_eq!(pdf.mover_marcador(2, M::Fora).unwrap(), 2);
        assert_eq!(pdf.mover_marcador(2, M::Subir).unwrap(), 0);
        assert_eq!(arvore(&pdf), [par("B", 1), par("A", 1), par("A1", 2)]);
        assert!(pdf.mover_marcador(0, M::Subir).is_err());
        assert!(pdf.mover_marcador(0, M::Fora).is_err());
        assert_eq!(pdf.mover_marcador(0, M::Descer).unwrap(), 2, "B desce para depois de A e do A1");
        pdf.trocar_pagina_marcador(0, 2).unwrap();
        let pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(arvore(&pdf), [par("A", 1), par("A1", 2), par("B", 1)]);
        assert_eq!(pdf.marcadores()[0].pagina, 2);
        let raiz = pdf.raiz_do_sumario().unwrap();
        assert_eq!(pdf.documento.get_dictionary(raiz).unwrap().get(b"Count").unwrap().as_i64().unwrap(), 3);
    }

    #[test]
    fn apaga_e_troca_destino_de_um_link() {
        use crate::Destino as D;
        let mut pdf = crate::testes::pdf_teste();
        pdf.inserir_em_branco(2).unwrap();
        pdf.inserir_link(1, [10.0, 10.0, 50.0, 20.0], D::Endereco("exemplo.com".into())).unwrap();
        pdf.inserir_link(1, [10.0, 30.0, 50.0, 40.0], D::Pagina(2)).unwrap();
        let links = pdf.links_da_pagina(1);
        assert_eq!(links.len(), 2);
        pdf.trocar_destino_link(1, links[0].indice, D::Pagina(1)).unwrap();
        assert_eq!(pdf.links_da_pagina(1)[0].destino, Some(D::Pagina(1)));
        pdf.apagar_link(1, links[1].indice).unwrap();
        let pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(pdf.links(1), [([10.0, 10.0, 50.0, 20.0], D::Pagina(1))]);
        let mut pdf = pdf;
        assert!(pdf.apagar_link(1, 7).is_err());
        assert!(pdf.trocar_destino_link(1, 0, D::Endereco("  ".into())).is_err());
    }

    #[test]
    fn destinos_nomeados_criar_mudar_apagar_e_os_do_catalogo() {
        let mut pdf = crate::testes::pdf_teste();
        pdf.inserir_em_branco(2).unwrap();
        // Um destino do jeito antigo (/Dests no catálogo) e um link que vai pelo nome.
        let p2 = pdf.id_pagina(2).unwrap();
        pdf.documento.catalog_mut().unwrap().set("Dests", dictionary! { "antigo" => vec![Object::Reference(p2), "Fit".into()] });
        pdf.criar_destino_nomeado(" Capítulo 1 ", 1).unwrap();
        assert!(pdf.criar_destino_nomeado("Capítulo 1", 2).is_err(), "nome repetido");
        assert!(pdf.criar_destino_nomeado("  ", 1).is_err());
        assert!(pdf.criar_destino_nomeado("x", 9).is_err());
        let nomes = |pdf: &crate::DocumentoPdf| pdf.destinos_nomeados().into_iter().map(|d| (d.nome, d.pagina)).collect::<Vec<_>>();
        assert_eq!(nomes(&pdf), [("Capítulo 1".to_string(), Some(1)), ("antigo".to_string(), Some(2))]);
        assert_eq!(pdf.destinos_nomeados()[1].topo, None, "/Fit não tem altura");
        // Destino com altura (/XYZ): "arquivo.pdf#alto" rola até ela.
        let mut alto = crate::testes::pdf_teste();
        let p = alto.id_pagina(1).unwrap();
        alto.documento.catalog_mut().unwrap().set("Dests", dictionary! { "alto" => vec![Object::Reference(p), "XYZ".into(), Object::Null, Object::Real(300.0), Object::Null] });
        assert_eq!(alto.destinos_nomeados().into_iter().map(|d| (d.pagina, d.topo)).collect::<Vec<_>>(), [(Some(1), Some(300.0))]);
        let link = pdf.documento.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()], "Dest" => Object::Name(b"antigo".to_vec()) });
        let p1 = pdf.id_pagina(1).unwrap();
        pdf.por_anotacao(p1, link).unwrap();
        assert_eq!(pdf.links(1)[0].1, crate::Destino::Pagina(2));
        pdf.trocar_pagina_destino_nomeado("antigo", 1).unwrap();
        let mut pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(nomes(&pdf)[1], ("antigo".to_string(), Some(1)));
        assert_eq!(pdf.links(1), [([0.0, 0.0, 9.0, 9.0], crate::Destino::Pagina(1))], "o link pelo nome acompanha");
        pdf.apagar_destino_nomeado("Capítulo 1").unwrap();
        assert!(pdf.apagar_destino_nomeado("Capítulo 1").is_err());
        assert_eq!(nomes(&pdf).len(), 1);
        pdf.apagar_destino_nomeado("antigo").unwrap();
        assert!(pdf.destinos_nomeados().is_empty());
    }

    #[test]
    fn contorno_e_area_do_link() {
        let mut pdf = crate::testes::pdf_teste();
        pdf.inserir_link(1, [10.0, 10.0, 50.0, 20.0], crate::Destino::Pagina(1)).unwrap();
        let i = pdf.links_da_pagina(1)[0].indice;
        assert_eq!(pdf.links_da_pagina(1)[0].borda, None, "link novo é invisível");
        let azul = BordaLink { cor: [0.0, 0.0, 1.0], largura: 2.0, estilo: EstiloBorda::Tracejada };
        pdf.trocar_borda_link(1, i, Some(azul)).unwrap();
        pdf.trocar_caixa_link(1, i, [80.0, 90.0, 20.0, 60.0]).unwrap();
        assert!(pdf.trocar_caixa_link(1, i, [5.0, 5.0, 5.5, 30.0]).is_err(), "área sem largura");
        let mut pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let l = &pdf.links_da_pagina(1)[0];
        assert_eq!((l.caixa, l.borda, l.destino.clone()), ([20.0, 60.0, 80.0, 90.0], Some(azul), Some(crate::Destino::Pagina(1))));
        // A aparência acompanha a área nova (é ela que os leitores desenham).
        let ap = pdf.links_aparencia(1, i);
        assert!(ap.contains("[3 2] 0 d 21 61 58 28 re S"), "{ap}");
        pdf.trocar_borda_link(1, i, None).unwrap();
        assert_eq!(pdf.links_da_pagina(1)[0].borda, None);
        assert!(pdf.links_aparencia(1, i).is_empty());
        assert!(pdf.trocar_borda_link(1, 9, None).is_err());
    }

    impl crate::DocumentoPdf {
        fn links_aparencia(&self, pagina: u32, indice: usize) -> String {
            let id = self.id_pagina(pagina).unwrap();
            let lista = self.lista_anotacoes(id);
            let a = resolver(&self.documento, &lista[indice]).unwrap().as_dict().unwrap();
            let Ok(n) = a.get(b"AP").and_then(Object::as_dict).and_then(|ap| ap.get(b"N")).and_then(Object::as_reference) else { return String::new() };
            String::from_utf8_lossy(&self.documento.get_object(n).unwrap().as_stream().unwrap().content).into_owned()
        }
    }

    #[test]
    fn links_da_pagina_endereco_pagina_e_nome() {
        let mut pdf = crate::testes::pdf_teste();
        pdf.inserir_link(1, [10.0, 10.0, 50.0, 20.0], crate::Destino::Endereco("exemplo.com".into())).unwrap();
        pdf.inserir_link(1, [10.0, 30.0, 50.0, 40.0], crate::Destino::Pagina(1)).unwrap();
        let doc = &mut pdf.documento;
        let pagina = *doc.get_pages().get(&1).unwrap();
        // Destino com nome (árvore /Names /Dests) e um link que tenta abrir programa.
        let nomeado = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![0.into(), 0.into(), 5.into(), 5.into()], "Dest" => Object::string_literal("cap1") });
        let programa = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![0.into(), 0.into(), 5.into(), 5.into()],
            "A" => dictionary! { "S" => "URI", "URI" => Object::string_literal("file:///c:/windows/calc.exe") } });
        doc.catalog_mut().unwrap().set("Names", dictionary! { "Dests" => dictionary! { "Names" => vec![Object::string_literal("cap1"), vec![pagina.into(), "Fit".into()].into()] } });
        let annots = doc.get_dictionary(pagina).unwrap().get(b"Annots").unwrap().clone();
        let mut lista = match annots { Object::Array(v) => v, Object::Reference(r) => doc.get_object(r).unwrap().as_array().unwrap().clone(), _ => vec![] };
        // Link de sumário com a altura do título (/XYZ): o clique rola até ela.
        let xyz = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![0.into(), 0.into(), 5.into(), 5.into()],
            "Dest" => vec![pagina.into(), "XYZ".into(), Object::Null, Object::Real(480.0), Object::Null] });
        lista.extend([nomeado.into(), programa.into(), xyz.into()]);
        doc.get_dictionary_mut(pagina).unwrap().set("Annots", lista);
        let destinos: Vec<crate::Destino> = pdf.links(1).into_iter().map(|l| l.1).collect();
        assert_eq!(destinos, [crate::Destino::Endereco("https://exemplo.com".into()), crate::Destino::Pagina(1), crate::Destino::Pagina(1), crate::Destino::Pagina(1)]);
        let topos: Vec<Option<f32>> = pdf.links_com_topo(1).into_iter().map(|l| l.2).collect();
        assert_eq!(topos.last(), Some(&Some(480.0)));
        assert_eq!(topos[2], None, "/Fit não tem altura");
        // Link para a página 3 de outro PDF: grava /GoToR e lê de volta; o Comprimir não o toma por quebrado.
        pdf.inserir_link(1, [60.0, 10.0, 90.0, 20.0], crate::Destino::Arquivo("anexos\\contrato.pdf".into(), 3)).unwrap();
        pdf.inserir_link(1, [60.0, 30.0, 90.0, 40.0], crate::Destino::ArquivoNomeado("contrato.pdf".into(), " Cláusula 2 ".into())).unwrap();
        let pdf = &mut crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert!(pdf.links(1).iter().any(|l| l.1 == crate::Destino::Arquivo("anexos/contrato.pdf".into(), 3)));
        assert!(pdf.links(1).iter().any(|l| l.1 == crate::Destino::ArquivoNomeado("contrato.pdf".into(), "Cláusula 2".into())));
        assert_eq!(pdf.tirar_destinos_quebrados().0, 0);
    }

    #[test]
    fn tira_link_e_marcador_que_levam_a_pagina_que_nao_existe() {
        let mut pdf = crate::testes::pdf_teste();
        pdf.inserir_link(1, [10.0, 10.0, 50.0, 20.0], crate::Destino::Endereco("exemplo.com".into())).unwrap();
        pdf.inserir_link(1, [10.0, 30.0, 50.0, 40.0], crate::Destino::Pagina(1)).unwrap();
        let fantasma = Object::Reference((9999, 0));
        let pagina = pdf.id_pagina(1).unwrap();
        let quebrado = pdf.documento.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![0.into(), 0.into(), 5.into(), 5.into()], "Dest" => vec![fantasma.clone(), "Fit".into()] });
        let sem_nome = pdf.documento.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![0.into(), 0.into(), 5.into(), 5.into()], "Dest" => Object::string_literal("sumiu") });
        let mut lista = pdf.lista_anotacoes(pagina);
        lista.extend([quebrado.into(), sem_nome.into()]);
        pdf.documento.get_dictionary_mut(pagina).unwrap().set("Annots", lista);
        pdf.criar_marcador("Bom", 1, None).unwrap();
        pdf.criar_marcador("Ruim", 1, Some(0)).unwrap();
        let ruim = pdf.item_do_sumario(1).unwrap();
        pdf.documento.get_dictionary_mut(ruim).unwrap().set("Dest", vec![fantasma, "Fit".into()]);
        assert_eq!(pdf.tirar_destinos_quebrados(), (2, 1));
        assert_eq!(pdf.links_da_pagina(1).len(), 2);
        let titulos: Vec<String> = pdf.marcadores().into_iter().map(|m| m.titulo).collect();
        assert_eq!(titulos, ["Bom"]);
        assert_eq!(pdf.tirar_destinos_quebrados(), (0, 0));
    }
}
