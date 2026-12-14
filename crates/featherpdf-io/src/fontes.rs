//! Embutir as fontes que ficaram de fora do PDF: acha a mesma no sistema (Arial, Times…) ou,
//! sem ela, uma de medidas parecidas (Liberation, DejaVu), e grava pelo
//! `DocumentoPdf::embutir_fonte`.
//! shortcut: embute a fonte inteira (sem subconjunto dos glifos usados); uma família comum soma ~0,5 MB.

use featherpdf_core::{caractere_win_ansi, DocumentoPdf, FonteNova};

/// Família, negrito e itálico pelo /BaseFont ("ABCDEF+Arial,BoldItalic", "TimesNewRomanPS-BoldMT").
pub(crate) fn ler_nome(base: &str) -> (String, bool, bool) {
    let base = base.split_once('+').filter(|(p, _)| p.len() == 6).map_or(base, |(_, n)| n);
    let (familia, estilo) = base.split_once([',', '-']).unwrap_or((base, ""));
    let estilo = estilo.to_lowercase();
    let negrito = ["bold", "black", "heavy", "semibold"].iter().any(|s| estilo.contains(s));
    let italico = estilo.contains("italic") || estilo.contains("oblique");
    let familia = familia.trim_end_matches("MT").trim_end_matches("PS");
    // "TimesNewRoman" → "Times New Roman": o sistema guarda a família com espaços.
    let mut f = String::new();
    for (i, c) in familia.chars().enumerate() {
        if i > 0 && c.is_uppercase() && !f.ends_with(' ') { f.push(' '); }
        f.push(c);
    }
    (f, negrito, italico)
}

/// Para a caixa de edição na tela: as famílias a tentar (a do /BaseFont, depois as de mesmas medidas), negrito e itálico.
pub fn familias_parecidas(base: &str) -> (Vec<String>, bool, bool) {
    let (familia, negrito, italico) = ler_nome(base);
    (candidatas(&familia), negrito, italico)
}

/// Famílias a tentar, a primeira é a própria; depois as de mesmas medidas.
fn candidatas(familia: &str) -> Vec<String> {
    let f = familia.to_lowercase();
    let parecidas: &[&str] = if f.starts_with("times") { &["Times New Roman", "Liberation Serif", "Tinos", "DejaVu Serif"] }
        else if f.starts_with("courier") { &["Courier New", "Liberation Mono", "Cousine", "DejaVu Sans Mono"] }
        else if f.starts_with("helvetica") || f.starts_with("arial") { &["Arial", "Liberation Sans", "Arimo", "DejaVu Sans"] }
        else if f.starts_with("calibri") { &["Carlito", "Liberation Sans", "DejaVu Sans"] }
        else if f.starts_with("cambria") { &["Caladea", "Liberation Serif", "DejaVu Serif"] }
        else { &["Liberation Sans", "DejaVu Sans"] };
    std::iter::once(familia.to_string()).chain(parecidas.iter().map(|s| s.to_string())).collect()
}

/// A verificação de PDF/A barra por fonte não embutida (só aí vale embutir as do computador: uma fonte sem uso
/// não barra, e embuti-la só pesa o arquivo).
pub fn pdfa_falta_fonte(itens: &[featherpdf_core::ItemPdfa]) -> bool {
    itens.iter().any(|i| i.regra == "Todas as fontes embutidas" && i.situacao == featherpdf_core::SituacaoPdfa::Impede)
}

/// Embute cada fonte de fora que achar. Devolve (original, a que entrou) de cada uma e as que
/// não acharam nenhuma.
pub fn embutir_fontes_do_sistema(pdf: &mut DocumentoPdf) -> Result<(Vec<(String, String)>, Vec<String>), String> {
    let db = banco();
    let (mut feitas, mut faltaram) = (Vec::new(), Vec::new());
    for (id, base) in pdf.fontes_sem_embutir() {
        let (familia, negrito, italico) = ler_nome(&base);
        let nova = candidatas(&familia).iter().find_map(|f| achar(db, f, negrito, italico));
        match nova {
            Some(f) => {
                feitas.push((base, f.nome_ps.clone()));
                pdf.embutir_fonte(id, f)?;
            }
            None => faltaram.push(base),
        }
    }
    Ok((feitas, faltaram))
}

/// Varre as fontes do sistema uma vez só: o fluxo em lote e a troca de fonte chamam a cada vez.
fn banco() -> &'static fontdb::Database {
    static FONTES: std::sync::OnceLock<fontdb::Database> = std::sync::OnceLock::new();
    FONTES.get_or_init(|| { let mut db = fontdb::Database::new(); db.load_system_fonts(); db })
}

fn achar(db: &fontdb::Database, familia: &str, negrito: bool, italico: bool) -> Option<FonteNova> {
    let consulta = fontdb::Query {
        families: &[fontdb::Family::Name(familia)],
        weight: if negrito { fontdb::Weight::BOLD } else { fontdb::Weight::NORMAL },
        style: if italico { fontdb::Style::Italic } else { fontdb::Style::Normal },
        stretch: fontdb::Stretch::Normal,
    };
    let face = db.query(&consulta)?;
    db.with_face_data(face, |dados, indice| medir(dados, indice)).flatten()
}

/// Uma fonte do computador que tem todas as letras de `texto` (para o texto novo com →, ≥, grego…
/// que a Helvetica não tem): primeiro as famílias comuns, depois qualquer TrueType instalada.
pub fn fonte_que_tem(texto: &str, negrito: bool, italico: bool) -> Option<featherpdf_core::FonteUnicode> {
    let letras: Vec<char> = { let mut v: Vec<char> = texto.chars().filter(|c| *c != '\n').collect(); v.sort_unstable(); v.dedup(); v };
    let db = banco();
    let ler = |face: fontdb::ID| db.with_face_data(face, |dados, indice| unicode(dados, indice, &letras)).flatten();
    let comuns = ["Liberation Sans", "DejaVu Sans", "Noto Sans", "Arial", "Segoe UI", "Arimo", "FreeSans"];
    comuns.iter().find_map(|f| {
        let consulta = fontdb::Query {
            families: &[fontdb::Family::Name(f)],
            weight: if negrito { fontdb::Weight::BOLD } else { fontdb::Weight::NORMAL },
            style: if italico { fontdb::Style::Italic } else { fontdb::Style::Normal },
            stretch: fontdb::Stretch::Normal,
        };
        ler(db.query(&consulta)?)
    // Qualquer outra, com o mesmo estilo (sem isso uma itálica entrava num texto normal).
    }).or_else(|| db.faces().filter(|f| (f.style != fontdb::Style::Normal) == italico && (f.weight.0 >= 600) == negrito).find_map(|f| ler(f.id)))
}

/// Edição de uma linha que nem a fonte dela nem a Helvetica conseguem escrever (→, ≥, grego…): a linha sai
/// e o texto novo entra com uma fonte do computador que tem todas, no mesmo canto e tamanho. Devolve o nome
/// da fonte. `cor` é a da linha (a tela a lê do desenho). shortcut: o espaçamento de letras original não é
/// lido; ler o `Tc`/`Tz` da linha se alguém reclamar.
pub fn reescrever_com_fonte_do_sistema(pdf: &mut featherpdf_core::DocumentoPdf, pagina: u32, objeto: usize, novo: &str, cor: [f32; 3]) -> Result<String, String> {
    let lista = pdf.objetos(pagina)?;
    let o = lista.get(objeto).ok_or("Linha não encontrada.")?;
    let featherpdf_core::TipoObjeto::Texto { fonte, .. } = &o.tipo else { return Err("Não é texto.".into()) };
    let (negrito, italico) = { let (_, b, i) = ler_nome(fonte); (b, i) };
    let f = fonte_que_tem(novo, negrito, italico).ok_or("Nenhuma fonte do computador tem todas essas letras.")?;
    // O canto de cima à esquerda como a página aparece (com /Rotate), que é o ponto do texto novo.
    // O tamanho de verdade é a altura da caixa (1 em, já com o Tm/cm da linha): o do Tf pode ser 1 com
    // "12 0 0 12 Tm" (Quartz e outros). O topo da caixa fica 0,78 em acima da linha de base; o texto novo
    // põe o ponto no topo da fonte nova (ascent), então ele sobe ou desce para a base ficar no mesmo lugar.
    let [x0, y0, x1, y1] = o.caixa;
    let (_, giro) = pdf.geometria(pagina)?;
    // O texto novo sai de pé na página como ela aparece: linha escrita girada (carimbo, eixo de gráfico) ficaria deitada.
    if let Some(angulo) = pdf.direcao_da_linha(pagina, objeto)? {
        let desvio = (angulo - giro as f32).rem_euclid(360.0);
        if desvio.min(360.0 - desvio) > 10.0 {
            return Err("Essa linha está girada e a letra nova só entra com uma fonte do computador, que a deixaria deitada. Escreva sem essa letra.".into());
        }
    }
    let tamanho = if matches!(giro, 90 | 270) { x1 - x0 } else { y1 - y0 };
    let d = (f.ascent / 1000.0 - 0.78) * tamanho;
    let (x, y) = match giro { 90 => (x0 - d, y0), 180 => (x1, y0 - d), 270 => (x1 + d, y1), _ => (x0, y1 + d) };
    pdf.excluir_objetos(pagina, &[objeto])?;
    pdf.inserir_texto_unicode(pagina, x, y, novo, tamanho, false, cor, &f)?;
    Ok(f.nome_ps)
}

/// As medidas e, de cada letra, o glifo e a largura; `None` se faltar alguma ou não for TrueType (glyf).
fn unicode(dados: &[u8], indice: u32, letras: &[char]) -> Option<featherpdf_core::FonteUnicode> {
    if indice != 0 || dados.starts_with(b"ttcf") { return None; }
    let face = ttf_parser::Face::parse(dados, 0).ok()?;
    face.tables().glyf?;
    let k = 1000.0 / face.units_per_em() as f32;
    let glifos = letras.iter().map(|&c| {
        let g = face.glyph_index(c)?;
        Some((c, g.0, face.glyph_hor_advance(g)? as f32 * k))
    }).collect::<Option<Vec<_>>>()?;
    let nome_ps = face.names().into_iter().filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME).find_map(|n| n.to_string())?;
    let r = face.global_bounding_box();
    Some(featherpdf_core::FonteUnicode {
        nome_ps: nome_ps.replace(' ', ""), programa: dados.to_vec(),
        ascent: face.ascender() as f32 * k, descent: face.descender() as f32 * k,
        caixa: [r.x_min as f32 * k, r.y_min as f32 * k, r.x_max as f32 * k, r.y_max as f32 * k], glifos,
    })
}

/// Famílias do sistema que dá para embutir (TrueType ou OpenType CFF de arquivo próprio), em ordem.
/// A `.ttf` entra pelo nome do arquivo; a `.otf` é lida (CFF2 variável, CFF por CID ou com nomes de glifo fora do padrão não entram).
pub fn familias_do_sistema() -> &'static [String] {
    static FAMILIAS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    FAMILIAS.get_or_init(|| {
    let db = banco();
    let extensao = |f: &fontdb::FaceInfo, e: &str| matches!(&f.source, fontdb::Source::File(c) if c.extension().is_some_and(|x| x.eq_ignore_ascii_case(e)));
    let mut v: Vec<String> = db.faces()
        .filter(|f| f.index == 0 && (extensao(f, "ttf") || extensao(f, "otf") && db.with_face_data(f.id, |d, i| medir(d, i).is_some()) == Some(true)))
        .filter_map(|f| f.families.first().map(|(n, _)| n.clone())).collect();
    v.sort_by_key(|n| n.to_lowercase());
    v.dedup();
    v
    })
}

/// Troca a fonte das linhas de texto `objetos` da página. Sem `familia`, cada linha fica na família
/// que já tinha; `alternar_negrito`/`alternar_italico` invertem o que cada linha tem. Devolve quantas mudaram.
pub fn trocar_fonte_texto(pdf: &mut DocumentoPdf, pagina: u32, objetos: &[usize], familia: Option<&str>, alternar_negrito: bool, alternar_italico: bool) -> Result<usize, String> {
    let lista = pdf.objetos(pagina)?;
    let mut n = 0;
    // Do último para o primeiro: duas peças da mesma linha com a fonte nova viram um objeto só, e os
    // índices depois delas andariam (a linha seguinte mudaria no lugar da escolhida).
    let mut objetos = objetos.to_vec();
    objetos.sort_unstable();
    for &i in objetos.iter().rev() {
        let Some(featherpdf_core::TipoObjeto::Texto { fonte, .. }) = lista.get(i).map(|o| &o.tipo) else { continue };
        let (antes, b, it) = ler_nome(fonte);
        let (negrito, italico) = (b != alternar_negrito, it != alternar_italico);
        let fam = familia.map_or(antes, str::to_string);
        let nova = candidatas(&fam).iter().find_map(|f| achar(banco(), f, negrito, italico))
            .ok_or_else(|| format!("Não achei a fonte {fam} neste computador."))?;
        pdf.trocar_fonte_texto(pagina, i, nova)?;
        n += 1;
    }
    Ok(n)
}

/// Depois de uma edição que caiu na Helvetica (letra fora do subconjunto embutido): a linha
/// `objeto` volta à família e ao estilo de `fonte_original`, com a fonte do computador embutida
/// inteira. Devolve o nome da fonte que entrou; `Err` se não há nada parecido instalado.
pub fn voltar_a_familia(pdf: &mut DocumentoPdf, pagina: u32, objeto: usize, fonte_original: &str) -> Result<String, String> {
    let (familia, negrito, italico) = ler_nome(fonte_original);
    let nova = candidatas(&familia).iter().find_map(|f| achar(banco(), f, negrito, italico))
        .ok_or_else(|| format!("Não achei a fonte {familia} neste computador."))?;
    let nome = nova.nome_ps.clone();
    pdf.trocar_fonte_texto(pagina, objeto, nova)?;
    Ok(nome)
}

/// A tabela `CFF ` de uma OpenType de arquivo próprio, se as letras forem achadas pelo nome do glifo
/// (é como o `FontFile3 /Type1C` com WinAnsi as acha). CFF2 (variável) e CFF por CID (chinês, japonês) não servem.
fn programa_cff(dados: &[u8], indice: u32) -> Option<Vec<u8>> {
    if indice != 0 || dados.starts_with(b"ttcf") { return None; }
    let face = ttf_parser::Face::parse(dados, 0).ok()?;
    face.tables().cff?;
    // O leitor acha cada código WinAnsi pelo nome padrão ("ccedilla"): fonte com "uni00E7" desenharia os acentos em branco.
    for (c, nome) in [('A', "A"), ('ç', "ccedilla"), ('ã', "atilde"), ('é', "eacute")] {
        if face.glyph_index(c).and_then(|g| face.glyph_name(g)) != Some(nome) { return None; }
    }
    face.raw_face().table(ttf_parser::Tag::from_bytes(b"CFF ")).map(<[u8]>::to_vec)
}

/// Lê o programa e as medidas. TrueType (contorno `glyf`, vai inteiro no `FontFile2`) ou OpenType CFF
/// (só a tabela `CFF `, no `FontFile3`), de arquivo com uma fonte só.
fn medir(dados: &[u8], indice: u32) -> Option<FonteNova> {
    if indice != 0 || dados.starts_with(b"ttcf") { return None; }
    let face = ttf_parser::Face::parse(dados, 0).ok()?;
    let programa = if face.tables().glyf.is_some() { dados.to_vec() } else { programa_cff(dados, indice)? };
    let em = face.units_per_em() as f32;
    let k = 1000.0 / em;
    let largura = |c: char| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(0.0, |a| a as f32 * k);
    let larguras = (32u8..=255).map(|b| caractere_win_ansi(b).map_or(0.0, largura)).collect();
    let nome_ps = face.names().into_iter().filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME).find_map(|n| n.to_string())?;
    let r = face.global_bounding_box();
    Some(FonteNova {
        nome_ps: nome_ps.replace(' ', ""),
        programa,
        larguras,
        ascent: face.ascender() as f32 * k,
        descent: face.descender() as f32 * k,
        cap: face.capital_height().map_or(face.ascender() as f32 * 0.7, f32::from) * k,
        caixa: [r.x_min as f32 * k, r.y_min as f32 * k, r.x_max as f32 * k, r.y_max as f32 * k],
        italico: face.italic_angle().unwrap_or(0.0),
        fixa: face.is_monospaced(),
        serifa: nome_ps.to_lowercase().contains("serif") && !nome_ps.to_lowercase().contains("sans") || nome_ps.starts_with("Times"),
    })
}

#[cfg(test)]
mod testes {
    use super::ler_nome;

    #[test]
    fn lista_em_fonte_de_dois_bytes_vira_lista_nas_tags() {
        let linhas = ["Itens do pedido →", "• primeiro item", "• segundo item", "1. terceiro item"];
        let Some(fonte) = super::fonte_que_tem(&linhas.concat(), false, false) else { return }; // máquina sem fonte com →
        let mut pdf = crate::criar_a4().unwrap();
        for (i, l) in linhas.iter().enumerate() { pdf.inserir_texto_unicode(1, 72.0, 700.0 - 20.0 * i as f32, l, 11.0, false, [0.0; 3], &fonte).unwrap(); }
        let t = pdf.criar_tags().unwrap();
        assert_eq!((t.itens, t.paragrafos), (3, 1), "{t:?}");
    }

    #[test]
    fn texto_com_letras_fora_da_helvetica() {
        let texto = "Seta → ≥ α ✓ €";
        let Some(fonte) = super::fonte_que_tem(texto, false, false) else { return }; // máquina sem fonte com essas letras
        let mut pdf = crate::criar_a4().unwrap();
        assert!(pdf.inserir_texto_estilo(1, 72.0, 700.0, texto, 14.0, (false, false, false), [0.0; 3]).is_err(), "a Helvetica recusa");
        pdf.inserir_texto_unicode(1, 72.0, 700.0, texto, 14.0, true, [0.0; 3], &fonte).unwrap();
        let bytes = pdf.serializar().unwrap();
        let pdf = featherpdf_core::DocumentoPdf::de_bytes(&bytes, None).unwrap();
        let lido: String = pdf.objetos(1).unwrap().iter().filter_map(|o| match &o.tipo { featherpdf_core::TipoObjeto::Texto { texto, .. } => Some(texto.clone()), _ => None }).collect();
        assert_eq!(lido.trim(), texto, "o /ToUnicode devolve as letras");
        crate::Visualizador::novo(bytes.clone()).unwrap().desenhar(1, 0.5).unwrap();
        // Segundo texto na mesma fonte: o programa não entra de novo.
        let mut pdf = pdf;
        let outra = super::fonte_que_tem("α → β ✓", false, false).unwrap();
        assert_eq!(outra.nome_ps, fonte.nome_ps);
        pdf.inserir_texto_unicode(1, 72.0, 600.0, "α → β ✓", 14.0, false, [0.0; 3], &outra).unwrap();
        let depois = pdf.serializar().unwrap();
        assert!(depois.len() < bytes.len() + 20_000, "{} → {}", bytes.len(), depois.len());
    }

    /// PDF de uma página A4 com `conteudo` e /F1 Helvetica, escrito à mão (com o xref certo).
    fn pdf_cru(conteudo: &str) -> Vec<u8> {
        let objs = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
            format!("<< /Length {} >>\nstream\n{conteudo}\nendstream", conteudo.len() + 1),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
        ];
        let mut b = b"%PDF-1.4\n".to_vec();
        let mut pos = Vec::new();
        for (i, o) in objs.iter().enumerate() { pos.push(b.len()); b.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes()); }
        let xref = b.len();
        b.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
        for p in pos { b.extend(format!("{p:010} 00000 n \n").bytes()); }
        b.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).bytes());
        b
    }

    #[test]
    fn editar_linha_com_letras_fora_da_fonte() {
        let Some(fonte) = super::fonte_que_tem("Seta → 5", false, false) else { return };
        let mut pdf = crate::criar_a4().unwrap();
        pdf.inserir_texto_unicode(1, 72.0, 750.0, "Seta → 5", 16.0, false, [0.0; 3], &fonte).unwrap();
        let texto = |pdf: &featherpdf_core::DocumentoPdf| pdf.objetos(1).unwrap().into_iter().filter_map(|o| match o.tipo { featherpdf_core::TipoObjeto::Texto { texto, .. } => Some((texto, o.caixa)), _ => None }).collect::<Vec<_>>();
        let antes = texto(&pdf);
        assert!(pdf.editar_texto(1, 0, "Seta → 6").is_err(), "o núcleo sozinho não escreve a seta");
        // Linha com "1 Tf" e a escala no Tm (Quartz): o texto refeito sai com 12 pt, não 1, na mesma base.
        let mut quartz = featherpdf_core::DocumentoPdf::de_bytes(&pdf_cru("BT /F1 1 Tf 12 0 0 12 72 700 Tm (Seta 5) Tj ET"), None).unwrap();
        let antes_q = quartz.objetos(1).unwrap()[0].caixa;
        super::reescrever_com_fonte_do_sistema(&mut quartz, 1, 0, "Seta → 5", [0.0; 3]).unwrap();
        let depois_q = quartz.objetos(1).unwrap()[0].clone();
        assert!(matches!(depois_q.tipo, featherpdf_core::TipoObjeto::Texto { tamanho, .. } if (tamanho - 12.0).abs() < 0.1), "{:?}", depois_q.tipo);
        // A base fica no lugar: a caixa (1 em, topo a 0,78 em da base) começa onde começava.
        assert!((depois_q.caixa[1] - antes_q[1]).abs() < 0.3, "{antes_q:?} → {:?}", depois_q.caixa);
        // Linha girada 90° (eixo de gráfico): recusa em vez de deitar; a linha fica como estava.
        let mut girada = featherpdf_core::DocumentoPdf::de_bytes(&pdf_cru("BT /F1 12 Tf 0 1 -1 0 300 300 Tm (Seta 5) Tj ET"), None).unwrap();
        assert!(girada.direcao_da_linha(1, 0).unwrap().is_some_and(|a| (a - 90.0).abs() < 1.0));
        assert!(super::reescrever_com_fonte_do_sistema(&mut girada, 1, 0, "Seta → 5", [0.0; 3]).is_err());
        assert_eq!(girada.objetos(1).unwrap().len(), 1);
        assert!(quartz.direcao_da_linha(1, 0).unwrap().is_some_and(|a| a.min(360.0 - a) < 1.0));
        super::reescrever_com_fonte_do_sistema(&mut pdf, 1, 0, "Seta → 6 ✓", [0.0; 3]).unwrap();
        let depois = texto(&pdf);
        assert_eq!(depois.len(), 1);
        assert_eq!(depois[0].0.trim(), "Seta → 6 ✓");
        assert!((depois[0].1[0] - antes[0].1[0]).abs() < 1.0 && (depois[0].1[3] - antes[0].1[3]).abs() < 3.0, "{:?} → {:?}", antes[0].1, depois[0].1);
    }

    #[test]
    fn nome_da_fonte_vira_familia_e_estilo() {
        assert_eq!(ler_nome("ABCDEF+Arial,BoldItalic"), ("Arial".into(), true, true));
        assert_eq!(ler_nome("TimesNewRomanPS-BoldMT"), ("Times New Roman".into(), true, false));
        assert_eq!(ler_nome("Helvetica"), ("Helvetica".into(), false, false));
        assert_eq!(ler_nome("Courier-Oblique"), ("Courier".into(), false, true));
    }

    #[test]
    fn negrito_troca_a_fonte_da_linha_pela_do_sistema() {
        let mut pdf = crate::criar_a4().unwrap();
        pdf.inserir_texto(1, 72.0, 700.0, "Texto comum", 12.0, false, [0.0; 3]).unwrap();
        if super::familias_do_sistema().is_empty() { eprintln!("sem fontes TrueType neste sistema"); return; }
        let i = pdf.objetos(1).unwrap().iter().position(|o| matches!(o.tipo, featherpdf_core::TipoObjeto::Texto { .. })).unwrap();
        match super::trocar_fonte_texto(&mut pdf, 1, &[i], None, true, false) {
            Ok(n) => assert_eq!(n, 1),
            Err(e) => { eprintln!("sem Helvetica parecida em negrito: {e}"); return; }
        }
        let fonte = pdf.objetos(1).unwrap().into_iter().find_map(|o| match o.tipo { featherpdf_core::TipoObjeto::Texto { fonte, texto, .. } => Some((fonte, texto)), _ => None }).unwrap();
        assert!(fonte.0.contains("Bold") && fonte.1 == "Texto comum", "{fonte:?}");
    }

    #[test]
    fn familia_opentype_cff_desenha_e_mantem_o_texto() {
        // A primeira família da lista que só existe em .otf (CFF); máquina sem nenhuma, o teste não tem o que ver.
        let db = super::banco();
        let Some(familia) = super::familias_do_sistema().iter().find(|f| super::achar(db, f, false, false).is_some_and(|n| n.programa.first() == Some(&1))) else {
            eprintln!("sem OpenType CFF neste sistema"); return;
        };
        let mut pdf = crate::criar_a4().unwrap();
        pdf.inserir_texto(1, 72.0, 700.0, "Texto comum", 12.0, false, [0.0; 3]).unwrap();
        let i = pdf.objetos(1).unwrap().iter().position(|o| matches!(o.tipo, featherpdf_core::TipoObjeto::Texto { .. })).unwrap();
        assert_eq!(super::trocar_fonte_texto(&mut pdf, 1, &[i], Some(familia), false, false).unwrap(), 1);
        let bytes = pdf.serializar().unwrap();
        if let Some(c) = std::env::var_os("FEATHERPDF_OTF_SAIDA") { std::fs::write(c, &bytes).unwrap(); eprintln!("{familia}"); }
        let relido = featherpdf_core::DocumentoPdf::de_bytes(&bytes, None).unwrap();
        let texto: String = relido.objetos(1).unwrap().into_iter().filter_map(|o| match o.tipo { featherpdf_core::TipoObjeto::Texto { texto, .. } => Some(texto), _ => None }).collect();
        assert_eq!(texto.trim(), "Texto comum", "{familia}");
        // Com a fonte certa há tinta na página (letra não achada pelo nome sairia em branco).
        let img = crate::Visualizador::novo(bytes).unwrap().desenhar(1, 1.0).unwrap();
        assert!(img.rgba.chunks(4).any(|p| p[0] < 128), "{familia} não desenhou");
    }

    #[test]
    fn edicao_que_cai_na_helvetica_volta_para_a_familia() {
        let mut pdf = crate::criar_a4().unwrap();
        pdf.inserir_texto(1, 72.0, 700.0, "Texto comum", 12.0, true, [0.0; 3]).unwrap();
        let i = pdf.objetos(1).unwrap().iter().position(|o| matches!(o.tipo, featherpdf_core::TipoObjeto::Texto { .. })).unwrap();
        match super::voltar_a_familia(&mut pdf, 1, i, "ABCDEF+Arial,Bold") {
            Ok(nome) => assert!(nome.contains("Bold"), "{nome}"),
            Err(e) => { eprintln!("sem Arial parecida neste sistema: {e}"); return; }
        }
        let (fonte, texto) = pdf.objetos(1).unwrap().into_iter().find_map(|o| match o.tipo { featherpdf_core::TipoObjeto::Texto { fonte, texto, .. } => Some((fonte, texto)), _ => None }).unwrap();
        assert!(fonte.contains("Bold") && texto == "Texto comum", "{fonte} {texto}");
    }

    #[test]
    fn helvetica_do_texto_inserido_entra_no_arquivo() {
        let mut pdf = crate::criar_a4().unwrap();
        pdf.inserir_texto(1, 72.0, 700.0, "Olá, fonte embutida", 12.0, false, [0.0; 3]).unwrap();
        let (feitas, faltaram) = super::embutir_fontes_do_sistema(&mut pdf).unwrap();
        if feitas.is_empty() { eprintln!("sem fonte parecida neste sistema: {faltaram:?}"); return; }
        assert!(pdf.fontes_sem_embutir().is_empty());
        let bytes = pdf.serializar().unwrap();
        assert!(crate::Visualizador::novo(bytes).unwrap().desenhar(1, 0.5).is_ok());
    }
}
