//! Arquivo ▸ Propriedades do documento, como no Acrobat: título, autor, assunto e palavras-chave
//! (editáveis, no dicionário Info) e o que o arquivo diz de si (programa, datas, versão, páginas).
use lopdf::{Dictionary, Object};

use crate::DocumentoPdf;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Propriedades {
    pub titulo: String,
    pub autor: String,
    pub assunto: String,
    pub palavras: String,
    /// Programa que criou o original (`Creator`) e o que gerou o PDF (`Producer`).
    pub criador: String,
    pub produtor: String,
    /// Já no formato dd/mm/aaaa hh:mm (vazio se o arquivo não diz).
    pub criado: String,
    pub modificado: String,
    pub versao: String,
    pub paginas: u32,
    /// Tamanho da primeira página em milímetros.
    pub tamanho_mm: Option<(f32, f32)>,
    /// PDF marcado (com estrutura para leitor de tela).
    pub marcado: bool,
    /// O que o XMP do catálogo diz (rótulo, valor), na ordem de `XMP`; vazio se não há XMP.
    pub xmp: Vec<(&'static str, String)>,
}

/// Campos do XMP mostrados nas Propriedades: marca no XML e rótulo (a chave da tradução).
const XMP: [(&str, &str); 7] = [("dc:title", "Título"), ("dc:creator", "Autor"), ("dc:description", "Assunto"),
    ("pdf:Keywords", "Palavras-chave"), ("xmp:CreatorTool", "Aplicativo"), ("pdf:Producer", "Gerador do PDF"), ("pdfaid:part", "PDF/A")];

/// Valor de `marca` no XMP: o texto do elemento (sem as marcas de dentro, como rdf:li) ou o atributo `marca="…"`.
fn valor_xmp(x: &str, marca: &str) -> Option<String> {
    let bruto = if let Some(i) = x.find(&format!("<{marca}>")).or_else(|| x.find(&format!("<{marca} "))) {
        let resto = &x[i..];
        let (ini, fim) = (resto.find('>')? + 1, resto.find(&format!("</{marca}>"))?);
        let mut t = String::new();
        let mut dentro = false;
        for c in resto.get(ini..fim)?.chars() {
            match c { '<' => { dentro = true; t.push(' ') } '>' => dentro = false, c if !dentro => t.push(c), _ => {} }
        }
        t
    } else {
        let i = x.find(&format!("{marca}=")).map(|i| i + marca.len() + 1)?;
        let aspa = x[i..].chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let fim = x[i + 1..].find(aspa)?;
        x[i + 1..i + 1 + fim].to_string()
    };
    let t = crate::sem_entidades(&bruto).split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then_some(t)
}

fn campos_xmp(x: &str) -> Vec<(&'static str, String)> {
    XMP.iter().filter_map(|&(marca, rotulo)| {
        let mut v = valor_xmp(x, marca)?;
        if marca == "pdfaid:part" { v.push_str(&valor_xmp(x, "pdfaid:conformance").unwrap_or_default()); }
        Some((rotulo, v))
    }).collect()
}

/// Texto de um `String` do PDF: UTF-16 com BOM ou PDFDocEncoding (≈ Latin-1).
pub(crate) fn texto(o: &Object) -> Option<String> {
    let Object::String(b, _) = o else { return None };
    Some(if b.starts_with(&[0xFE, 0xFF]) {
        String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(&b[3..]).into_owned()
    } else { b.iter().map(|&c| c as char).collect() })
}

/// Texto para gravar: ASCII como está, o resto em UTF-16 (acentos aparecem em qualquer leitor).
pub(crate) fn objeto_texto(t: &str) -> Object {
    if t.is_ascii() { return Object::string_literal(t); }
    let mut b = vec![0xFE, 0xFF];
    b.extend(t.encode_utf16().flat_map(u16::to_be_bytes));
    Object::String(b, lopdf::StringFormat::Hexadecimal)
}

/// Data do PDF como "08/11/2026 18:30" no fuso do computador; vazio se não for data.
pub fn data_legivel(d: &str) -> String {
    data_no_fuso(d, &chrono::Local).unwrap_or_default()
}

/// `D:20261108183000Z` ou `…-03'00'` no fuso pedido. Sem fuso escrito (ou sem hora), fica como está.
pub(crate) fn data_no_fuso<F: chrono::TimeZone>(d: &str, fuso: &F) -> Option<String> where F::Offset: std::fmt::Display {
    let d = d.trim().trim_start_matches("D:");
    let n = |a: usize, b: usize| d.get(a..b).filter(|s| s.bytes().all(|c| c.is_ascii_digit()));
    let (a, m, dia) = (n(0, 4)?, n(4, 6)?, n(6, 8)?);
    let (Some(h), Some(min)) = (n(8, 10), n(10, 12)) else { return Some(format!("{dia}/{m}/{a}")) };
    let instante = || {
        let z = d.get(if n(12, 14).is_some() { 14 } else { 12 }..)?;
        let sinal = match z.chars().next()? { 'Z' => 0, '+' => 1, '-' => -1, _ => return None };
        let num = |a: usize, b: usize| z.get(a..b).and_then(|t| t.parse::<i64>().ok());
        let desvio = if sinal == 0 { 0 } else { sinal * (num(1, 3)? * 60 + num(4, 6).unwrap_or(0)) };
        let escrito = chrono::NaiveDate::from_ymd_opt(a.parse().ok()?, m.parse().ok()?, dia.parse().ok()?)?.and_hms_opt(h.parse().ok()?, min.parse().ok()?, 0)?;
        let utc = escrito.checked_sub_signed(chrono::Duration::try_minutes(desvio)?)?;
        Some(fuso.from_utc_datetime(&utc).format("%d/%m/%Y %H:%M").to_string())
    };
    Some(instante().unwrap_or_else(|| format!("{dia}/{m}/{a} {h}:{min}")))
}

impl DocumentoPdf {
    fn info(&self) -> Option<&Dictionary> {
        match self.documento.trailer.get(b"Info").ok()? {
            Object::Reference(id) => self.documento.get_dictionary(*id).ok(),
            Object::Dictionary(d) => Some(d),
            _ => None,
        }
    }

    pub fn propriedades(&self) -> Propriedades {
        let info = self.info();
        let campo = |k: &[u8]| info.and_then(|i| i.get(k).ok()).and_then(texto).unwrap_or_default().trim().to_string();
        let catalogo = self.documento.catalog().ok();
        let marcado = catalogo.and_then(|c| c.get(b"MarkInfo").ok())
            .and_then(|o| match o { Object::Reference(id) => self.documento.get_dictionary(*id).ok(), o => o.as_dict().ok() })
            .and_then(|d| d.get(b"Marked").ok()).and_then(|o| o.as_bool().ok()).unwrap_or(false);
        // A versão do catálogo vale quando é maior que a do cabeçalho (PDF atualizado por cima).
        let versao = catalogo.and_then(|c| c.get(b"Version").ok()).and_then(|o| o.as_name().ok())
            .map(|v| String::from_utf8_lossy(v).into_owned())
            .filter(|v| v.as_str() > self.documento.version.as_str())
            .unwrap_or_else(|| self.documento.version.clone());
        const MM_POR_PT: f32 = 25.4 / 72.0;
        Propriedades {
            titulo: campo(b"Title"), autor: campo(b"Author"), assunto: campo(b"Subject"), palavras: campo(b"Keywords"),
            criador: campo(b"Creator"), produtor: campo(b"Producer"),
            criado: data_legivel(&campo(b"CreationDate")), modificado: data_legivel(&campo(b"ModDate")),
            versao, paginas: self.total_paginas(),
            tamanho_mm: self.tamanhos().first().map(|(l, a)| (l * MM_POR_PT, a * MM_POR_PT)),
            marcado,
            xmp: self.xmp_do_catalogo().map(|x| campos_xmp(&x)).unwrap_or_default(),
        }
    }

    /// O XML do `/Metadata` do catálogo, se houver.
    pub(crate) fn xmp_do_catalogo(&self) -> Option<String> {
        let m = self.documento.catalog().ok()?.get(b"Metadata").ok()?;
        let s = match m { Object::Reference(r) => self.documento.get_object(*r).ok()?, o => o }.as_stream().ok()?;
        Some(String::from_utf8_lossy(&s.decompressed_content_with_limit(crate::TETO_FLUXO).unwrap_or_else(|_| s.content.clone())).into_owned())
    }

    /// Grava título, autor, assunto e palavras-chave (vazio tira o campo). `Ok(false)` se nada mudou.
    // shortcut: o XMP (`/Metadata`) não é reescrito; leitor que prefere o XMP mostra o valor antigo e um
    // PDF/A deixa de bater Info com XMP. Reescrever o XMP junto se aparecer relato.
    pub fn definir_propriedades(&mut self, titulo: &str, autor: &str, assunto: &str, palavras: &str) -> Result<bool, String> {
        let atual = self.propriedades();
        if (atual.titulo.as_str(), atual.autor.as_str(), atual.assunto.as_str(), atual.palavras.as_str())
            == (titulo.trim(), autor.trim(), assunto.trim(), palavras.trim()) { return Ok(false); }
        let doc = &mut self.documento;
        let id = match doc.trailer.get(b"Info") {
            Ok(Object::Reference(id)) if doc.get_dictionary(*id).is_ok() => *id,
            Ok(Object::Dictionary(d)) => { let d = d.clone(); doc.add_object(d) }
            _ => doc.add_object(Dictionary::new()),
        };
        doc.trailer.set("Info", id);
        let agora = crate::anotacoes::data_pdf();
        let info = doc.get_dictionary_mut(id).map_err(|e| e.to_string())?;
        for (chave, valor) in [("Title", titulo), ("Author", autor), ("Subject", assunto), ("Keywords", palavras)] {
            let v = valor.trim();
            if v.is_empty() { info.remove(chave.as_bytes()); } else { info.set(chave, objeto_texto(v)); }
        }
        info.set("ModDate", Object::string_literal(agora));
        self.modificado = true;
        Ok(true)
    }
}

#[cfg(test)]
mod testes {
    use crate::objetos::testes::pdf_com;

    #[test]
    fn le_e_grava_as_propriedades_com_acento() {
        let mut pdf = pdf_com("BT ET");
        let p = pdf.propriedades();
        assert_eq!((p.paginas, p.titulo.as_str()), (1, ""));
        assert!(pdf.definir_propriedades(" Relatório de março ", "Ana", "", "vendas, 2026").unwrap());
        assert!(!pdf.definir_propriedades("Relatório de março", "Ana", "", "vendas, 2026").unwrap(), "igual não muda");
        let volta = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap().propriedades();
        assert_eq!((volta.titulo.as_str(), volta.autor.as_str(), volta.assunto.as_str(), volta.palavras.as_str()),
            ("Relatório de março", "Ana", "", "vendas, 2026"));
        assert!(!volta.modificado.is_empty());
        pdf.definir_propriedades("", "Ana", "", "").unwrap();
        assert_eq!(pdf.propriedades().titulo, "", "vazio tira");
    }

    #[test]
    fn le_o_xmp_em_elemento_e_em_atributo() {
        let x = r#"<rdf:Description xmp:CreatorTool="Writer &amp; Cia" pdfaid:part='2'><pdfaid:conformance>B</pdfaid:conformance>
            <dc:title><rdf:Alt><rdf:li xml:lang="x-default">Relatório</rdf:li></rdf:Alt></dc:title>
            <dc:creator><rdf:Seq><rdf:li>Ana</rdf:li><rdf:li>Bia</rdf:li></rdf:Seq></dc:creator><dc:description/></rdf:Description>"#;
        assert_eq!(super::campos_xmp(x), vec![("Título", "Relatório".into()), ("Autor", "Ana Bia".into()),
            ("Aplicativo", "Writer & Cia".into()), ("PDF/A", "2B".into())]);
        let mut pdf = pdf_com("BT ET");
        assert!(pdf.propriedades().xmp.is_empty());
        let m = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Type" => "Metadata" }, x.as_bytes().to_vec()));
        pdf.documento.catalog_mut().unwrap().set("Metadata", m);
        assert_eq!(pdf.propriedades().xmp.len(), 4);
    }

    #[test]
    fn data_do_pdf_fica_legivel() {
        let brasil = chrono::FixedOffset::west_opt(3 * 3600).unwrap();
        let em = |d: &str| super::data_no_fuso(d, &brasil).unwrap();
        assert_eq!(em("D:20261108183000-03'00'"), "08/11/2026 18:30");
        // Outro fuso: a hora é a do computador, e o dia pode mudar.
        assert_eq!(em("D:20261020003000Z"), "19/10/2026 21:30");
        assert_eq!(em("D:20261020003000Z00'00'"), "19/10/2026 21:30");
        assert_eq!(em("D:20261020003000+05'30'"), "19/10/2026 16:00");
        // Sem fuso, ou com lixo no lugar dele, vale o que está escrito.
        assert_eq!(em("D:20261020003000"), "20/10/2026 00:30");
        assert_eq!(em("D:202610200030+é"), "20/10/2026 00:30");
        assert_eq!(em("D:20261399996100Z"), "99/13/2026 99:61");
        assert_eq!(super::data_legivel("D:20260102"), "02/01/2026");
        assert_eq!(super::data_legivel("lixo"), "");
    }
}
