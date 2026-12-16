//! Inserir na página: texto (Helvetica), desenho vetorial (forma, ícone), imagem e link.
//! Tudo entra num fluxo novo no fim do conteúdo, depois de um `q…Q` em volta
//! do que já existia, sem reescrever a página. Forma e ícone viram Form
//! XObject e a imagem vira Image XObject: a ferramenta Editar os acha como
//! objetos (mover, apagar). O texto vira uma linha BT…ET, editável como as
//! outras. A caixa é dada no espaço da página; numa página com /Rotate o
//! objeto é desenhado em pé na tela.

use feather_draw::{largura_texto, Caminho, Comando, FontePdf, Ponto};
use lopdf::{dictionary, Dictionary, Object, ObjectId, Stream};

use super::DocumentoPdf;

#[derive(Debug, Clone)]
pub enum ImagemNova {
    /// O JPEG entra como está (DCTDecode), sem decodificar e recomprimir.
    Jpeg { bytes: Vec<u8>, largura: u32, altura: u32, cinza: bool },
    Pixels { largura: u32, altura: u32, rgb: Vec<u8>, alfa: Option<Vec<u8>> },
}

/// Para onde um link leva: um endereço (site, e-mail), uma página deste PDF ou uma página de outro
/// PDF (`/GoToR`; o caminho como está no link, em geral relativo à pasta deste PDF, com "/"), por
/// número ou pelo nome de um destino de lá.
#[derive(Debug, Clone, PartialEq)]
pub enum Destino { Endereco(String), Pagina(u32), Arquivo(String, u32), ArquivoNomeado(String, String) }

/// Desenho vetorial (forma do catálogo, ícone) na caixa 0..l × 0..a com y para
/// baixo, como o `feather-shapes` entrega: regiões preenchidas e traços soltos.
#[derive(Debug, Clone)]
pub struct DesenhoNovo {
    pub preenchida: Caminho,
    pub tracos: Caminho,
    /// RGB de 0 a 1.
    pub preenchimento: Option<[f32; 3]>,
    pub contorno: Option<[f32; 3]>,
    /// Espessura do contorno em pontos.
    pub espessura: f32,
}

/// WinAnsi de 0x80 a 0x9F (o resto coincide com o Latin-1).
const WIN_ANSI: [(char, u8); 27] = [
    ('€', 0x80), ('‚', 0x82), ('ƒ', 0x83), ('„', 0x84), ('…', 0x85), ('†', 0x86), ('‡', 0x87),
    ('ˆ', 0x88), ('‰', 0x89), ('Š', 0x8A), ('‹', 0x8B), ('Œ', 0x8C), ('Ž', 0x8E), ('‘', 0x91),
    ('’', 0x92), ('“', 0x93), ('”', 0x94), ('•', 0x95), ('–', 0x96), ('—', 0x97), ('˜', 0x98),
    ('™', 0x99), ('š', 0x9A), ('›', 0x9B), ('œ', 0x9C), ('ž', 0x9E), ('Ÿ', 0x9F),
];

pub(crate) fn win_ansi(c: char) -> Option<u8> {
    match c as u32 {
        0x20..=0x7E | 0xA0..=0xFF => Some(c as u8),
        _ => WIN_ANSI.iter().find(|(k, _)| *k == c).map(|(_, b)| *b),
    }
}

/// Fonte do computador para o texto novo com letras fora da Helvetica: o programa TrueType inteiro,
/// as medidas em milésimos do em e, de cada letra do texto, `(letra, glifo, largura)`.
#[derive(Debug, Clone)]
pub struct FonteUnicode { pub nome_ps: String, pub programa: Vec<u8>, pub ascent: f32, pub descent: f32, pub caixa: [f32; 4], pub glifos: Vec<(char, u16, f32)> }

pub fn de_win_ansi(b: u8) -> Option<char> {
    match b {
        0x20..=0x7E | 0xA0..=0xFF => Some(b as char),
        _ => WIN_ANSI.iter().find(|(_, k)| *k == b).map(|(c, _)| *c),
    }
}

/// Matriz que leva a caixa "em pé na tela" (0..l × 0..a, y para cima) para a
/// página com o giro dado; devolve a matriz e o tamanho l × a.
pub(crate) fn em_pe(caixa: [f32; 4], giro: i64) -> ([f32; 6], f32, f32) {
    let [x0, y0, x1, y1] = caixa;
    let (w, h) = (x1 - x0, y1 - y0);
    match giro {
        90 => ([0.0, 1.0, -1.0, 0.0, x1, y0], h, w),
        180 => ([-1.0, 0.0, 0.0, -1.0, x1, y1], w, h),
        270 => ([0.0, -1.0, 1.0, 0.0, x0, y1], h, w),
        _ => ([1.0, 0.0, 0.0, 1.0, x0, y0], w, h),
    }
}

pub(crate) fn cm(m: [f32; 6]) -> String {
    format!("{:.4} {:.4} {:.4} {:.4} {:.3} {:.3} cm", m[0], m[1], m[2], m[3], m[4], m[5])
}

pub(crate) fn cor(c: [f32; 3]) -> String {
    format!("{:.3} {:.3} {:.3}", c[0], c[1], c[2])
}

/// Caminho do `feather-draw` em operadores de caminho do PDF.
fn caminho_pdf(c: &Caminho) -> String {
    let mut s = String::new();
    let mut atual = Ponto { x: 0.0, y: 0.0 };
    for cmd in &c.comandos {
        match *cmd {
            Comando::Mover(p) => { s += &format!("{:.3} {:.3} m\n", p.x, p.y); atual = p; }
            Comando::Linha(p) => { s += &format!("{:.3} {:.3} l\n", p.x, p.y); atual = p; }
            Comando::Quadratica { controle: q, fim } => {
                let c1 = (atual.x + 2.0 / 3.0 * (q.x - atual.x), atual.y + 2.0 / 3.0 * (q.y - atual.y));
                let c2 = (fim.x + 2.0 / 3.0 * (q.x - fim.x), fim.y + 2.0 / 3.0 * (q.y - fim.y));
                s += &format!("{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c\n", c1.0, c1.1, c2.0, c2.1, fim.x, fim.y);
                atual = fim;
            }
            Comando::Cubica { controle1: a, controle2: b, fim } => {
                s += &format!("{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c\n", a.x, a.y, b.x, b.y, fim.x, fim.y);
                atual = fim;
            }
            Comando::Fechar => s += "h\n",
        }
    }
    s
}

impl DocumentoPdf {
    /// Acrescenta `conteudo` no fim da página, com o que existia embrulhado em q…Q.
    pub(crate) fn acrescentar(&mut self, pagina: u32, conteudo: String, recursos: &[(&str, String, ObjectId)]) -> Result<(), String> {
        let id = self.id_pagina(pagina)?;
        let abre = self.fluxo("q\n".into());
        let fecha = self.fluxo(format!("Q\n{conteudo}\n"));
        self.envolver(id, abre, fecha)?;
        for (categoria, nome, alvo) in recursos { self.por_recurso(id, categoria, nome, *alvo)?; }
        self.modificado = true;
        Ok(())
    }

    /// Form XObject com `conteudo` desenhado em 0..l × 0..a, chamado com a matriz `m`.
    pub(crate) fn por_grupo(&mut self, pagina: u32, m: [f32; 6], l: f32, a: f32, conteudo: String) -> Result<(), String> {
        let grupo = self.documento.add_object(Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), l.into(), a.into()],
            "Resources" => dictionary! {},
        }, conteudo.into_bytes()));
        let nome = format!("FPg{}", grupo.0);
        self.acrescentar(pagina, format!("q {} /{nome} Do Q", cm(m)), &[("XObject", nome, grupo)])
    }

    /// Escreve uma linha em Helvetica com o canto de cima à esquerda (como
    /// aparece na tela) no ponto `(x, y)` da página. Letra fora do WinAnsi é
    /// recusada com o nome dela.
    pub fn inserir_texto(&mut self, pagina: u32, x: f32, y: f32, texto: &str, tamanho: f32, negrito: bool, c: [f32; 3])
        -> Result<(), String>
    {
        self.inserir_texto_estilo(pagina, x, y, texto, tamanho, (negrito, false, false), c)
    }

    /// Como `inserir_texto`, com `(negrito, itálico, sublinhado)`. O itálico é a Helvetica-Oblique
    /// (mesmas larguras); o sublinhado, um traço da largura da linha logo abaixo da base.
    pub fn inserir_texto_estilo(&mut self, pagina: u32, x: f32, y: f32, texto: &str, tamanho: f32,
        (negrito, italico, sublinhado): (bool, bool, bool), c: [f32; 3]) -> Result<(), String>
    {
        let texto = texto.trim_end();
        if texto.is_empty() { return Err("Texto vazio.".into()); }
        let faltam: String = texto.chars().filter(|&c| win_ansi(c).is_none())
            .collect::<std::collections::BTreeSet<char>>().into_iter().collect();
        if !faltam.is_empty() { return Err(format!("A Helvetica do PDF não tem: {faltam}")); }
        let (_, giro) = self.geometria(pagina)?;
        let (m, _, _) = em_pe([x, y, x, y], giro);
        let f = self.fonte_estilo(negrito, italico);
        let nome = format!("FPt{}", f.0);
        let hexa: String = texto.chars().filter_map(win_ansi).map(|b| format!("{b:02X}")).collect();
        let traco = if sublinhado {
            let largura = largura_texto(texto, if negrito { FontePdf::Negrito } else { FontePdf::Helvetica }, tamanho);
            format!(" 0 {:.3} {largura:.3} {:.3} re f", -0.87 * tamanho, 0.06 * tamanho)
        } else { String::new() };
        // O topo da letra fica no ponto; a linha de base, 0,75 em abaixo (ascendente da Helvetica).
        let conteudo = format!("q {} BT /{nome} {tamanho:.2} Tf {} rg 0 {:.3} Td {} Tj ET{traco} Q",
            cm([m[0], m[1], m[2], m[3], x, y]), cor(c), -0.75 * tamanho, format!("<{hexa}>"));
        self.acrescentar(pagina, conteudo, &[("Font", nome, f)])
    }

    /// Texto corrido (um `.txt`) a partir da página 1, que deve estar em branco: Helvetica 11,
    /// margem de 2 cm, quebra por palavra (palavra maior que a linha é partida), páginas novas do
    /// tamanho da primeira; tabulação vira 4 espaços e o form feed (`\x0c`) começa outra página.
    /// Uma fonte só para o documento todo. Devolve quantas letras fora do WinAnsi viraram "?".
    pub fn escrever_texto_corrido(&mut self, texto: &str) -> Result<usize, String> {
        const TAMANHO: f32 = 11.0;
        const ENTRELINHA: f32 = 14.5;
        const MARGEM: f32 = 56.7;
        let texto = texto.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "    ");
        if texto.trim().is_empty() { return Err("O arquivo de texto está vazio.".into()); }
        let (caixa, giro) = self.geometria(1)?;
        // shortcut: só página em pé (o A4 novo); página girada pediria trocar x e y.
        if giro != 0 { return Err("O texto corrido vai numa página sem giro.".into()); }
        let (largura, altura) = (caixa[2] - caixa[0], caixa[3] - caixa[1]);
        let util = largura - 2.0 * MARGEM;
        let por_pagina = (((altura - 2.0 * MARGEM) / ENTRELINHA).floor() as usize).max(1);
        let cabe = |t: &str| largura_texto(t, FontePdf::Helvetica, TAMANHO) <= util;
        // Páginas de linhas: `None` numa página marca o form feed.
        let mut paginas: Vec<Vec<String>> = vec![Vec::new()];
        let por = |linha: String, paginas: &mut Vec<Vec<String>>| {
            if paginas.last().is_some_and(|p| p.len() >= por_pagina) { paginas.push(Vec::new()); }
            paginas.last_mut().expect("sempre há uma").push(linha);
        };
        for (k, bloco) in texto.split('\x0c').enumerate() {
            if k > 0 { paginas.push(Vec::new()); }
            for paragrafo in bloco.split('\n') {
                let mut linha = String::new();
                // Linha que nasceu de uma quebra: o espaço antes da palavra seguinte não é recuo.
                let mut quebrou = false;
                // O primeiro pedaço começa a linha; os vazios do começo viram os espaços da indentação.
                for (j, palavra) in paragrafo.split(' ').enumerate() {
                    let tentativa = if j == 0 || (quebrou && linha.is_empty()) { palavra.to_string() } else { format!("{linha} {palavra}") };
                    if cabe(&tentativa) { linha = tentativa; continue; }
                    if !linha.is_empty() { por(std::mem::take(&mut linha), &mut paginas); quebrou = true; }
                    // Palavra sozinha maior que a linha: parte letra a letra.
                    for c in palavra.chars() {
                        linha.push(c);
                        if !cabe(&linha) { let ultima = linha.pop().expect("acabou de entrar"); por(std::mem::take(&mut linha), &mut paginas); linha.push(ultima); }
                    }
                }
                por(linha, &mut paginas);
            }
        }
        let f = self.fonte_com_larguras(false);
        let nome = format!("FPt{}", f.0);
        let mut faltas = 0;
        for (i, linhas) in paginas.iter().enumerate() {
            let n = i as u32 + 1;
            if n > 1 { self.inserir_em_branco(n)?; }
            let mut conteudo = String::new();
            for (j, linha) in linhas.iter().enumerate() {
                let linha = linha.trim_end();
                if linha.is_empty() { continue; }
                let hexa: String = linha.chars().map(|c| win_ansi(c).unwrap_or_else(|| { faltas += 1; b'?' })).map(|b| format!("{b:02X}")).collect();
                // y do PDF conta do pé da página: a primeira linha fica no alto.
                let (x, y) = (caixa[0] + MARGEM, caixa[3] - MARGEM - j as f32 * ENTRELINHA);
                let (m, _, _) = em_pe([x, y, x, y], giro);
                conteudo.push_str(&format!("q {} BT /{nome} {TAMANHO:.2} Tf 0 g 0 {:.3} Td <{hexa}> Tj ET Q\n", cm([m[0], m[1], m[2], m[3], x, y]), -0.75 * TAMANHO));
            }
            if !conteudo.is_empty() { self.acrescentar(n, conteudo, &[("Font", nome.clone(), f)])?; }
        }
        Ok(faltas)
    }

    /// Texto com letras que a Helvetica não tem (→, ≥, grego…), na fonte do computador que tem todas:
    /// Type0/Identity-H com o programa TrueType embutido inteiro, as larguras de cada glifo usado e o
    /// /ToUnicode, para o texto continuar copiável e pesquisável. O ponto é o topo da linha, como no outro.
    pub fn inserir_texto_unicode(&mut self, pagina: u32, x: f32, y: f32, texto: &str, tamanho: f32, sublinhado: bool,
        c: [f32; 3], fonte: &FonteUnicode) -> Result<(), String>
    {
        let texto = texto.trim_end();
        if texto.is_empty() { return Err("Texto vazio.".into()); }
        let mut usados: Vec<(u16, f32, char)> = Vec::new();
        let mut hexa = String::new();
        let mut largura = 0.0;
        for ch in texto.chars() {
            let &(_, g, w) = fonte.glifos.iter().find(|(k, _, _)| *k == ch).ok_or_else(|| format!("A fonte {} não tem: {ch}", fonte.nome_ps))?;
            hexa += &format!("{g:04X}");
            largura += w * tamanho / 1000.0;
            if !usados.iter().any(|u| u.0 == g) { usados.push((g, w, ch)); }
        }
        usados.sort_by_key(|u| u.0);
        // O programa inteiro tem centenas de KB: um texto novo na mesma fonte reaproveita o que já foi embutido.
        let tamanho_programa = fonte.programa.len() as i64;
        let ja = self.documento.objects.iter().find(|(_, o)| o.as_stream().is_ok_and(|s|
            s.dict.get(b"Length1").and_then(Object::as_i64).ok() == Some(tamanho_programa) && s.content == fonte.programa)).map(|(id, _)| *id);
        let programa = ja.unwrap_or_else(|| self.documento.add_object(Stream::new(dictionary! { "Length1" => tamanho_programa }, fonte.programa.clone())));
        let descritor = self.documento.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontName" => Object::Name(fonte.nome_ps.clone().into_bytes()), "Flags" => 4,
            "FontBBox" => fonte.caixa.iter().map(|&v| Object::Real(v)).collect::<Vec<Object>>(),
            "ItalicAngle" => 0, "Ascent" => fonte.ascent, "Descent" => fonte.descent, "CapHeight" => fonte.ascent * 0.7, "StemV" => 80,
            "FontFile2" => Object::Reference(programa),
        });
        let larguras: Vec<Object> = usados.iter().flat_map(|&(g, w, _)| [Object::Integer(g as i64), Object::Array(vec![Object::Real(w)])]).collect();
        let cid = self.documento.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => Object::Name(fonte.nome_ps.clone().into_bytes()),
            "CIDSystemInfo" => dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 },
            "FontDescriptor" => Object::Reference(descritor), "CIDToGIDMap" => "Identity", "DW" => 1000, "W" => larguras,
        });
        // De cada glifo de volta para a letra (UTF-16BE), para copiar e buscar.
        let mut cmap = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
            /CMapName /FeatherPDF-UCS def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
        for bloco in usados.chunks(100) {
            cmap += &format!("{} beginbfchar\n", bloco.len());
            for &(g, _, ch) in bloco {
                let utf16: String = ch.encode_utf16(&mut [0; 2]).iter().map(|u| format!("{u:04X}")).collect();
                cmap += &format!("<{g:04X}> <{utf16}>\n");
            }
            cmap += "endbfchar\n";
        }
        cmap += "endcmap CMapName currentdict /CMap defineresource pop end end";
        let para_unicode = self.documento.add_object(Stream::new(Dictionary::new(), cmap.into_bytes()));
        let f = self.documento.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type0", "BaseFont" => Object::Name(fonte.nome_ps.clone().into_bytes()), "Encoding" => "Identity-H",
            "DescendantFonts" => vec![Object::Reference(cid)], "ToUnicode" => Object::Reference(para_unicode),
        });
        let (_, giro) = self.geometria(pagina)?;
        let (m, _, _) = em_pe([x, y, x, y], giro);
        let nome = format!("FPu{}", f.0);
        let base = -fonte.ascent / 1000.0 * tamanho;
        // O traço fica abaixo da linha de base desta fonte (a da Helvetica é outra).
        let traco = if sublinhado { format!(" 0 {:.3} {largura:.3} {:.3} re f", base - 0.12 * tamanho, 0.06 * tamanho) } else { String::new() };
        let conteudo = format!("q {} BT /{nome} {tamanho:.2} Tf {} rg 0 {base:.3} Td <{hexa}> Tj ET{traco} Q", cm([m[0], m[1], m[2], m[3], x, y]), cor(c));
        self.acrescentar(pagina, conteudo, &[("Font", nome, f)])
    }

    /// Helvetica com as larguras: sem elas a caixa da linha (e a seleção) sairia errada.
    pub(crate) fn fonte_com_larguras(&mut self, negrito: bool) -> ObjectId { self.fonte_estilo(negrito, false) }

    fn fonte_estilo(&mut self, negrito: bool, italico: bool) -> ObjectId {
        let (fonte, base) = match (negrito, italico) {
            (true, true) => (FontePdf::Negrito, "Helvetica-BoldOblique"), (true, false) => (FontePdf::Negrito, "Helvetica-Bold"),
            (false, true) => (FontePdf::Helvetica, "Helvetica-Oblique"), (false, false) => (FontePdf::Helvetica, "Helvetica"),
        };
        let larguras: Vec<Object> = (32u8..=255).map(|b| {
            de_win_ansi(b).map_or(0.0, |c| largura_texto(&c.to_string(), fonte, 1000.0)).round().into()
        }).collect();
        // Reaproveita a mesma fonte já no PDF: uma por caixa de texto fazia 9 mil fontes em 300 páginas
        // (300 MB no lopdf e o mesmo a cada passo do Ctrl+Z).
        // shortcut: procura em todos os objetos a cada caixa (~1 ms em 20 mil objetos); guardar o id se um lote ficar lento.
        let nome = |d: &Dictionary, k: &[u8]| d.get(k).and_then(Object::as_name).ok().map(<[u8]>::to_vec);
        let igual = |d: &Dictionary| nome(d, b"Type").as_deref() == Some(b"Font") && nome(d, b"Subtype").as_deref() == Some(b"Type1")
            && nome(d, b"BaseFont").as_deref() == Some(base.as_bytes()) && nome(d, b"Encoding").as_deref() == Some(b"WinAnsiEncoding")
            && d.get(b"FirstChar").and_then(Object::as_i64).ok() == Some(32)
            && d.get(b"Widths").and_then(Object::as_array).is_ok_and(|w| w.len() == larguras.len()
                && w.iter().zip(&larguras).all(|(a, b)| a.as_float().ok() == b.as_float().ok()));
        if let Some((&id, _)) = self.documento.objects.iter().find(|(_, o)| o.as_dict().is_ok_and(igual)) { return id; }
        self.documento.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => base, "Encoding" => "WinAnsiEncoding",
            "FirstChar" => 32, "LastChar" => 255, "Widths" => larguras,
        })
    }

    /// Camada de texto invisível do OCR (modo 3: não pinta, mas seleciona, copia e busca).
    /// Cada linha vem com a caixa em fração da página como aparece na tela (0..1, y para baixo);
    /// a letra é esticada na horizontal para a seleção cobrir a palavra da imagem.
    /// Letra fora do WinAnsi vira "?". Devolve quantas linhas entraram.
    pub fn inserir_camada_ocr(&mut self, pagina: u32, linhas: &[(String, [f32; 4])]) -> Result<usize, String> {
        self.camada_de_texto(pagina, linhas, false, 0)
    }

    /// [`inserir_camada_ocr`](Self::inserir_camada_ocr) no lugar da camada que um OCR anterior desta
    /// página deixou: ler de novo não duplica o texto (o Ctrl+F achava cada palavra duas vezes).
    pub fn trocar_camada_ocr(&mut self, pagina: u32, linhas: &[(String, [f32; 4])]) -> Result<usize, String> {
        let id = self.id_pagina(pagina)?;
        let fluxos = self.documento.get_page_contents(id);
        let mut trocou = false;
        let mut novos = Vec::with_capacity(fluxos.len());
        for s in fluxos {
            let Ok(fluxo) = self.documento.get_object(s).and_then(|o| o.as_stream()) else { novos.push(s); continue };
            let bytes = fluxo.decompressed_content_with_limit(crate::TETO_FLUXO).unwrap_or_else(|_| fluxo.content.clone());
            // O fim que `acrescentar` grava ("Q" e a camada) com o texto invisível (3 Tr) da camada: volta a só "Q",
            // num fluxo novo (a página duplicada divide o antigo e perderia a camada dela).
            if bytes.starts_with(b"Q\nq ") && bytes.windows(13).any(|w| w == b" BT 3 Tr 0 g\n") {
                novos.push(self.fluxo("Q\n".into()));
                trocou = true;
            } else { novos.push(s); }
        }
        if trocou {
            let contents: Vec<Object> = novos.into_iter().map(Object::Reference).collect();
            self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Contents", contents);
        }
        self.camada_de_texto(pagina, linhas, false, 0)
    }

    /// [`inserir_camada_ocr`](Self::inserir_camada_ocr) para texto deitado na página: `giro` é quanto
    /// a imagem precisou girar no sentido horário para a leitura ficar em pé (90: o texto sobe de
    /// baixo para cima; 270: desce de cima para baixo). A camada sai na mesma direção do desenho.
    pub fn inserir_camada_ocr_girada(&mut self, pagina: u32, linhas: &[(String, [f32; 4])], giro: u32) -> Result<usize, String> {
        self.camada_de_texto(pagina, linhas, false, giro)
    }

    /// Troca o que a página desenha (a imagem escaneada) pelo texto lido, visível e editável,
    /// cada linha no lugar e na largura em que estava. Só para escrita latina (Helvetica).
    pub fn trocar_por_texto(&mut self, pagina: u32, linhas: &[(String, [f32; 4])]) -> Result<usize, String> {
        if let Some(ch) = linhas.iter().flat_map(|(t, _)| t.chars()).find(|&ch| win_ansi(ch).is_none()) {
            return Err(format!("A Helvetica não tem “{ch}”: deixe o texto invisível por trás da imagem."));
        }
        let id = self.id_pagina(pagina)?;
        let vazio = self.fluxo(String::new());
        self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Contents", vazio);
        self.modificado = true;
        self.camada_de_texto(pagina, linhas, true, 0)
    }

    fn camada_de_texto(&mut self, pagina: u32, linhas: &[(String, [f32; 4])], visivel: bool, giro: u32) -> Result<usize, String> {
        let (caixa, giro_pagina) = self.geometria(pagina)?;
        let (m, l, a) = em_pe(caixa, giro_pagina);
        // Escrita fora do Windows-1252 (grego, cirílico, árabe, CJK…): fonte Unicode sem desenho.
        let latina = linhas.iter().all(|(t, _)| t.chars().all(|ch| win_ansi(ch).is_some()));
        let (f, unicode) = if latina { (self.fonte_com_larguras(false), Vec::new()) } else {
            let mut letras: Vec<char> = linhas.iter().flat_map(|(t, _)| t.trim().chars()).collect();
            letras.sort_unstable();
            letras.dedup();
            (self.fonte_unicode_invisivel(&letras), letras)
        };
        let nome = format!("FPo{}", f.0);
        let mut c = format!("q {} BT {} Tr 0 g
", cm(m), if visivel { 0 } else { 3 });
        let mut n = 0;
        for (texto, [x0, y0, x1, y1]) in linhas {
            let texto = texto.trim();
            // Deitado, o comprimento da linha corre na vertical e a altura da letra na horizontal.
            let deitado = giro % 180 == 90;
            let (largura, altura) = if deitado { ((y1 - y0) * a, (x1 - x0) * l) } else { ((x1 - x0) * l, (y1 - y0) * a) };
            if texto.is_empty() || largura < 1.0 || altura < 1.0 { continue; }
            let tamanho = altura * 0.8;
            let (natural, hexa): (f32, String) = if latina {
                (largura_texto(texto, FontePdf::Helvetica, tamanho), texto.chars().map(|ch| win_ansi(ch).unwrap_or(b'?')).map(|b| format!("{b:02X}")).collect())
            } else {
                // Código de 2 bytes = posição da letra na lista (+1); toda letra tem 500/1000 de largura.
                (texto.chars().count() as f32 * 0.5 * tamanho,
                 texto.chars().filter_map(|ch| unicode.binary_search(&ch).ok()).map(|i| format!("{:04X}", i + 1)).collect())
            };
            let natural = natural.max(0.1);
            // Matriz do texto: em pé; subindo (base na direita da caixa); descendo (base na esquerda).
            let (matriz, x, y) = match giro % 360 {
                90 => ("0 1 -1 0", x1 * l - altura * 0.2, (1.0 - y1) * a),
                270 => ("0 -1 1 0", x0 * l + altura * 0.2, (1.0 - y0) * a),
                _ => ("1 0 0 1", x0 * l, (1.0 - y1) * a + altura * 0.2),
            };
            c += &format!("/{nome} {tamanho:.2} Tf {:.1} Tz {matriz} {x:.2} {y:.2} Tm <{hexa}> Tj
",
                100.0 * largura / natural);
            n += 1;
        }
        c += "ET Q";
        if n > 0 { self.acrescentar(pagina, c, &[("Font", nome, f)])?; }
        Ok(n)
    }

    /// Fonte Type0 (Identity-H) sem programa de desenho, para texto invisível: o código
    /// `i + 1` é a letra `letras[i]` pelo /ToUnicode (o mesmo truque da camada do Tesseract).
    fn fonte_unicode_invisivel(&mut self, letras: &[char]) -> ObjectId {
        let mut cmap = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
            /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /FeatherOCR-UCS def /CMapType 2 def\n\
            1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
        for bloco in letras.chunks(100).enumerate() {
            let (b, grupo) = bloco;
            cmap += &format!("{} beginbfchar\n", grupo.len());
            for (j, ch) in grupo.iter().enumerate() {
                let mut u = [0u16; 2];
                let utf16: String = ch.encode_utf16(&mut u).iter().map(|x| format!("{x:04X}")).collect();
                cmap += &format!("<{:04X}> <{utf16}>\n", b * 100 + j + 1);
            }
            cmap += "endbfchar\n";
        }
        cmap += "endcmap CMapName currentdict /CMap defineresource pop end end";
        let to_unicode = self.documento.add_object(Stream::new(dictionary! {}, cmap.into_bytes()));
        let descritor = self.documento.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontName" => "FeatherOCR", "Flags" => 4,
            "FontBBox" => vec![0.into(), 0.into(), 500.into(), 1000.into()], "ItalicAngle" => 0,
            "Ascent" => 1000, "Descent" => 0, "CapHeight" => 1000, "StemV" => 80,
        });
        let cid = self.documento.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "FeatherOCR",
            "CIDSystemInfo" => dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 },
            "FontDescriptor" => descritor, "DW" => 500, "CIDToGIDMap" => "Identity",
        });
        self.documento.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "FeatherOCR", "Encoding" => "Identity-H",
            "DescendantFonts" => vec![cid.into()], "ToUnicode" => to_unicode,
        })
    }

    /// Desenho vetorial na caixa da página, em pé na tela (forma ou ícone).
    pub fn inserir_desenho(&mut self, pagina: u32, caixa: [f32; 4], d: &DesenhoNovo) -> Result<(), String> {
        let (_, giro) = self.geometria(pagina)?;
        let (m, l, a) = em_pe(caixa, giro);
        if l < 1.0 || a < 1.0 { return Err("O desenho ficou pequeno demais.".into()); }
        let w = d.espessura.max(0.1);
        // O desenho vem com y para baixo: a primeira matriz vira o eixo.
        let mut c = format!("1 0 0 -1 0 {a:.3} cm 1 J 1 j {w:.2} w\n");
        if let Some(p) = d.preenchimento { c += &format!("{} rg\n", cor(p)); }
        if let Some(t) = d.contorno { c += &format!("{} RG\n", cor(t)); }
        if !d.preenchida.comandos.is_empty() {
            let pinta = match (d.preenchimento.is_some(), d.contorno.is_some()) {
                (true, true) => "B", (true, false) => "f", (false, true) => "S", (false, false) => "n",
            };
            c += &format!("{}{pinta}\n", caminho_pdf(&d.preenchida));
        }
        // Traços soltos (linha, detalhe, ícone): na cor do contorno, ou do preenchimento sem ele.
        if let (false, Some(t)) = (d.tracos.comandos.is_empty(), d.contorno.or(d.preenchimento)) {
            c += &format!("{} RG\n{}S\n", cor(t), caminho_pdf(&d.tracos));
        }
        self.por_grupo(pagina, m, l, a, c)
    }

    /// Imagem esticada na caixa (a tela já mandou a caixa na proporção da imagem).
    pub fn inserir_imagem(&mut self, pagina: u32, caixa: [f32; 4], imagem: ImagemNova) -> Result<(), String> {
        let img = self.objeto_imagem(imagem)?;
        self.desenhar_imagem(pagina, caixa, img)
    }

    /// Desenha a imagem já gravada `img` na caixa, em pé como a página aparece (a mesma imagem
    /// serve a várias páginas sem cópia).
    pub(crate) fn desenhar_imagem(&mut self, pagina: u32, caixa: [f32; 4], img: ObjectId) -> Result<(), String> {
        let (_, giro) = self.geometria(pagina)?;
        let (m, l, a) = em_pe(caixa, giro);
        if l < 1.0 || a < 1.0 { return Err("A imagem ficou pequena demais.".into()); }
        let nome = format!("FPi{}", img.0);
        self.acrescentar(pagina, format!("q {} {l:.3} 0 0 {a:.3} 0 0 cm /{nome} Do Q", cm(m)), &[("XObject", nome, img)])
    }

    /// Image XObject da imagem (com máscara de transparência quando tem), já no documento.
    pub(crate) fn objeto_imagem(&mut self, imagem: ImagemNova) -> Result<ObjectId, String> {
        let fluxo = match imagem {
            ImagemNova::Jpeg { bytes, largura, altura, cinza } => Stream::new(dictionary! {
                "Type" => "XObject", "Subtype" => "Image", "Width" => largura, "Height" => altura,
                "ColorSpace" => if cinza { "DeviceGray" } else { "DeviceRGB" }, "BitsPerComponent" => 8,
                "Filter" => "DCTDecode",
            }, bytes),
            ImagemNova::Pixels { largura, altura, rgb, alfa } => {
                if rgb.len() != (largura * altura * 3) as usize { return Err("Imagem com tamanho incoerente.".into()); }
                let mut d = dictionary! {
                    "Type" => "XObject", "Subtype" => "Image", "Width" => largura, "Height" => altura,
                    "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
                };
                if let Some(alfa) = alfa.filter(|a| a.iter().any(|&v| v < 255)) {
                    let mut mascara = Stream::new(dictionary! {
                        "Type" => "XObject", "Subtype" => "Image", "Width" => largura, "Height" => altura,
                        "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
                    }, alfa);
                    let _ = mascara.compress();
                    d.set("SMask", self.documento.add_object(mascara));
                }
                let mut s = Stream::new(d, rgb);
                let _ = s.compress();
                s
            }
        };
        Ok(self.documento.add_object(fluxo))
    }

    /// Área clicável na caixa: abre o endereço ou vai para a página.
    pub fn inserir_link(&mut self, pagina: u32, caixa: [f32; 4], destino: Destino) -> Result<(), String> {
        let id = self.id_pagina(pagina)?;
        let acao = self.acao_do_link(destino)?;
        let anotacao = self.documento.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Link",
            "Rect" => caixa.iter().map(|&v| v.into()).collect::<Vec<Object>>(),
            "Border" => vec![0.into(), 0.into(), 0.into()],
            "A" => acao,
        });
        self.por_anotacao(id, anotacao)
    }

    /// A ação (/A) de um link: abrir o endereço ou ir para a página.
    pub(crate) fn acao_do_link(&self, destino: Destino) -> Result<Dictionary, String> {
        Ok(match destino {
            Destino::Endereco(url) => {
                let url = url.trim();
                if url.is_empty() { return Err("Endereço vazio.".into()); }
                // Sem esquema, o leitor trataria como arquivo local.
                // Só o e-mail ("fulano@site.com") vira mailto:, não https://fulano@….
                let email = url.contains('@') && !url.contains(['/', ':', ' ']);
                let url = if url.contains("://") || url.starts_with("mailto:") { url.to_string() }
                    else if email { format!("mailto:{url}") } else { format!("https://{url}") };
                dictionary! { "S" => "URI", "URI" => Object::string_literal(url) }
            }
            Destino::Pagina(n) => {
                let alvo = self.id_pagina(n)?;
                dictionary! { "S" => "GoTo", "D" => vec![alvo.into(), "Fit".into()] }
            }
            Destino::Arquivo(arquivo, n) => {
                let arquivo = arquivo.trim().replace('\\', "/");
                if arquivo.is_empty() { return Err("Escolha o arquivo.".into()); }
                // Página de outro PDF vai por número, a partir de 0 (o objeto dela é de lá).
                dictionary! { "S" => "GoToR", "F" => lopdf::text_string(&arquivo), "D" => vec![i64::from(n.max(1) - 1).into(), "Fit".into()], "NewWindow" => false }
            }
            Destino::ArquivoNomeado(arquivo, nome) => {
                let (arquivo, nome) = (arquivo.trim().replace('\\', "/"), nome.trim());
                if arquivo.is_empty() { return Err("Escolha o arquivo.".into()); }
                if nome.is_empty() { return Err("O destino precisa de um nome.".into()); }
                // O nome em UTF-8, como `criar_destino_nomeado` grava.
                dictionary! { "S" => "GoToR", "F" => lopdf::text_string(&arquivo), "D" => Object::String(nome.as_bytes().to_vec(), lopdf::StringFormat::Literal), "NewWindow" => false }
            }
        })
    }

    /// Lista de anotações da página (resolvida, se vier por referência).
    pub(crate) fn lista_anotacoes(&self, pagina: ObjectId) -> Vec<Object> {
        match self.documento.get_dictionary(pagina).and_then(|p| p.get(b"Annots")) {
            Ok(Object::Array(v)) => v.clone(),
            Ok(Object::Reference(r)) => self.documento.get_object(*r).ok().and_then(|o| o.as_array().ok().cloned()).unwrap_or_default(),
            _ => vec![],
        }
    }

    /// Acrescenta a anotação `anotacao` no fim das anotações da página.
    pub(crate) fn por_anotacao(&mut self, pagina: ObjectId, anotacao: ObjectId) -> Result<(), String> {
        let mut lista = self.lista_anotacoes(pagina);
        lista.push(anotacao.into());
        self.documento.get_dictionary_mut(pagina).map_err(|e| e.to_string())?.set("Annots", lista);
        self.modificado = true;
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::pdf_teste;
    use crate::TipoObjeto;

    #[test]
    fn caixas_de_texto_do_mesmo_estilo_usam_uma_fonte_so() {
        let mut pdf = pdf_teste();
        pdf.duplicar_paginas(&[1]).unwrap();
        let fontes = |pdf: &DocumentoPdf, base: &[u8]| pdf.documento.objects.values().filter(|o| o.as_dict()
            .is_ok_and(|d| d.get(b"BaseFont").and_then(Object::as_name).ok() == Some(base))).count();
        let (antes, antes_negrito) = (fontes(&pdf, b"Helvetica"), fontes(&pdf, b"Helvetica-Bold"));
        for i in 0..20 { pdf.inserir_texto(1 + i % 2, 72.0, 700.0 - 14.0 * i as f32, "Cláusula", 12.0, false, [0.0; 3]).unwrap(); }
        assert_eq!(fontes(&pdf, b"Helvetica"), antes + 1, "20 caixas em duas páginas, uma Helvetica nova (a do arquivo não tem /Widths)");
        pdf.inserir_texto(1, 72.0, 300.0, "Título", 12.0, true, [0.0; 3]).unwrap();
        pdf.inserir_texto(2, 72.0, 300.0, "Título", 12.0, true, [0.0; 3]).unwrap();
        assert_eq!(fontes(&pdf, b"Helvetica-Bold"), antes_negrito + 1, "o negrito tem a sua, também uma só");
        for p in [1, 2] { let t = pdf.texto_pagina(p).unwrap(); assert!(t.contains("usula") && t.contains("tulo"), "página {p}: {t}"); }
    }

    #[test]
    fn camada_ocr_invisivel_e_achavel() {
        let mut pdf = pdf_teste();
        let n = pdf.inserir_camada_ocr(1, &[("Certidão negativa".into(), [0.1, 0.1, 0.6, 0.13]), ("".into(), [0.0; 4])]).unwrap();
        assert_eq!(n, 1);
        let conteudo = String::from_utf8_lossy(&pdf.documento.get_page_content(pdf.id_pagina(1).unwrap())).into_owned();
        assert!(conteudo.contains("3 Tr") && conteudo.contains(" Tz "), "{conteudo}");
        assert!(pdf.texto_pagina(1).unwrap().contains("Certid"));
        // Grego e russo vão pela fonte Unicode e voltam inteiros na extração.
        assert_eq!(pdf.inserir_camada_ocr(1, &[("Αθήνα Москва".into(), [0.1, 0.3, 0.6, 0.33])]).unwrap(), 1);
        // Ler a página de novo troca a camada em vez de somar outra.
        let mut de_novo = pdf.clone();
        de_novo.trocar_camada_ocr(1, &[("Certidão negativa".into(), [0.1, 0.1, 0.6, 0.13])]).unwrap();
        assert_eq!(de_novo.texto_pagina(1).unwrap().matches("Certid").count(), 1, "{}", de_novo.texto_pagina(1).unwrap());
        // A cópia duplicada divide o fluxo da camada: refazer o OCR da original não tira a da cópia.
        let mut duplicado = pdf.clone();
        duplicado.duplicar_paginas(&[1]).unwrap();
        duplicado.trocar_camada_ocr(1, &[("Outro".into(), [0.1, 0.1, 0.6, 0.13])]).unwrap();
        assert!(duplicado.texto_pagina(2).unwrap().contains("Certid"), "{}", duplicado.texto_pagina(2).unwrap());
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert!(pdf.texto_pagina(1).unwrap().contains("Αθήνα Москва"), "{}", pdf.texto_pagina(1).unwrap());
        // Trocar por texto: a página perde o desenho antigo e fica só com o texto, visível.
        let mut pdf = pdf;
        assert_eq!(pdf.trocar_por_texto(1, &[("Laudo 12".into(), [0.1, 0.1, 0.5, 0.13])]).unwrap(), 1);
        let conteudo = String::from_utf8_lossy(&pdf.documento.get_page_content(pdf.id_pagina(1).unwrap())).into_owned();
        assert!(conteudo.contains("0 Tr") && !conteudo.contains("3 Tr"), "{conteudo}");
        assert!(pdf.trocar_por_texto(1, &[("Αθήνα".into(), [0.1, 0.1, 0.5, 0.13])]).is_err());
    }

    #[test]
    fn camada_deitada_em_pagina_sem_giro() {
        // Rótulo vertical numa página em pé: a camada sobe (90) ou desce (270) junto com o desenho.
        for (giro, matriz) in [(90, "0 1 -1 0"), (270, "0 -1 1 0")] {
            let mut pdf = pdf_teste();
            assert_eq!(pdf.inserir_camada_ocr_girada(1, &[("PORTA EXISTENTE".into(), [0.5, 0.2, 0.53, 0.6])], giro).unwrap(), 1);
            let conteudo = String::from_utf8_lossy(&pdf.documento.get_page_content(pdf.id_pagina(1).unwrap())).into_owned();
            assert!(conteudo.contains(&format!("{matriz} ")), "{giro}: {conteudo}");
            assert!(pdf.texto_pagina(1).unwrap().contains("PORTA EXISTENTE"));
        }
    }

    #[test]
    fn inserir_aparece_como_objetos() {
        let mut pdf = pdf_teste();
        pdf.inserir_texto(1, 100.0, 700.0, "Olá, ação", 12.0, false, [0.0; 3]).unwrap();
        let mut quadrado = Caminho::novo();
        for (i, (x, y)) in [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)].into_iter().enumerate() {
            let p = Ponto { x, y };
            quadrado.adicionar(if i == 0 { Comando::Mover(p) } else { Comando::Linha(p) });
        }
        quadrado.adicionar(Comando::Fechar);
        let d = DesenhoNovo { preenchida: quadrado, tracos: Caminho::novo(), preenchimento: Some([1.0, 0.0, 0.0]), contorno: Some([0.0; 3]), espessura: 1.0 };
        pdf.inserir_desenho(1, [100.0, 500.0, 200.0, 560.0], &d).unwrap();
        pdf.inserir_imagem(1, [50.0, 50.0, 150.0, 100.0], ImagemNova::Pixels {
            largura: 2, altura: 1, rgb: vec![255, 0, 0, 0, 0, 255], alfa: Some(vec![255, 128]),
        }).unwrap();
        pdf.inserir_link(1, [50.0, 50.0, 150.0, 100.0], Destino::Endereco("gov.br".into())).unwrap();
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let obj = pdf.objetos(1).unwrap();
        assert_eq!(obj.len(), 3, "{obj:?}");
        let TipoObjeto::Texto { texto, .. } = &obj[0].tipo else { panic!("{obj:?}") };
        assert_eq!(texto.trim_end(), "Olá, ação");
        // Topo da linha no ponto pedido, largura medida pela Helvetica.
        let c = obj[0].caixa;
        assert!((c[3] - 700.0).abs() < 3.0 && c[0] == 100.0 && (c[2] - 100.0 - largura_texto("Olá, ação", FontePdf::Helvetica, 12.0)).abs() < 1.0, "{c:?}");
        assert_eq!(obj[1].caixa.map(f32::round), [100.0, 500.0, 200.0, 560.0]);
        assert!(matches!(obj[2].tipo, TipoObjeto::Imagem { largura: 2, altura: 1 }));
        assert!(pdf.texto_pagina(1).unwrap().contains("Olá, ação"));
        let mut pdf = pdf;
        assert!(pdf.inserir_texto(1, 0.0, 0.0, "π ✓", 12.0, false, [0.0; 3]).unwrap_err().contains('π'));
        // Itálico sublinhado: Helvetica-Oblique e o traço embaixo; o texto continua achável.
        pdf.inserir_texto_estilo(1, 100.0, 300.0, "Nota", 10.0, (false, true, true), [0.0; 3]).unwrap();
        let mut pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert!(pdf.documento.objects.values().any(|o| o.as_dict().is_ok_and(|d| d.get(b"BaseFont").is_ok_and(|b| b.as_name().is_ok_and(|n| n == b"Helvetica-Oblique")))));
        assert!(pdf.texto_pagina(1).unwrap().contains("Nota"));
        let traco = pdf.objetos(1).unwrap().into_iter().find(|o| !matches!(o.tipo, TipoObjeto::Texto { .. }) && (o.caixa[1] - (300.0 - 8.7 - 0.6)).abs() < 1.0);
        assert!(traco.is_some_and(|t| (t.caixa[2] - t.caixa[0] - 1.0 - largura_texto("Nota", FontePdf::Helvetica, 10.0)).abs() < 0.2), "traço do sublinhado (caixa com 0,5 de folga de cada lado)");
        // Só o e-mail vira mailto:, o resto ganha https://.
        pdf.inserir_link(1, [200.0, 50.0, 300.0, 100.0], Destino::Endereco("fulano@site.com".into())).unwrap();
        let enderecos: Vec<String> = pdf.links(1).into_iter().filter_map(|(_, d)| match d { Destino::Endereco(u) => Some(u), _ => None }).collect();
        assert!(enderecos.contains(&"mailto:fulano@site.com".to_string()) && enderecos.contains(&"https://gov.br".to_string()), "{enderecos:?}");
    }

    #[test]
    fn texto_corrido_quebra_linhas_e_paginas() {
        let mut pdf = pdf_teste();
        let longo = "palavra ".repeat(40);
        let texto = format!("Título\n{longo}\nação ✓\x0cSegunda página");
        let faltas = pdf.escrever_texto_corrido(&texto).unwrap();
        assert_eq!(faltas, 1, "o ✓ não está no WinAnsi");
        assert_eq!(pdf.total_paginas(), 2, "o form feed abre outra página");
        let linhas: Vec<String> = pdf.objetos(1).unwrap().into_iter().filter_map(|o| match o.tipo { crate::TipoObjeto::Texto { texto, .. } => Some(texto), _ => None }).collect();
        assert!(linhas.len() >= 4, "a linha comprida quebra: {linhas:?}");
        assert!(linhas.iter().any(|l| l.contains("ação")));
        assert!(pdf.texto_pagina(1).unwrap().trim_start().starts_with("Título"), "a primeira linha no alto: {}", pdf.texto_pagina(1).unwrap());
        assert!(pdf.escrever_texto_corrido("  \n ").is_err());
    }

    #[test]
    fn texto_corrido_guarda_a_indentacao() {
        let mut pdf = pdf_teste();
        pdf.escrever_texto_corrido("def f():\n    return 1").unwrap();
        let linhas: Vec<String> = pdf.objetos(1).unwrap().into_iter().filter_map(|o| match o.tipo { crate::TipoObjeto::Texto { texto, .. } => Some(texto), _ => None }).collect();
        assert!(linhas.iter().any(|l| l.starts_with("    return")), "o código perdia o recuo: {linhas:?}");
    }

    #[test]
    fn linha_quebrada_nao_ganha_recuo() {
        // Dois espaços entre as palavras: a quebra pode cair no pedaço vazio entre elas.
        let mut pdf = pdf_teste();
        pdf.escrever_texto_corrido(&vec!["palavra"; 200].join("  ")).unwrap();
        let linhas: Vec<String> = pdf.objetos(1).unwrap().into_iter().filter_map(|o| match o.tipo { crate::TipoObjeto::Texto { texto, .. } => Some(texto), _ => None }).collect();
        assert!(linhas.len() > 2 && linhas.iter().all(|l| !l.starts_with(' ')), "{linhas:?}");
    }

    #[test]
    fn em_pe_na_pagina_girada() {
        // Página girada 90°: a largura na tela é a altura da caixa na página.
        let (m, l, a) = em_pe([10.0, 20.0, 50.0, 120.0], 90);
        assert_eq!((l, a), (100.0, 40.0));
        // O canto de baixo à esquerda da tela é (x1, y0) da página.
        assert_eq!((m[4], m[5]), (50.0, 20.0));
    }
}
