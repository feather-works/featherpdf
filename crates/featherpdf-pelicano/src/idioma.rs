//! Textos da interface em pt-BR, en-US e es-ES (o mesmo esquema do FeatherSheet e do FeatherDocs).
//!
//! O português escrito no código é a fonte e a chave: em pt-BR, [`tr`] devolve o próprio texto;
//! nos outros idiomas procura a chave em `dados/en-US.json` / `dados/es-ES.json` e, se faltar,
//! mostra o português. O idioma é global e a tela troca na hora: as `view` chamam `tr` a cada quadro.
//!
//! - `tr("Salvar")`: texto fixo.
//! - `trf!("Página {n} de {}", total)`: igual ao `format!`; a tradução repete os mesmos
//!   marcadores (`{}`, `{n}`, `{:.1}`…), em qualquer ordem.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// Os idiomas da interface; o código é o que fica gravado no `config.txt`.
pub const IDIOMAS: [(&str, &str); 3] = [("pt-BR", "Português (Brasil)"), ("en-US", "English"), ("es-ES", "Español")];

static LINGUA: AtomicU8 = AtomicU8::new(0);

fn indice(codigo: &str) -> u8 {
    if codigo.starts_with("en") { 1 } else if codigo.starts_with("es") { 2 } else { 0 }
}

/// O código suportado mais próximo do idioma do sistema ("en_GB.UTF-8" → "en-US").
pub fn suportado(sistema: Option<&str>) -> &'static str {
    IDIOMAS[usize::from(indice(sistema.unwrap_or("pt")))].0
}

/// O idioma do sistema, já no código suportado.
pub fn do_sistema() -> &'static str { suportado(sys_locale::get_locale().as_deref()) }

/// Troca o idioma da interface (na abertura e nas Configurações).
pub fn definir(codigo: &str) {
    // Os testes conferem os textos em português, qualquer que seja o idioma do computador.
    if cfg!(test) { return; }
    forcar(codigo);
}

/// O mesmo que [`definir`], também nos testes (a captura de tela em outro idioma).
pub(crate) fn forcar(codigo: &str) {
    LINGUA.store(indice(codigo), Ordering::Relaxed);
    // O F12, as janelas e as barras do feather-ui usam o mesmo dicionário.
    feather_ui::idioma::definir_tradutor(|pt| match LINGUA.load(Ordering::Relaxed) {
        0 => None,
        l => dicionario(l).get(pt).map(String::as_str),
    });
}

/// O código do idioma atual.
pub fn atual() -> &'static str { IDIOMAS[usize::from(LINGUA.load(Ordering::Relaxed))].0 }

fn ler(json: &str) -> HashMap<String, String> {
    let mapa: HashMap<String, String> = serde_json::from_str(json).expect("dicionário de idioma inválido");
    mapa.into_iter().filter(|(k, _)| !k.starts_with("//")).collect()
}

fn dicionario(l: u8) -> &'static HashMap<String, String> {
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    static ES: OnceLock<HashMap<String, String>> = OnceLock::new();
    if l == 1 { EN.get_or_init(|| ler(include_str!("../dados/en-US.json"))) } else { ES.get_or_init(|| ler(include_str!("../dados/es-ES.json"))) }
}

/// O texto no idioma da interface (`pt` é o texto em português).
pub fn tr(pt: &str) -> &str {
    match LINGUA.load(Ordering::Relaxed) {
        0 => pt,
        l => dicionario(l).get(pt).map_or(pt, String::as_str),
    }
}

/// Um pedaço do modelo do `format!`: texto ou marcador `{...}`.
#[derive(Debug, Clone, PartialEq)]
enum Peca { Texto(String), Marcador(String) }

fn pecas(modelo: &str) -> Vec<Peca> {
    let mut saida = Vec::new();
    let mut texto = String::new();
    let mut it = modelo.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' if it.peek() == Some(&'{') => { it.next(); texto.push('{'); }
            '}' if it.peek() == Some(&'}') => { it.next(); texto.push('}'); }
            '{' => {
                if !texto.is_empty() { saida.push(Peca::Texto(std::mem::take(&mut texto))); }
                let mut m = String::from("{");
                for d in it.by_ref() { m.push(d); if d == '}' { break; } }
                saida.push(Peca::Marcador(m));
            }
            _ => texto.push(c),
        }
    }
    if !texto.is_empty() { saida.push(Peca::Texto(texto)); }
    saida
}

#[cfg(test)]
fn marcadores(modelo: &str) -> Vec<String> {
    let mut m: Vec<String> = pecas(modelo).into_iter().filter_map(|p| match p { Peca::Marcador(m) => Some(m), Peca::Texto(_) => None }).collect();
    m.sort();
    m
}

/// O valor de cada marcador, comparando o texto já formatado em português com o modelo.
fn valores(modelo: &[Peca], formatado: &str) -> Option<Vec<String>> {
    let mut resto = formatado;
    let mut valores = Vec::new();
    for i in 0..modelo.len() {
        match &modelo[i] {
            Peca::Texto(t) => resto = resto.strip_prefix(t.as_str())?,
            Peca::Marcador(_) => match modelo.get(i + 1) {
                Some(Peca::Texto(prox)) => {
                    let ultimo = i + 2 >= modelo.len();
                    let fim = if ultimo { resto.rfind(prox.as_str())? } else { resto.find(prox.as_str())? };
                    if ultimo && fim + prox.len() != resto.len() { return None; }
                    valores.push(resto[..fim].to_owned());
                    resto = &resto[fim..];
                }
                // Dois marcadores colados: não dá para separar com segurança.
                Some(Peca::Marcador(_)) => return None,
                None => { valores.push(resto.to_owned()); resto = ""; }
            },
        }
    }
    resto.is_empty().then_some(valores)
}

/// A versão traduzida de um texto formatado: `modelo_pt` é o literal do `format!`, `formatado`
/// o resultado em português. Sem tradução, ou se o texto não casar com o modelo, fica o português.
pub fn traduzir_formatado(modelo_pt: &str, formatado: String) -> String {
    let l = LINGUA.load(Ordering::Relaxed);
    if l == 0 { return formatado; }
    let Some(traducao) = dicionario(l).get(modelo_pt) else { return formatado };
    let pt = pecas(modelo_pt);
    let Some(vals) = valores(&pt, &formatado) else { return formatado };
    // O `{e}` pode ser um erro do core em português (`"Não consegui abrir {}: {e}"`).
    montar(l, &pt, &pecas(traducao), &vals).unwrap_or(formatado)
}

/// Um texto que já chegou pronto em português (erro do `featherpdf-core`/`-io`, que não dependem da
/// interface): procura igual no dicionário e, senão, um modelo com marcadores que case com ele
/// (`"Página {num} inexistente."`). Só o valor de `{e}`/`{err}` (o erro de dentro de `"{nome}: {e}"`)
/// passa pelo mesmo caminho: caminho de arquivo, nome e data entram como vieram. Sem nada que case,
/// fica o português.
pub fn tr_erro(pt: &str) -> String { erro_em(LINGUA.load(Ordering::Relaxed), pt) }

fn erro_em(l: u8, pt: &str) -> String {
    if l == 0 || pt.is_empty() { return pt.to_owned(); }
    if let Some(t) = dicionario(l).get(pt) { return t.clone(); }
    for m in modelos(l) {
        // Cada valor é mais curto que o texto (o modelo tem texto fixo): a recursão termina.
        if let Some(vals) = valores(&m.pt, pt) { return montar(l, &m.pt, &m.traducao, &vals).unwrap_or_else(|| pt.to_owned()); }
    }
    pt.to_owned()
}

/// Um modelo do dicionário já em pedaços: o português e a tradução.
struct Modelo { pt: Vec<Peca>, traducao: Vec<Peca> }

/// O marcador que leva um erro (`"{nome}: {e}"`): só o valor dele é traduzido de novo.
fn e_erro(m: &str) -> bool { m == "{e}" || m == "{err}" }

/// Os modelos que o [`tr_erro`] tenta, dos mais longos aos mais curtos (o mais específico ganha:
/// "Não consegui abrir {}: {e}" antes de "{}: {e}"; empate pelo texto, para dar sempre o mesmo).
/// Só os com letra no texto fixo (`"{d:02}/{m:02}"` casava com todo caminho) e que começam por texto
/// ou levam um erro (`"{} de {ano}"` comia o " de " de "Contrato de aluguel.pdf").
fn modelos(l: u8) -> &'static [Modelo] {
    static EN: OnceLock<Vec<Modelo>> = OnceLock::new();
    static ES: OnceLock<Vec<Modelo>> = OnceLock::new();
    (if l == 1 { &EN } else { &ES }).get_or_init(|| {
        let mut v: Vec<(&String, &String)> = dicionario(l).iter().filter(|(k, _)| {
            let p = pecas(k);
            let tem_letra = p.iter().any(|x| matches!(x, Peca::Texto(t) if t.chars().any(char::is_alphabetic)));
            let marcadores: Vec<&str> = p.iter().filter_map(|x| match x { Peca::Marcador(m) => Some(m.as_str()), Peca::Texto(_) => None }).collect();
            tem_letra && !marcadores.is_empty() && (matches!(p.first(), Some(Peca::Texto(_))) || marcadores.iter().any(|m| e_erro(m)))
        }).collect();
        v.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(b.0)));
        v.into_iter().map(|(k, t)| Modelo { pt: pecas(k), traducao: pecas(t) }).collect()
    })
}

/// A tradução com os valores no lugar dos marcadores; o valor de um erro também passa pelo [`tr_erro`].
fn montar(l: u8, pt: &[Peca], traducao: &[Peca], vals: &[String]) -> Option<String> {
    let marc: Vec<&str> = pt.iter().filter_map(|p| match p { Peca::Marcador(m) => Some(m.as_str()), Peca::Texto(_) => None }).collect();
    let mut usados = vec![false; marc.len()];
    let mut saida = String::new();
    for p in traducao {
        match p {
            Peca::Texto(t) => saida.push_str(t),
            Peca::Marcador(m) => {
                let j = marc.iter().enumerate().position(|(j, x)| !usados[j] && x == m)?;
                usados[j] = true;
                if e_erro(m) { saida.push_str(&erro_em(l, &vals[j])); } else { saida.push_str(&vals[j]); }
            }
        }
    }
    Some(saida)
}

/// `trf!(modelo, args...)`: como `format!`, com o modelo traduzido.
#[macro_export]
macro_rules! trf {
    ($modelo:literal $($resto:tt)*) => {
        $crate::idioma::traduzir_formatado($modelo, format!($modelo $($resto)*))
    };
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Cada item da verificação de PDF/A (2b e 3b, com anexo e sem) sai traduzido nas duas línguas.
    #[test]
    fn verificacao_pdfa_traduzida() {
        for t in ["Fontes do computador", "Embute do computador: Calibri, Arial"] {
            for l in [1, 2] { assert_ne!(erro_em(l, t), t, "sem tradução ({l}): {t}"); }
        }
        assert_eq!(erro_em(1, "Embute do computador: Calibri, Arial"), "Embeds from the computer: Calibri, Arial");
        let mut pdf = featherpdf_io::criar_a4().unwrap();
        let limpo = pdf.clone();
        pdf.anexar("nota.xml", b"<nfe/>".to_vec()).unwrap();
        for doc in [&limpo, &pdf] {
            for parte in [2, 3] {
                for i in doc.verificar_pdfa_parte(parte) {
                    for t in [i.regra, i.detalhe.as_str()].into_iter().filter(|t| !t.is_empty()) {
                        for l in [1, 2] { assert_ne!(erro_em(l, t), t, "sem tradução ({l}): {t}"); }
                    }
                }
            }
        }
    }

    /// Os dois dicionários têm as mesmas chaves e, em cada tradução, os mesmos marcadores.
    #[test]
    fn dicionarios_cobrem_os_mesmos_textos_com_os_mesmos_marcadores() {
        let (en, es) = (dicionario(1), dicionario(2));
        let mut faltam = Vec::new();
        for pt in en.keys().chain(es.keys()) {
            for (nome, d) in [("en-US", en), ("es-ES", es)] {
                match d.get(pt) {
                    None => faltam.push(format!("{nome}: {pt:?}")),
                    Some(t) if marcadores(t) != marcadores(pt) => faltam.push(format!("{nome} (marcadores): {pt:?}")),
                    _ => {}
                }
            }
        }
        faltam.sort();
        faltam.dedup();
        assert!(faltam.is_empty(), "{} textos sem tradução:\n{}", faltam.len(), faltam.join("\n"));
    }

    /// Todo `tr("…")` e `trf!("…")` com texto literal no código tem tradução.
    #[test]
    fn todo_texto_marcado_no_codigo_tem_traducao() {
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut faltam = Vec::new();
        for e in std::fs::read_dir(pasta).unwrap().flatten() {
            let codigo = std::fs::read_to_string(e.path()).unwrap();
            if e.file_name() == "idioma.rs" { continue; }
            for texto in literais_marcados(&codigo) {
                if !dicionario(1).contains_key(&texto) || !dicionario(2).contains_key(&texto) {
                    faltam.push(format!("{}: {texto:?}", e.file_name().to_string_lossy()));
                }
            }
        }
        faltam.sort();
        faltam.dedup();
        assert!(faltam.is_empty(), "{} textos sem tradução:\n{}", faltam.len(), faltam.join("\n"));
    }

    /// Os literais logo depois de `tr(` e `trf!(`.
    pub(crate) fn literais_marcados(codigo: &str) -> Vec<String> {
        let mut saida = Vec::new();
        for (i, _) in codigo.match_indices('t') {
            if codigo[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') { continue; }
            let resto = &codigo[i..];
            let Some(corpo) = resto.strip_prefix("tr(").or_else(|| resto.strip_prefix("trf!(")) else { continue };
            let mut cs = corpo.trim_start().chars().peekable();
            if cs.next() == Some('"') {
                let mut texto = String::new();
                while let Some(c) = cs.next() {
                    match c {
                        '"' => break,
                        '\\' => match cs.next() {
                            Some('n') => texto.push('\n'),
                            Some('\n') => while cs.peek().is_some_and(|c| c.is_whitespace()) { cs.next(); },
                            Some(o) => texto.push(o),
                            None => {}
                        },
                        _ => texto.push(c),
                    }
                }
                saida.push(texto);
            }
        }
        saida
    }

    #[test]
    fn erro_do_core_sai_traduzido_tambem_dentro_de_outro_texto() {
        assert_eq!(erro_em(1, "A tabela precisa de pelo menos duas linhas de texto."), dicionario(1)["A tabela precisa de pelo menos duas linhas de texto."]);
        assert_eq!(erro_em(1, "Página 7 inexistente."), "Page 7 does not exist.");
        // O modelo da interface com o erro do core dentro: os dois saem em inglês.
        assert_eq!(erro_em(1, "Não consegui abrir x.pdf: Página 7 inexistente."), "Couldn't open x.pdf: Page 7 does not exist.");
        assert_eq!(erro_em(1, "relatório.pdf"), "relatório.pdf", "o que não casa fica");
        // Detalhe da verificação de acessibilidade (o painel do preflight passa por aqui).
        assert_eq!(erro_em(2, "Sem descrição (/Alt) em 2 de 5 figura(s): o leitor de tela só diz “imagem”."),
            "Sin descripción (/Alt) en 2 de 5 figura(s): el lector de pantalla solo dice “imagen”.");
        // Caminho, " de " e data entram como vieram (os modelos de data e de mês não casam com eles).
        assert_eq!(erro_em(1, "/home/ana/x.pdf"), "/home/ana/x.pdf");
        assert_eq!(erro_em(1, "Contrato de aluguel.pdf"), "Contrato de aluguel.pdf");
        assert_eq!(erro_em(1, "Não consegui abrir /home/a/Contrato de aluguel.pdf: Página 7 inexistente."),
            "Couldn't open /home/a/Contrato de aluguel.pdf: Page 7 does not exist.");
        let pt = pecas("Salvo em {}");
        let vals = valores(&pt, "Salvo em /home/a/b.pdf").unwrap();
        assert_eq!(vals, ["/home/a/b.pdf"]);
        assert_eq!(erro_em(0, "Página 7 inexistente."), "Página 7 inexistente.");
    }

    #[test]
    fn idioma_do_sistema_cai_no_suportado() {
        assert_eq!(suportado(Some("en_GB.UTF-8")), "en-US");
        assert_eq!(suportado(Some("es-MX")), "es-ES");
        assert_eq!(suportado(Some("fr-FR")), "pt-BR");
        assert_eq!(suportado(None), "pt-BR");
    }

    #[test]
    fn formatado_troca_a_ordem_dos_marcadores() {
        let pt = pecas("Página {n} de {}");
        assert_eq!(valores(&pt, "Página 3 de 10"), Some(vec!["3".into(), "10".into()]));
        assert_eq!(literais_marcados(r#"x(tr("Abrir")); trf!("Lidas {n}", n=1); str("não")"#), ["Abrir", "Lidas {n}"]);
    }
}
