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
    let Some(modelo) = dicionario(l).get(modelo_pt) else { return formatado };
    let pt = pecas(modelo_pt);
    let Some(vals) = valores(&pt, &formatado) else { return formatado };
    let marc: Vec<&str> = pt.iter().filter_map(|p| match p { Peca::Marcador(m) => Some(m.as_str()), Peca::Texto(_) => None }).collect();
    let mut usados = vec![false; marc.len()];
    let mut saida = String::with_capacity(formatado.len() + 16);
    for p in pecas(modelo) {
        match p {
            Peca::Texto(t) => saida.push_str(&t),
            Peca::Marcador(m) => match marc.iter().enumerate().position(|(j, x)| !usados[j] && *x == m) {
                Some(j) => { usados[j] = true; saida.push_str(&vals[j]); }
                None => return formatado,
            },
        }
    }
    saida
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
