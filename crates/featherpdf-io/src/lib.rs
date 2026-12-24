//! Adaptador do FeatherPDF sobre os motores compartilhados.
 //! `featherpdf-core` cuida da estrutura; `feather-io` cuida do
 //! formato de exportacao e da gravacao atomica. Hayro rasteriza PDFs reais.

use std::path::{Path, PathBuf};

use featherpdf_core::DocumentoPdf;
use feather_draw::Cena;
use feather_io::seguranca::{
    gravar_bytes_atomico, ler_arquivo_limitado, PoliticaArquivos,
};
use feather_io::{Documento, Registro};

/// Exportador vetorial oficial da suíte, sem implementar um segundo encoder.
/// Perfil sRGB (CC0, do colord) para a intenção de saída do PDF/A.
pub const PERFIL_SRGB: &[u8] = include_bytes!("../perfis/sRGB.icc");

/// Tinta (fração de pixels escuros, sem 5% de borda) abaixo da qual a página conta como em branco.
/// Baixo de propósito: "Recebido em" a 11 pt numa A4 dá 0,03%.
/// shortcut: escaneado em branco com muita sujeira (> 0,01%) não conta; errar para cá é o seguro.
pub const TINTA_BRANCA: f32 = 0.0001;

/// Páginas sem tinta, também as escaneadas em branco (o `pagina_em_branco` do core só vê conteúdo).
/// Desenha cada uma a 50%; a que não desenha não entra.
pub fn paginas_em_branco(vis: &Visualizador, total: u32) -> Vec<u32> {
    (1..=total).filter(|&p| vis.desenhar(p, 0.5).is_ok_and(|r| {
        // Sem a borda: a sombra do scanner não é conteúdo.
        featherpdf_core::tinta(&r.rgba, r.largura, r.altura, [0.05, 0.05, 0.95, 0.95], &[]) < TINTA_BRANCA
    })).collect()
}

pub fn criar_a4() -> Result<DocumentoPdf, String> {
    let cena = Cena::nova(595.0, 842.0);
    let bytes = Registro::padrao()
        .gravar("pdf", &Documento::Desenho(cena))
        .map_err(|e| format!("Falha ao criar PDF pelo FeatherIO: {e:?}"))?;
    DocumentoPdf::de_bytes(&bytes, None)
}

/// Leitura limitada pelo mesmo modulo de seguranca usado pelos demais produtos.
pub fn abrir(caminho: &Path) -> Result<DocumentoPdf, String> { abrir_com_senha(caminho, None) }

/// [`abrir`] com a senha que a pessoa digitou (erro `featherpdf_core::PRECISA_SENHA` quando ela falta).
pub fn abrir_com_senha(caminho: &Path, senha: Option<&str>) -> Result<DocumentoPdf, String> {
    // Mapeado, não copiado: o lopdf já guarda o conteúdo, e a cópia em `Vec` dobrava o pico
    // (PDF de 129 MB: 258 → ~130 MB). O mesmo teto da gravação: o que o FeatherPDF salva ele reabre.
    let arquivo = std::fs::File::open(caminho).map_err(|e| format!("Erro ao ler PDF: {e}"))?;
    let tamanho = arquivo.metadata().map_err(|e| format!("Erro ao ler PDF: {e}"))?.len();
    if tamanho > politica_gravacao().max_bytes_arquivo {
        return Err("Erro ao ler PDF: o arquivo passa do tamanho máximo (2 GB).".into());
    }
    // SAFETY: só leitura, e o mapa some ao fim desta função.
    // shortcut: outro programa truncando o arquivo justo durante a leitura ainda dá SIGBUS; copiar como `Visualizador::do_arquivo` se aparecer.
    let mapa = unsafe { memmap2::Mmap::map(&arquivo) }.map_err(|e| format!("Erro ao ler PDF: {e}"))?;
    let bytes: &[u8] = &mapa;
    // Como o Acrobat: o %PDF- pode vir depois de lixo (boleto e nota baixados de sistema antigo).
    let inicio = bytes.windows(5).take(1024).position(|j| j == b"%PDF-")
        .ok_or_else(|| "O arquivo selecionado não tem cabeçalho de PDF válido.".to_owned())?;
    let primeiro = DocumentoPdf::de_bytes_com_senha(&bytes, Some(caminho.to_path_buf()), senha);
    match primeiro {
        Err(e) if inicio > 0 && e != featherpdf_core::PRECISA_SENHA => {
            // As posições da tabela xref costumam contar a partir do %PDF-.
            DocumentoPdf::de_bytes_com_senha(&bytes[inicio..], Some(caminho.to_path_buf()), senha).map_err(|_| e)
        }
        outro => outro,
    }
}

/// Bytes crus de um arquivo (o PDF como está no disco, para assinar/validar; o .pfx).
pub fn ler_bytes(caminho: &Path) -> Result<Vec<u8>, String> {
    // O teto da gravação: um PDF de 180 MB que o próprio app juntou e salvou tem de entrar no lote e no Juntar.
    ler_arquivo_limitado(caminho, &politica_gravacao())
        .map_err(|e| format!("Erro ao ler {}: {e}", caminho.display()))
}

/// O PDF no disco tem assinatura (/ByteRange)? Lê pelo mapa do arquivo, sem copiar para a memória
/// como `ler_bytes` (o Ctrl+S confere antes de cada gravação).
pub fn arquivo_assinado(caminho: &Path) -> Result<bool, String> {
    let arquivo = std::fs::File::open(caminho).map_err(|e| e.to_string())?;
    if arquivo.metadata().map_err(|e| e.to_string())?.len() == 0 { return Ok(false); }
    // SAFETY: só leitura; o arquivo mudar no meio no máximo dá uma resposta errada, e na dúvida se pede "Salvar como".
    let mapa = unsafe { memmap2::Mmap::map(&arquivo) }.map_err(|e| e.to_string())?;
    Ok(mapa.windows(10).any(|w| w == b"/ByteRange"))
}

/// Salva em arquivo temporario e renomeia apenas em caso de sucesso.
pub fn salvar_como(pdf: &mut DocumentoPdf, destino: &Path) -> Result<(), String> {
    gravar_pdf(destino, &pdf.bytes_para_gravar()?)?;
    pdf.confirmar_salvo(PathBuf::from(destino));
    Ok(())
}

mod fluxo;
mod fontes;
mod pptx;
pub use fluxo::{executar_fluxo, Bloco, NIVEIS_COMPRESSAO, PAGINAS_GIRAR, TAMANHOS_PAGINA};
pub use fontes::{familias_parecidas, fonte_que_tem, reescrever_com_fonte_do_sistema, embutir_fontes_do_sistema, pdfa_falta_fonte, familias_do_sistema, trocar_fonte_texto, voltar_a_familia};
pub use pptx::gravar_pptx;

/// Teto para gravar: um PDF juntado passa fácil dos 128 MiB que limitam a leitura.
fn politica_gravacao() -> PoliticaArquivos {
    PoliticaArquivos { max_bytes_arquivo: 2 << 30, ..Default::default() }
}

/// Gravação atômica do FeatherIO que respeita o arquivo que já existia: um link
/// simbólico continua link (grava no alvo) e as permissões ficam as mesmas (0600 não vira 0644).
pub fn gravar_atomico(destino: &Path, bytes: &[u8]) -> Result<(), String> {
    let destino = std::fs::canonicalize(destino).unwrap_or_else(|_| destino.to_path_buf());
    let permissoes = std::fs::metadata(&destino).ok().map(|m| m.permissions());
    gravar_bytes_atomico(&destino, bytes, &politica_gravacao()).map_err(|e| e.to_string())?;
    // shortcut: o temporário nasce com a permissão padrão e só ganha a antiga depois do rename;
    // passar a permissão para o feather-io quando ele aceitar uma.
    if let Some(p) = permissoes { std::fs::set_permissions(&destino, p).map_err(|e| e.to_string())?; }
    Ok(())
}

/// Grava bytes de PDF já prontos (páginas extraídas, partes de uma divisão).
pub fn gravar_pdf(destino: &Path, bytes: &[u8]) -> Result<(), String> {
    if !destino.extension().and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
    {
        return Err("O arquivo de destino deve ter extensao .pdf.".into());
    }
    gravar_atomico(destino, bytes)
        .map_err(|e| format!("Erro ao salvar PDF: {e}"))
}

/// Página desenhada (RGBA) em WebP sem perda (codificador em Rust puro).
pub fn gravar_webp(destino: &Path, largura: u32, altura: u32, rgba: Vec<u8>) -> Result<(), String> {
    let img = image::RgbaImage::from_raw(largura, altura, rgba).ok_or("Página com tamanho incoerente.")?;
    let mut bytes = std::io::Cursor::new(Vec::new());
    img.write_to(&mut bytes, image::ImageFormat::WebP).map_err(|e| format!("{}: {e}", destino.display()))?;
    gravar_atomico(destino, bytes.get_ref()).map_err(|e| format!("Erro ao salvar a imagem: {e}"))
}

/// Grava as fotos tiradas do PDF na `pasta`: o JPEG como veio (.jpg) e os pixels em WebP sem
/// perda, com nomes "{base} - página N - foto K". Recusa se um dos arquivos já existe (a pasta
/// foi escolhida sem o "substituir?"). Devolve quantas gravou.
pub fn gravar_fotos(pasta: &Path, base: &str, paginas: &[u32],
    ler: impl Fn(usize) -> Option<featherpdf_core::ImagemExtraida>) -> Result<(usize, usize), String> {
    let mut contagem: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    let nomes: Vec<String> = paginas.iter().map(|p| {
        let k = contagem.entry(*p).or_insert(0);
        *k += 1;
        format!("{base} - página {p} - foto {k}")
    }).collect();
    // O formato só se sabe lendo: confere as duas extensões antes de gravar qualquer coisa.
    if let Some(existe) = nomes.iter().flat_map(|n| ["jpg", "webp"].map(|e| pasta.join(format!("{n}.{e}")))).find(|c| c.exists()) {
        return Err(format!("{} já existe: escolha outra pasta ou apague as fotos antigas.", existe.display()));
    }
    let (mut gravadas, mut puladas) = (0, 0);
    // Uma por vez: lida, gravada e solta antes da próxima.
    for (i, nome) in nomes.iter().enumerate() {
        let Some(f) = ler(i) else { puladas += 1; continue };
        let destino = pasta.join(format!("{nome}.{}", if f.jpeg { "jpg" } else { "webp" }));
        if f.jpeg {
            gravar_atomico(&destino, &f.dados).map_err(|e| format!("{}: {e}", destino.display()))?;
        } else {
            let rgba: Vec<u8> = match f.componentes {
                1 => f.dados.iter().flat_map(|&v| [v, v, v, 255]).collect(),
                _ => f.dados.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
            };
            // Tamanho que não bate com os pixels (PDF estragado): pula essa e segue.
            if gravar_webp(&destino, f.largura, f.altura, rgba).is_err() { puladas += 1; continue; }
        }
        gravadas += 1;
    }
    Ok((gravadas, puladas))
}

/// Reamostrador do Comprimir: a imagem cabe em `lado` px (sem aumentar) e volta como JPEG
/// na `qualidade`, com o mesmo número de canais do espaço de cor.
pub fn reamostrar_jpeg(img: featherpdf_core::ImagemCrua<'_>, lado: u32, qualidade: u8) -> Option<(Vec<u8>, u32, u32)> {
    reamostrar_jpeg_cor(img, lado, qualidade, true)
}

/// Como [`reamostrar_jpeg`]; com `pode_cinza` falso o scan colorido sem cor de verdade fica colorido.
pub fn reamostrar_jpeg_cor(img: featherpdf_core::ImagemCrua<'_>, lado: u32, qualidade: u8, pode_cinza: bool) -> Option<(Vec<u8>, u32, u32)> {
    use image::{DynamicImage, GrayImage, RgbImage};
    let original = if img.jpeg {
        image::load_from_memory_with_format(img.dados, image::ImageFormat::Jpeg).ok()?
    } else if img.componentes == 3 {
        DynamicImage::ImageRgb8(RgbImage::from_raw(img.largura, img.altura, img.dados.to_vec())?)
    } else {
        DynamicImage::ImageLuma8(GrayImage::from_raw(img.largura, img.altura, img.dados.to_vec())?)
    };
    let menor = if lado < original.width().max(original.height()) {
        original.resize(lado, lado, image::imageops::FilterType::CatmullRom)
    } else { original };
    // Scan colorido sem cor de verdade (papel e texto, só o ruído do scanner) vai em cinza: um terço dos dados.
    // Regra estrita para não perder cor de verdade (caneta azul, carimbo): no máximo 1 ponto em 10 mil com cor.
    let (cinza, menor) = if img.componentes == 1 { (true, DynamicImage::ImageLuma8(menor.into_luma8())) } else {
        // Uma cópia RGB só: serve para a conferência e para gravar.
        let rgb = menor.into_rgb8();
        if pode_cinza && quase_cinza(&rgb) { (true, DynamicImage::ImageLuma8(DynamicImage::ImageRgb8(rgb).into_luma8())) } else { (false, DynamicImage::ImageRgb8(rgb)) }
    };
    // Tabelas de Huffman feitas para a imagem: 5–10% menor que as tabelas padrão, mesma qualidade.
    let mut jpeg = Vec::new();
    let mut codificador = jpeg_encoder::Encoder::new(&mut jpeg, qualidade.clamp(1, 100));
    codificador.set_optimized_huffman_tables(true);
    let (lado_x, lado_y) = (u16::try_from(menor.width()).ok()?, u16::try_from(menor.height()).ok()?);
    let cor = if cinza { jpeg_encoder::ColorType::Luma } else { jpeg_encoder::ColorType::Rgb };
    codificador.encode(menor.as_bytes(), lado_x, lado_y, cor).ok()?;
    Some((jpeg, menor.width(), menor.height()))
}

/// Inclinação das linhas de texto de um scan, em graus (positivo = desce para a direita, y para baixo),
/// para `DocumentoPdf::endireitar`. `None` sem texto que dê para medir.
pub fn inclinacao(img: featherpdf_core::ImagemCrua<'_>) -> Option<f32> {
    inclinacao_cinza(&decodificar(img)?.to_luma8())
}

/// Perfil de projeção: para cada ângulo de −6° a 6° (passo 0,1°), os pontos escuros caem em faixas
/// horizontais; com as linhas de texto alinhadas ao ângulo, as faixas alternam cheio e vazio e a soma dos
/// quadrados das diferenças entre faixas vizinhas é a maior.
fn inclinacao_cinza(img: &image::GrayImage) -> Option<f32> {
    let img = if img.width() > 1000 {
        image::imageops::resize(img, 1000, (img.height() as u64 * 1000 / img.width() as u64).max(1) as u32, image::imageops::FilterType::Triangle)
    } else { img.clone() };
    let media = img.pixels().map(|p| p.0[0] as u64).sum::<u64>() / (img.width() as u64 * img.height() as u64).max(1);
    let limiar = (media as f32 * 0.6) as u8;
    let escuros: Vec<(f32, f32)> = img.enumerate_pixels().filter(|(_, _, p)| p.0[0] < limiar).map(|(x, y, _)| (x as f32, y as f32)).collect();
    if escuros.len() < 200 || escuros.len() > (img.width() * img.height()) as usize / 3 { return None; }
    let h = img.height() as f32 + img.width() as f32 * 0.11;
    let nota = |graus: f32| {
        let t = graus.to_radians().tan();
        let mut faixas = vec![0u32; h as usize * 2 + 2];
        for &(x, y) in &escuros { let k = (y - x * t + h * 0.5) as isize; if k >= 0 && (k as usize) < faixas.len() { faixas[k as usize] += 1; } }
        faixas.windows(2).map(|w| { let d = w[0] as f64 - w[1] as f64; d * d }).sum::<f64>()
    };
    let (melhor, valor) = (-60..=60).map(|i| i as f32 / 10.0).map(|g| (g, nota(g))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    // Sem pico claro (foto, página sem linhas): não mexe.
    Some(if valor > nota(0.0) * 1.15 { melhor } else { 0.0 })
}

/// Quase nenhum ponto com cor: diferença entre canais acima de 40 em no máximo 1 a cada 10 mil.
fn quase_cinza(img: &image::RgbImage) -> bool {
    let total = (img.width() as usize * img.height() as usize).max(1);
    let coloridos = img.pixels().filter(|p| {
        let [r, g, b] = p.0.map(i16::from);
        (r - g).abs().max((g - b).abs()).max((r - b).abs()) > 40
    }).count();
    coloridos * 10_000 <= total
}

/// Para a tarja: pinta de preto os retângulos (pixels, origem no alto à
/// esquerda) e regrava em JPEG de qualidade 90.
pub fn apagar_pixels_jpeg(img: featherpdf_core::ImagemCrua<'_>, retangulos: &[[u32; 4]]) -> Option<(Vec<u8>, u32, u32)> {
    use image::DynamicImage;
    let (w, h) = (img.largura, img.altura);
    let imagem = decodificar(img)?;
    // Os retângulos vêm do /Width e /Height do PDF: com o JPEG de outro tamanho o preto cairia no lugar
    // errado. `None` faz a tarja trocar a imagem inteira.
    if (imagem.width(), imagem.height()) != (w, h) { return None; }
    let imagem = match imagem {
        DynamicImage::ImageLuma8(mut i) => { for r in retangulos { pintar(&mut i, *r, image::Luma([0])); } DynamicImage::ImageLuma8(i) }
        DynamicImage::ImageRgb8(mut i) => { for r in retangulos { pintar(&mut i, *r, image::Rgb([0, 0, 0])); } DynamicImage::ImageRgb8(i) }
        _ => return None,
    };
    em_jpeg(imagem)
}

/// Página escaneada com o papel acinzentado: estica os níveis para o papel virar branco
/// e a tinta preta (ponto branco no percentil 90 do brilho, ponto preto no 2).
/// `None` quando a imagem não tem contraste para isso (foto escura, imagem lisa).
pub fn clarear_fundo_jpeg(img: featherpdf_core::ImagemCrua<'_>) -> Option<(Vec<u8>, u32, u32)> {
    let mut imagem = decodificar(img)?;
    let brilho = imagem.to_luma8();
    let (preto, branco) = niveis_do_papel(brilho.as_raw())?;
    let mapa: Vec<u8> = (0..=255u32).map(|v| {
        let v = v as f32;
        (((v - preto) / (branco - preto)).clamp(0.0, 1.0) * 255.0).round() as u8
    }).collect();
    match &mut imagem {
        image::DynamicImage::ImageLuma8(i) => i.iter_mut().for_each(|v| *v = mapa[*v as usize]),
        image::DynamicImage::ImageRgb8(i) => i.iter_mut().for_each(|v| *v = mapa[*v as usize]),
        _ => return None,
    }
    em_jpeg(imagem)
}

/// Foto de caderno: tira sombra, pauta e quadriculado e deixa só a tinta (`featherpdf_core::limpar_caderno`).
pub fn limpar_caderno_jpeg(img: featherpdf_core::ImagemCrua<'_>) -> Option<(Vec<u8>, u32, u32)> {
    let mut rgb = decodificar(img)?.to_rgb8();
    let (l, h) = rgb.dimensions();
    if !parece_papel(image::DynamicImage::ImageRgb8(rgb.clone()).to_luma8().as_raw(), l, h) { return None; }
    featherpdf_core::limpar_caderno(&mut rgb, l, h);
    em_jpeg(image::DynamicImage::ImageRgb8(rgb))
}

/// Tira o ruído do scan: mancha escura pequena (até ~0,3 mm de lado) e isolada (nada escuro a ~0,8 mm em volta)
/// vira papel. Ponto final e pingo do "i" ficam: estão colados a uma letra. `None` se não é foto de papel ou se
/// não havia nada a tirar.
pub fn tirar_pontinhos_jpeg(img: featherpdf_core::ImagemCrua<'_>) -> Option<(Vec<u8>, u32, u32)> {
    let mut rgb = decodificar(img)?.to_rgb8();
    let (l, h) = rgb.dimensions();
    let brilho = image::DynamicImage::ImageRgb8(rgb.clone()).to_luma8();
    if !parece_papel(brilho.as_raw(), l, h) { return None; }
    let (preto, branco) = niveis_do_papel(brilho.as_raw())?;
    let n = tirar_pontinhos(brilho.as_raw(), l, h, (preto + branco) / 2.0, |x, y| rgb.put_pixel(x, y, image::Rgb([branco as u8; 3])));
    if n == 0 { return None; }
    em_jpeg(image::DynamicImage::ImageRgb8(rgb))
}

/// As manchas apagáveis de `brilho` (escuro = abaixo de `limiar`), passadas ponto a ponto para `apagar`.
/// A escala vem do lado menor da imagem (A4 a 300 dpi ≈ 2480 px ⇒ 2,5). Devolve quantas manchas.
fn tirar_pontinhos(brilho: &[u8], l: u32, h: u32, limiar: f32, mut apagar: impl FnMut(u32, u32)) -> usize {
    let escala = (l.min(h) as f32 / 1000.0).max(1.0);
    let (area_max, raio) = ((escala * escala * 2.0).ceil() as usize, (escala * 4.0).ceil() as i64);
    let escuro = |x: i64, y: i64| x >= 0 && y >= 0 && x < l as i64 && y < h as i64 && (brilho[(y * l as i64 + x) as usize] as f32) < limiar;
    let mut visto = vec![false; (l * h) as usize];
    let mut n = 0;
    for y0 in 0..h as i64 {
        for x0 in 0..l as i64 {
            let i = (y0 * l as i64 + x0) as usize;
            if visto[i] || !escuro(x0, y0) { continue; }
            // A mancha toda (vizinhança de 8). Mancha enorme (texto) também é percorrida inteira, uma vez só.
            let (mut pilha, mut mancha) = (vec![(x0, y0)], Vec::new());
            visto[i] = true;
            while let Some((x, y)) = pilha.pop() {
                mancha.push((x, y));
                for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if escuro(nx, ny) { let k = (ny * l as i64 + nx) as usize; if !visto[k] { visto[k] = true; pilha.push((nx, ny)); } }
                }
            }
            if mancha.len() > area_max { continue; }
            let (mx0, my0) = mancha.iter().fold((i64::MAX, i64::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
            let (mx1, my1) = mancha.iter().fold((i64::MIN, i64::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
            let isolada = (my0 - raio..=my1 + raio).all(|y| (mx0 - raio..=mx1 + raio).all(|x| !escuro(x, y) || mancha.contains(&(x, y))));
            if isolada {
                for &(x, y) in &mancha { apagar(x as u32, y as u32); }
                n += 1;
            }
        }
    }
    n
}

/// Foto de folha, não foto comum nem logotipo: grande, com contraste e com a maior parte
/// dos pixels perto do branco do papel.
fn parece_papel(brilho: &[u8], largura: u32, altura: u32) -> bool {
    let Some((_, branco)) = niveis_do_papel(brilho) else { return false };
    let claros = brilho.iter().filter(|&&v| v as f32 >= branco - 40.0).count();
    largura.min(altura) >= 500 && claros * 2 >= brilho.len()
}

/// Pontos preto e branco do papel pelo histograma do brilho.
fn niveis_do_papel(brilho: &[u8]) -> Option<(f32, f32)> {
    let mut hist = [0usize; 256];
    for &v in brilho { hist[v as usize] += 1; }
    let total = brilho.len();
    let percentil = |p: f32| {
        let alvo = (total as f32 * p) as usize;
        let mut soma = 0;
        hist.iter().position(|&n| { soma += n; soma > alvo }).unwrap_or(255) as f32
    };
    let (preto, branco) = (percentil(0.02), percentil(0.90));
    (branco - preto >= 40.0).then_some((preto, branco))
}

/// O TIFF cresce na memória: sem o teto da gravação (2 GiB) já no caminho, 200 páginas a 300 dpi
/// só dariam erro no fim, depois de 3–4 GB desenhados.
struct ComTeto(std::io::Cursor<Vec<u8>>);

impl std::io::Write for ComTeto {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if (self.0.get_ref().len() + b.len()) as u64 > politica_gravacao().max_bytes_arquivo {
            return Err(std::io::Error::other("a imagem passa de 2 GB; exporte menos páginas ou com menos dpi"));
        }
        self.0.write(b)
    }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

impl std::io::Seek for ComTeto {
    fn seek(&mut self, p: std::io::SeekFrom) -> std::io::Result<u64> { self.0.seek(p) }
}

/// Um TIFF de várias páginas (Deflate, RGB), uma por chamada de `desenhar`, com o `dpi` gravado
/// para imprimir no tamanho certo. Desenha uma de cada vez; o TIFF comprimido fica na memória até a gravação atômica.
pub fn gravar_tiff(destino: &Path, paginas: &[u32], dpi: u32, mut desenhar: impl FnMut(u32) -> Result<(u32, u32, Vec<u8>), String>) -> Result<(), String> {
    use tiff::encoder::{colortype::RGB8, compression::DeflateLevel, Compression, Rational, TiffEncoder};
    let erro = |e: tiff::TiffError| format!("{}: {e}", destino.display());
    let mut bytes = ComTeto(std::io::Cursor::new(Vec::new()));
    let mut tiff = TiffEncoder::new(&mut bytes).map_err(erro)?.with_compression(Compression::Deflate(DeflateLevel::Balanced));
    for &n in paginas {
        let (l, a, rgba) = desenhar(n)?;
        let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut img = tiff.new_image::<RGB8>(l, a).map_err(erro)?;
        img.resolution(tiff::tags::ResolutionUnit::Inch, Rational { n: dpi, d: 1 });
        img.write_data(&rgb).map_err(erro)?;
    }
    drop(tiff);
    gravar_atomico(destino, bytes.0.get_ref()).map_err(|e| format!("Erro ao salvar a imagem: {e}"))
}

/// Teto de páginas de um TIFF lido (o arquivo pode vir de qualquer lugar).
const MAX_PAGINAS_TIFF: usize = 1000;

/// Cada página de um TIFF (scanner costuma gravar um arquivo de várias páginas) em RGB de 8 bits:
/// `(largura, altura, rgb)`. Preto e branco (fax/G4), cinza, RGB, CMYK; transparência vai sobre branco.
pub fn paginas_tiff(bytes: &[u8]) -> Result<Vec<(u32, u32, Vec<u8>)>, String> {
    use tiff::{decoder::{Decoder, DecodingResult}, ColorType};
    let erro = |e: tiff::TiffError| format!("Não consegui ler o TIFF: {e}");
    let mut d = Decoder::new(std::io::Cursor::new(bytes)).map_err(erro)?;
    let mut paginas = Vec::new();
    // Tetos em pixels antes de decodificar: um fax G4 de 60000×30000 passa pelo limite do decodificador
    // (1 bit por pixel) e viraria 5 GB em RGB; o arquivo todo fica na memória até virar PDF.
    const MAX_PIXELS_PAGINA: usize = 150_000_000;
    const MAX_PIXELS_TOTAL: usize = 600_000_000;
    let mut total = 0usize;
    loop {
        let (l, a) = d.dimensions().map_err(erro)?;
        let cor = d.colortype().map_err(erro)?;
        let n = l as usize * a as usize;
        total += n;
        if n > MAX_PIXELS_PAGINA { return Err(format!("Página do TIFF grande demais ({l}×{a} pixels).")); }
        if total > MAX_PIXELS_TOTAL { return Err("TIFF grande demais para converter de uma vez: divida em arquivos menores.".into()); }
        // 16 bits por amostra: fica o byte alto.
        let amostras: Vec<u8> = match d.read_image().map_err(erro)? {
            DecodingResult::U8(v) => v,
            DecodingResult::U16(v) => v.into_iter().map(|x| (x >> 8) as u8).collect(),
            _ => return Err("TIFF com amostras em ponto flutuante ou 32 bits: não suportado.".into()),
        };
        let sobre_branco = |c: u8, alfa: u8| (c as u32 * alfa as u32 / 255 + (255 - alfa as u32)) as u8;
        let mut rgb = Vec::with_capacity(n * 3);
        match cor {
            ColorType::Gray(1) => {
                // Um bit por pixel, cada linha completa o byte; 1 = branco (o decodificador já inverte o WhiteIsZero).
                let por_linha = (l as usize).div_ceil(8);
                for y in 0..a as usize {
                    for x in 0..l as usize {
                        let bit = amostras.get(y * por_linha + x / 8).map_or(1, |b| (b >> (7 - x % 8)) & 1);
                        rgb.extend([if bit == 1 { 255 } else { 0 }; 3]);
                    }
                }
            }
            ColorType::Gray(8 | 16) => for &v in &amostras { rgb.extend([v; 3]) },
            ColorType::GrayA(8 | 16) => for p in amostras.chunks_exact(2) { rgb.extend([sobre_branco(p[0], p[1]); 3]) },
            ColorType::RGB(8 | 16) => rgb = amostras,
            ColorType::RGBA(8 | 16) => for p in amostras.chunks_exact(4) { rgb.extend([sobre_branco(p[0], p[3]), sobre_branco(p[1], p[3]), sobre_branco(p[2], p[3])]) },
            ColorType::CMYK(8 | 16) => for p in amostras.chunks_exact(4) {
                let k = 255 - p[3] as u32;
                rgb.extend([0, 1, 2].map(|i| ((255 - p[i] as u32) * k / 255) as u8));
            },
            outro => return Err(format!("TIFF com cores {outro:?}: ainda não suportado (salve como PNG ou JPG).")),
        }
        if rgb.len() != n * 3 { return Err("TIFF com dados incompletos.".into()); }
        paginas.push((l, a, rgb));
        if !d.more_images() { break; }
        if paginas.len() >= MAX_PAGINAS_TIFF { return Err(format!("TIFF com mais de {MAX_PAGINAS_TIFF} páginas.")); }
        d.next_image().map_err(erro)?;
    }
    Ok(paginas)
}

fn decodificar(img: featherpdf_core::ImagemCrua<'_>) -> Option<image::DynamicImage> {
    use image::{DynamicImage, GrayImage, RgbImage};
    Some(if img.jpeg {
        let d = image::load_from_memory_with_format(img.dados, image::ImageFormat::Jpeg).ok()?;
        if img.componentes == 1 { DynamicImage::ImageLuma8(d.to_luma8()) } else { DynamicImage::ImageRgb8(d.to_rgb8()) }
    } else if img.componentes == 3 {
        DynamicImage::ImageRgb8(RgbImage::from_raw(img.largura, img.altura, img.dados.to_vec())?)
    } else {
        DynamicImage::ImageLuma8(GrayImage::from_raw(img.largura, img.altura, img.dados.to_vec())?)
    })
}

fn em_jpeg(imagem: image::DynamicImage) -> Option<(Vec<u8>, u32, u32)> {
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode_image(&imagem).ok()?;
    Some((jpeg, imagem.width(), imagem.height()))
}

fn pintar<P: image::Pixel>(i: &mut image::ImageBuffer<P, Vec<P::Subpixel>>, [x0, y0, x1, y1]: [u32; 4], cor: P) {
    for y in y0..y1.min(i.height()) { for x in x0..x1.min(i.width()) { i.put_pixel(x, y, cor); } }
}

/// O PDF do hayro, trocado por um novo sobre os mesmos bytes depois de muitas páginas: ele guarda para sempre o conteúdo
/// aberto de cada página que desenhou.
struct Leitor {
    pdf: std::sync::RwLock<std::sync::Arc<hayro::hayro_syntax::Pdf>>,
    /// As páginas desenhadas desde a última troca.
    desenhadas: std::sync::Mutex<std::collections::HashSet<u32>>,
}

impl Leitor {
    /// Quantas páginas diferentes ele junta antes da troca, que custa reler a estrutura do arquivo.
    const PAGINAS: usize = 100;

    fn novo(pdf: hayro::hayro_syntax::Pdf) -> Self {
        Self { pdf: std::sync::RwLock::new(std::sync::Arc::new(pdf)), desenhadas: Default::default() }
    }

    fn atual(&self) -> std::sync::Arc<hayro::hayro_syntax::Pdf> { self.pdf.read().unwrap_or_else(|e| e.into_inner()).clone() }

    /// O PDF para desenhar `pagina`. Quem ainda desenha pelo anterior fica com ele até acabar.
    fn para_desenhar(&self, pagina: u32) -> std::sync::Arc<hayro::hayro_syntax::Pdf> {
        let mut desenhadas = self.desenhadas.lock().unwrap_or_else(|e| e.into_inner());
        let cheio = desenhadas.len() >= Self::PAGINAS && !desenhadas.contains(&pagina);
        if cheio { desenhadas.clear(); }
        desenhadas.insert(pagina);
        drop(desenhadas);
        let atual = self.atual();
        if !cheio { return atual; }
        match hayro::hayro_syntax::Pdf::new(atual.data().clone()) {
            Ok(novo) => {
                let novo = std::sync::Arc::new(novo);
                *self.pdf.write().unwrap_or_else(|e| e.into_inner()) = novo.clone();
                novo
            }
            Err(_) => atual,
        }
    }
}

/// PDF já interpretado pelo Hayro, para desenhar as páginas sem reler o
/// arquivo a cada uma. Clonar é barato (compartilha o documento entre threads). Pode estar
/// se preparando em outra thread (`em_segundo_plano`): quem usar antes espera ficar pronto.
#[derive(Clone)]
pub struct Visualizador {
    pdf: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<Leitor>>>,
    /// Giro só da vista (0, 90, 180 ou 270, horário), somado ao /Rotate de cada página.
    giro: u16,
}

impl std::fmt::Debug for Visualizador {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Sem esperar: o Debug pode rodar na thread da tela.
        match self.pdf.get() { Some(p) => write!(f, "Visualizador({} páginas)", p.atual().pages().len()), None => write!(f, "Visualizador(preparando)") }
    }
}

/// Página desenhada em RGBA (fundo branco, opaco), pronta para a tela.
#[derive(Debug, Clone)]
pub struct PaginaRaster {
    pub largura: u32,
    pub altura: u32,
    pub rgba: Vec<u8>,
}

/// Um pedido de desenhador à espera: os bytes do mais novo e as vistas que ele vai preencher.
struct Trabalho {
    bytes: Box<dyn FnOnce() -> Result<Vec<u8>, String> + Send>,
    celulas: Vec<std::sync::Arc<std::sync::OnceLock<std::sync::Arc<Leitor>>>>,
    avisos: Vec<std::sync::mpsc::Sender<Result<(), String>>>,
    anterior: Visualizador,
}

/// O pedido à espera e se a thread que prepara está viva (os dois sob a mesma trava).
static FILA: std::sync::Mutex<(Option<Trabalho>, bool)> = std::sync::Mutex::new((None, false));

fn preparar_na_fila() {
    loop {
        let Some(t) = ({
            let mut fila = FILA.lock().unwrap_or_else(|e| e.into_inner());
            let t = fila.0.take();
            if t.is_none() { fila.1 = false; }
            t
        }) else { return };
        // As vistas são preenchidas em qualquer caso (até em pânico), senão quem espera trava para sempre.
        let Trabalho { bytes, celulas, avisos, anterior } = t;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| bytes().and_then(Visualizador::novo)))
            .unwrap_or_else(|_| Err("Falha ao preparar o desenho das páginas.".into()));
        let (pdf, r) = match r { Ok(v) => (v.pdf.wait().clone(), Ok(())), Err(e) => (anterior.pdf.wait().clone(), Err(e)) };
        for c in celulas { let _ = c.set(pdf.clone()); }
        for a in avisos { let _ = a.send(r.clone()); }
    }
}

impl Visualizador {
    pub fn novo(bytes: Vec<u8>) -> Result<Self, String> {
        let pdf = hayro::hayro_syntax::Pdf::new(bytes)
            .map_err(|e| format!("Não foi possível interpretar o PDF para desenhar: {e:?}"))?;
        Ok(Self::pronto(pdf))
    }

    fn pronto(pdf: hayro::hayro_syntax::Pdf) -> Self {
        Self { pdf: std::sync::Arc::new(std::sync::OnceLock::from(std::sync::Arc::new(Leitor::novo(pdf)))), giro: 0 }
    }

    fn doc(&self) -> std::sync::Arc<hayro::hayro_syntax::Pdf> { self.pdf.wait().atual() }

    /// O mesmo documento desenhado girado `graus` (múltiplo de 90, horário) só na tela: o arquivo não muda.
    pub fn girado(&self, graus: i64) -> Self { Self { pdf: self.pdf.clone(), giro: graus.rem_euclid(360) as u16 / 90 * 90 } }

    /// Interpreta em outra thread os bytes que `bytes` devolver e já volta: num PDF grande isso
    /// leva segundos, e a janela não para. Quem usar antes espera ficar pronto. Se falhar, fica o
    /// desenho de `anterior`, e o erro chega pelo canal devolvido.
    ///
    /// Um trabalho por vez, e só o mais novo espera a vez: segurar Ctrl+Z num PDF de 200 MB não
    /// junta 30 cópias na memória. O pedido que fica para trás recebe o desenho do mais novo.
    pub fn em_segundo_plano(anterior: &Self, bytes: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static)
        -> (Self, std::sync::mpsc::Receiver<Result<(), String>>)
    {
        let celula = std::sync::Arc::new(std::sync::OnceLock::new());
        let (aviso, recebe) = std::sync::mpsc::channel();
        let mut fila = FILA.lock().unwrap_or_else(|e| e.into_inner());
        let trabalho = match fila.0.take() {
            // O que esperava é jogado fora (e a cópia dele com ele); a vista dele fica com a do novo.
            // O `anterior` dele é o mais antigo, já pronto ou em preparo: esperar pelo do novo travaria.
            Some(mut velho) => { velho.bytes = Box::new(bytes); velho.celulas.push(celula.clone()); velho.avisos.push(aviso); velho }
            None => Trabalho { bytes: Box::new(bytes), celulas: vec![celula.clone()], avisos: vec![aviso], anterior: anterior.clone() },
        };
        fila.0 = Some(trabalho);
        if !fila.1 {
            fila.1 = true;
            std::thread::spawn(preparar_na_fila);
        }
        (Self { pdf: celula, giro: 0 }, recebe)
    }

    /// Lê o arquivo direto do disco: sem a segunda cópia de ~50 MB que `novo(pdf.serializar())`
    /// fazia ao abrir. `None` se o hayro não ler o arquivo como está (cifrado, quebrado) ou contar
    /// outras páginas: aí vale a cópia regravada pelo lopdf.
    pub fn do_arquivo(caminho: &Path, paginas: u32) -> Option<Self> {
        // Copiado, não mapeado: o PDF regerado no mesmo lugar por outro programa (LaTeX, Typst, um
        // script) muda de tamanho e o mapa derrubava o app (SIGBUS); o mesmo valia para pendrive
        // arrancado e para o rename do Ctrl+S no Windows.
        let bytes = std::fs::read(caminho).ok()?;
        let pdf = hayro::hayro_syntax::Pdf::new(std::sync::Arc::new(bytes)).ok()?;
        (pdf.pages().len() as u32 == paginas).then(|| Self::pronto(pdf))
    }

    pub fn total_paginas(&self) -> u32 { self.doc().pages().len() as u32 }

    /// Esvazia o cache de imagens do desenho (até 256 MB, comum a todos os documentos abertos).
    /// As imagens das páginas à vista são lidas de novo no próximo desenho.
    pub fn liberar_imagens() { hayro::liberar_caches(); }

    /// Tamanho de cada página em pontos, já com o giro aplicado.
    pub fn tamanhos(&self) -> Vec<(f32, f32)> {
        self.doc().pages().iter().map(|p| p.render_dimensions()).map(|(l, a)| if self.giro % 180 == 0 { (l, a) } else { (a, l) }).collect()
    }

    /// Desenha a página (começando em 1). Rodar fora da thread da interface.
    pub fn desenhar(&self, pagina: u32, escala: f32) -> Result<PaginaRaster, String> {
        Self::raster(self.pixmap(pagina, escala, None)?)
    }

    /// Como `desenhar`, mas em pedaços colados: exportar uma A1 a 300 dpi (9933×7016) passa do
    /// limite de um desenho só. Teto de 150 MP (~600 MB) para não derrubar o app.
    pub fn desenhar_grande(&self, pagina: u32, escala: f32) -> Result<PaginaRaster, String> {
        let (pl, pa) = *self.tamanhos().get(pagina.saturating_sub(1) as usize).ok_or("A página pedida não existe.")?;
        let (l, a) = ((pl * escala) as u32, (pa * escala) as u32);
        if l as u64 * a as u64 <= 20_000_000 && l <= 8000 && a <= 8000 { return self.desenhar(pagina, escala); }
        if l as u64 * a as u64 > 150_000_000 { return Err("Pagina grande demais para esta resolucao; escolha menos dpi.".into()); }
        const LADO: u32 = 4000;
        let mut rgba = vec![0u8; l as usize * a as usize * 4];
        for y0 in (0..a).step_by(LADO as usize) {
            for x0 in (0..l).step_by(LADO as usize) {
                let p = self.desenhar_trecho(pagina, escala, [x0, y0, LADO.min(l - x0), LADO.min(a - y0)])?;
                for y in 0..p.altura.min(a - y0) {
                    let n = p.largura.min(l - x0) as usize * 4;
                    let de = (y * p.largura) as usize * 4;
                    let para = (((y0 + y) * l + x0) as usize) * 4;
                    rgba[para..para + n].copy_from_slice(&p.rgba[de..de + n]);
                }
            }
        }
        Ok(PaginaRaster { largura: l, altura: a, rgba })
    }

    /// A página (começando em 1) em SVG vetorial: texto, traços e imagens como no PDF.
    pub fn svg(&self, pagina: u32) -> Result<String, String> {
        let doc = self.doc();
        let p = pagina.checked_sub(1).and_then(|i| doc.pages().get(i as usize))
            .ok_or_else(|| "A página pedida não existe.".to_string())?;
        let cache = hayro_svg::RenderCache::new();
        Ok(hayro_svg::convert(p, &cache, &hayro::hayro_interpret::InterpreterSettings::default(), &hayro_svg::SvgRenderSettings::default()))
    }

    /// Desenha só o trecho `[x, y, largura, altura]`, em pixels da página inteira
    /// já na escala: zoom alto numa página grande não cabe num desenho só.
    pub fn desenhar_trecho(&self, pagina: u32, escala: f32, trecho: [u32; 4]) -> Result<PaginaRaster, String> {
        Self::raster(self.pixmap(pagina, escala, Some(trecho))?)
    }

    fn raster(raster: hayro::vello_cpu::Pixmap) -> Result<PaginaRaster, String> {
        let (largura, altura) = (raster.width() as u32, raster.height() as u32);
        // Fundo branco opaco: o RGBA pré-multiplicado é igual ao comum, e os pixels saem sem cópia.
        Ok(PaginaRaster { largura, altura, rgba: raster.take_rgba8(hayro::vello_cpu::peniko::ImageAlphaType::AlphaPremultiplied) })
    }

    fn pixmap(&self, pagina: u32, escala: f32, trecho: Option<[u32; 4]>) -> Result<hayro::vello_cpu::Pixmap, String> {
        use hayro::hayro_interpret::util::TransformExt;
        use hayro::hayro_interpret::InterpreterSettings;
        use hayro::kurbo::Affine;
        use hayro::vello_cpu::color::palette::css::WHITE;
        use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
        use hayro::{render_into, RenderCache, RenderSettings};

        if !escala.is_finite() || !(0.1..=16.0).contains(&escala) {
            return Err("Zoom deve estar entre 10% e 1600%.".into());
        }
        let indice = pagina.checked_sub(1)
            .ok_or_else(|| "Pagina deve ser maior que zero.".to_string())? as usize;
        let doc = self.pdf.wait().para_desenhar(pagina);
        let pagina = doc.pages().get(indice)
            .ok_or_else(|| "A página pedida não existe.".to_string())?;

        let (largura, altura) = pagina.render_dimensions();
        let (w, h) = ((largura * escala) as f64, (altura * escala) as f64);
        // Giro da vista: a página desenhada inteira gira em volta do canto e volta para dentro do quadro.
        let giro = match self.giro { 90 => Affine::translate((h, 0.0)), 180 => Affine::translate((w, h)), 270 => Affine::translate((0.0, w)), _ => Affine::IDENTITY }
            * Affine::rotate((self.giro as f64).to_radians());
        let (largura, altura) = if self.giro % 180 == 0 { (largura, altura) } else { (altura, largura) };
        let [x, y, l, a] = trecho.unwrap_or([0, 0, (largura * escala) as u32, (altura * escala) as u32]);
        // Defesa contra paginas com dimensoes absurdas ou consumo exagerado de memoria.
        if l < 1 || a < 1 || l > 8000 || a > 8000 || l as u64 * a as u64 > 20_000_000 {
            return Err("Pagina muito grande para renderizar neste zoom.".into());
        }

        let cache = RenderCache::new();
        // Trecho grande (zoom alto) com 4 threads; desenho pequeno (miniatura) não compensa o custo de dividir.
        let threads = if l as u64 * a as u64 >= 1_000_000 { 4 } else { 0 };
        let mut ctx = RenderContext::new_with(l as u16, a as u16, hayro::vello_cpu::RenderSettings { num_threads: threads, ..Default::default() });
        let transform = Affine::translate((-(x as f64), -(y as f64))) * giro
            * Affine::scale(escala as f64) * pagina.initial_transform(true).to_kurbo();
        render_into(pagina, &cache, &InterpreterSettings::default(), &RenderSettings::default(), &mut ctx, transform);
        ctx.flush();
        let mut pixmap = Pixmap::new(ctx.width(), ctx.height());
        ctx.render_with(&mut pixmap, &mut Resources::default(),
            RasterizerSettings { target_init: TargetInit::Clear(WHITE), ..Default::default() });
        Ok(pixmap)
    }
}

/// Grava as tabelas achadas como `.xlsx`: cada coluna no tipo escolhido (data, número,
/// moeda); a célula que não se lê no tipo fica como texto, com fundo vermelho claro.
/// `uma_aba`: todas empilhadas numa aba só, cada uma com o título por cima.
pub fn gravar_tabelas_xlsx(tabelas: &[featherpdf_core::TabelaPdf], uma_aba: bool, destino: &Path) -> Result<(), String> {
    use featherpdf_core::{ler_valor, Valor};
    use rust_xlsxwriter::{Color, ExcelDateTime, Format, Workbook};
    let erro = |e: rust_xlsxwriter::XlsxError| format!("Não consegui montar a planilha: {e}");
    let (negrito, data, numero, moeda) = (Format::new().set_bold(), Format::new().set_num_format("dd/mm/yyyy"),
        Format::new().set_num_format("#,##0.##########"), Format::new().set_num_format("\"R$\" #,##0.00"));
    let ruim = Format::new().set_background_color(Color::RGB(0xFDE2E2));
    let mut livro = Workbook::new();
    let mut nomes: Vec<String> = Vec::new();
    let mut linha_atual = 0u32;
    for (i, t) in tabelas.iter().enumerate() {
        if !uma_aba || i == 0 {
            let aba = livro.add_worksheet();
            // Nome da aba: o título (sem os caracteres que o Excel recusa), único, até 31 letras.
            let base: String = if uma_aba { "Tabelas".into() } else if t.titulo.trim().is_empty() { format!("Tabela {}", i + 1) } else {
                t.titulo.chars().filter(|c| !"[]:*?/\\".contains(*c)).take(28).collect::<String>().trim().to_string()
            };
            let mut nome = if base.is_empty() { format!("Tabela {}", i + 1) } else { base };
            let mut n = 2;
            while nomes.iter().any(|x| x.eq_ignore_ascii_case(&nome)) { nome = format!("{} {n}", nome.chars().take(27).collect::<String>()); n += 1; }
            aba.set_name(&nome).map_err(erro)?;
            nomes.push(nome);
            linha_atual = 0;
        }
        let aba = livro.worksheets_mut().last_mut().ok_or("Planilha sem aba.")?;
        if uma_aba {
            let titulo = if t.titulo.is_empty() { format!("Tabela {} (p. {})", i + 1, t.pagina) } else { t.titulo.clone() };
            aba.write_string_with_format(linha_atual, 0, titulo, &negrito).map_err(erro)?;
            linha_atual += 1;
        }
        for (c, h) in t.cabecalho.iter().enumerate() {
            aba.write_string_with_format(linha_atual, c as u16, h, &negrito).map_err(erro)?;
            aba.set_column_width(c as u16, (h.chars().count().max(10) + 2) as f64).map_err(erro)?;
        }
        linha_atual += 1;
        for l in &t.linhas {
            for (c, v) in l.iter().enumerate() {
                let (lin, col) = (linha_atual, c as u16);
                if v.trim().is_empty() { continue; }
                let tipo = t.tipos.get(c).copied().unwrap_or(featherpdf_core::TipoColuna::Texto);
                match ler_valor(v, tipo) {
                    Some(Valor::Numero(x)) => { aba.write_number_with_format(lin, col, x, &numero).map_err(erro)?; }
                    Some(Valor::Moeda(x)) => { aba.write_number_with_format(lin, col, x, &moeda).map_err(erro)?; }
                    Some(Valor::Data(a, m, d)) => {
                        // Data impossível (31/02) sai como o texto lido, sem derrubar a planilha.
                        match ExcelDateTime::from_ymd(a as u16, m as u8, d as u8) {
                            Ok(dt) => { aba.write_datetime_with_format(lin, col, &dt, &data).map_err(erro)?; }
                            Err(_) => { aba.write_string(lin, col, v).map_err(erro)?; }
                        }
                    }
                    Some(Valor::Texto(_)) => { aba.write_string(lin, col, v).map_err(erro)?; }
                    None => { aba.write_string_with_format(lin, col, v, &ruim).map_err(erro)?; }
                }
            }
            linha_atual += 1;
        }
        linha_atual += 1;
    }
    if tabelas.is_empty() { return Err("Nenhuma tabela para gravar.".into()); }
    let bytes = livro.save_to_buffer().map_err(erro)?;
    gravar_atomico(destino, &bytes).map_err(|e| format!("Erro ao salvar a planilha: {e}"))
}

/// As tabelas em CSV (separador `;`, como o Excel em português): uma depois da outra,
/// com o título e uma linha em branco entre elas.
pub fn tabelas_csv(tabelas: &[featherpdf_core::TabelaPdf]) -> String {
    let campo = |s: &str| {
        // Célula vinda do PDF começando com = + - @ vira fórmula no Excel (`=HYPERLINK(...)`): o ' a deixa texto.
        let formula = s.starts_with(['=', '+', '-', '@']) && !s[1..].chars().all(|c| c.is_ascii_digit() || ".,% ".contains(c));
        let s = if formula { format!("'{s}") } else { s.to_string() };
        if s.contains([';', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let linha = |v: &[String]| v.iter().map(|x| campo(x)).collect::<Vec<_>>().join(";") + "\n";
    let mut saida = String::new();
    for (i, t) in tabelas.iter().enumerate() {
        if tabelas.len() > 1 {
            if i > 0 { saida.push('\n'); }
            saida += &(campo(if t.titulo.is_empty() { "Tabela" } else { &t.titulo }) + "\n");
        }
        saida += &linha(&t.cabecalho);
        for l in &t.linhas { saida += &linha(l); }
    }
    saida
}

/// Grava as páginas em grade como `.xlsx`: uma aba por página, com as larguras,
/// alturas, mesclas, bordas e tamanhos de letra do PDF. As imagens vão como o
/// recorte da página desenhado a ~216 dpi, no mesmo lugar e tamanho.
pub fn gravar_xlsx(pdf: &DocumentoPdf, paginas: &[featherpdf_core::GradePagina], destino: &Path) -> Result<(), String> {
    use rust_xlsxwriter::{Format, FormatBorder, Image, Workbook};
    let erro = |e: rust_xlsxwriter::XlsxError| format!("Não consegui montar a planilha: {e}");
    let px = |pt: f32| (pt * 96.0 / 72.0).round().max(1.0);
    let vis = if paginas.iter().any(|g| !g.imagens.is_empty()) { Some(Visualizador::novo(pdf.serializar()?)?) } else { None };
    let mut livro = Workbook::new();
    for (i, g) in paginas.iter().enumerate() {
        let aba = livro.add_worksheet();
        aba.set_name(format!("Página {}", i + 1)).map_err(erro)?;
        for (c, &l) in g.larguras.iter().enumerate() {
            aba.set_column_width_pixels(c as u16, (l * 96.0 / 72.0).round().clamp(2.0, 4000.0) as u16).map_err(erro)?;
        }
        for (r, &a) in g.alturas.iter().enumerate() {
            aba.set_row_height(r as u32, a.clamp(1.0, 409.0)).map_err(erro)?;
        }
        let bordas: std::collections::HashMap<(usize, usize), [bool; 4]> = g.bordas.iter().map(|&(l, c, b)| ((l, c), b)).collect();
        let com_bordas = |mut f: Format, b: [bool; 4]| {
            let traco = |sim: bool| if sim { FormatBorder::Thin } else { FormatBorder::None };
            f = f.set_border_top(traco(b[0])).set_border_bottom(traco(b[1]));
            f.set_border_left(traco(b[2])).set_border_right(traco(b[3]))
        };
        for (&(l, c), &b) in &bordas {
            aba.write_blank(l as u32, c as u16, &com_bordas(Format::new(), b)).map_err(erro)?;
        }
        for cel in &g.celulas {
            let primeira = bordas.get(&(cel.linha, cel.coluna)).copied().unwrap_or_default();
            let ultima = bordas.get(&(cel.linha, cel.ate_coluna)).copied().unwrap_or_default();
            let mut f = com_bordas(Format::new(), [primeira[0], primeira[1], primeira[2], ultima[3]])
                .set_font_size(cel.tamanho.clamp(4.0, 72.0));
            if cel.negrito { f = f.set_bold(); }
            if cel.ate_coluna > cel.coluna {
                aba.merge_range(cel.linha as u32, cel.coluna as u16, cel.linha as u32, cel.ate_coluna as u16, &cel.texto, &f).map_err(erro)?;
            } else {
                aba.write_string_with_format(cel.linha as u32, cel.coluna as u16, &cel.texto, &f).map_err(erro)?;
            }
        }
        let Some(vis) = &vis else { continue };
        for im in &g.imagens {
            // Imagem que não desenha (filtro desconhecido) fica de fora; o resto da planilha sai.
            let Some(png) = recorte_png(vis, pdf, g.pagina, im.caixa) else { continue };
            let imagem = Image::new_from_buffer(&png).map_err(erro)?.set_scale_to_size(px(im.largura), px(im.altura), false);
            aba.insert_image_with_offset(im.linha as u32, im.coluna as u16, &imagem, px(im.dx) as u32, px(im.dy) as u32).map_err(erro)?;
        }
    }
    let bytes = livro.save_to_buffer().map_err(erro)?;
    gravar_atomico(destino, &bytes).map_err(|e| format!("Erro ao salvar a planilha: {e}"))
}

/// Recorte da página (caixa no espaço dela) desenhado a ~216 dpi, em PNG.
fn recorte_png(vis: &Visualizador, pdf: &DocumentoPdf, pagina: u32, caixa: [f32; 4]) -> Option<Vec<u8>> {
    let ([x0, _, _, y1], _) = pdf.geometria(pagina).ok()?;
    let [cx0, cy0, cx1, cy1] = caixa;
    let escala = (3.0f32).min(4000.0 / (cx1 - cx0).max(cy1 - cy0));
    let trecho = [((cx0 - x0) * escala).max(0.0) as u32, ((y1 - cy1) * escala).max(0.0) as u32,
        ((cx1 - cx0) * escala).max(1.0) as u32, ((cy1 - cy0) * escala).max(1.0) as u32];
    vis.pixmap(pagina, escala, Some(trecho)).ok()?.into_png().ok()
}

use featherpdf_core::xml;

/// Grava as páginas em texto corrido como `.docx` (o que o FeatherDocs e o Word
/// abrem): parágrafos com negrito, tamanho, centro e recuo, as imagens no
/// lugar, uma quebra de página entre as páginas do PDF.
pub fn gravar_docx(pdf: &DocumentoPdf, paginas: &[featherpdf_core::PaginaFluxo], destino: &Path) -> Result<(), String> {
    use featherpdf_core::BlocoFluxo;
    use std::fmt::Write as _;
    use std::io::Write as _;
    let twip = |pt: f32| (pt * 20.0).round() as i64;
    let emu = |pt: f32| (pt * 12700.0).round() as i64;
    let vis = if paginas.iter().any(|p| p.blocos.iter().any(|b| matches!(b, BlocoFluxo::Imagem { .. }))) {
        Some(Visualizador::novo(pdf.serializar()?)?)
    } else { None };
    let mut corpo = String::new();
    let mut imagens: Vec<Vec<u8>> = Vec::new();
    for (i, p) in paginas.iter().enumerate() {
        if i > 0 { corpo.push_str(r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#); }
        for b in &p.blocos {
            match b {
                BlocoFluxo::Paragrafo { trechos, tamanho, centro, recuo, primeira } => {
                    let _ = write!(corpo, r#"<w:p><w:pPr><w:spacing w:after="{}"/>"#, twip(tamanho * 0.5));
                    if *centro { corpo.push_str(r#"<w:jc w:val="center"/>"#); }
                    else if *recuo > 1.0 || primeira.abs() > 1.0 {
                        let primeira = if *primeira >= 0.0 { format!(r#" w:firstLine="{}""#, twip(*primeira)) } else { format!(r#" w:hanging="{}""#, twip(-primeira)) };
                        let _ = write!(corpo, r#"<w:ind w:left="{}"{primeira}/>"#, twip(recuo.max(0.0)));
                    }
                    corpo.push_str("</w:pPr>");
                    for (t, negrito) in trechos {
                        let _ = write!(corpo, r#"<w:r><w:rPr>{}<w:sz w:val="{}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
                            if *negrito { "<w:b/>" } else { "" }, (tamanho * 2.0).round() as i64, xml(t));
                    }
                    corpo.push_str("</w:p>");
                }
                BlocoFluxo::Tabela { recuo, celulas } => {
                    let total: i64 = celulas.iter().map(|c| twip(c.largura)).sum();
                    let linha = r#"w:val="single" w:sz="4" w:space="0" w:color="000000""#;
                    let _ = write!(corpo, r#"<w:tbl><w:tblPr><w:tblW w:w="{total}" w:type="dxa"/><w:tblInd w:w="{}" w:type="dxa"/><w:tblBorders><w:top {linha}/><w:left {linha}/><w:bottom {linha}/><w:right {linha}/><w:insideV {linha}/></w:tblBorders><w:tblLayout w:type="fixed"/><w:tblCellMar><w:left w:w="40" w:type="dxa"/><w:right w:w="40" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#,
                        twip(recuo.max(0.0)));
                    for c in celulas { let _ = write!(corpo, r#"<w:gridCol w:w="{}"/>"#, twip(c.largura)); }
                    corpo.push_str("</w:tblGrid><w:tr>");
                    for c in celulas {
                        let _ = write!(corpo, r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>"#, twip(c.largura));
                        // Toda célula precisa de pelo menos um parágrafo.
                        if c.paragrafos.is_empty() { corpo.push_str("<w:p/>"); }
                        for (trechos, tamanho) in &c.paragrafos {
                            corpo.push_str(r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr>"#);
                            for (t, negrito) in trechos {
                                let _ = write!(corpo, r#"<w:r><w:rPr>{}<w:sz w:val="{}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
                                    if *negrito { "<w:b/>" } else { "" }, (tamanho * 2.0).round().max(8.0) as i64, xml(t));
                            }
                            corpo.push_str("</w:p>");
                        }
                        corpo.push_str("</w:tc>");
                    }
                    corpo.push_str("</w:tr></w:tbl>");
                }
                BlocoFluxo::Imagem { caixa, recuo } => {
                    let Some(png) = vis.as_ref().and_then(|v| recorte_png(v, pdf, p.pagina, *caixa)) else { continue };
                    imagens.push(png);
                    let n = imagens.len();
                    let (cx, cy) = (emu(caixa[2] - caixa[0]), emu(caixa[3] - caixa[1]));
                    let _ = write!(corpo, concat!(
                        r#"<w:p><w:pPr><w:ind w:left="{}"/></w:pPr><w:r><w:drawing><wp:inline><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{n}" name="Imagem {n}"/>"#,
                        r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic>"#,
                        r#"<pic:nvPicPr><pic:cNvPr id="{n}" name="imagem{n}.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
                        r#"<pic:blipFill><a:blip r:embed="rImg{n}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
                        r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
                        r#"</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#),
                        twip(recuo.max(0.0)), cx = cx, cy = cy, n = n);
                }
            }
        }
    }
    let primeira = paginas.first().cloned().unwrap_or_default();
    let [me, mc, md, mb] = primeira.margens;
    let _ = write!(corpo, r#"<w:sectPr><w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr>"#,
        twip(primeira.largura.max(72.0)), twip(primeira.altura.max(72.0)), twip(mc), twip(md), twip(mb), twip(me));
    let documento = format!(concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" "#,
        r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
        r#"xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
        r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
        r#"xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>{}</w:body></w:document>"#), corpo);
    let mut relacoes = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
    for n in 1..=imagens.len() {
        let _ = write!(relacoes, r#"<Relationship Id="rImg{n}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/imagem{n}.png"/>"#);
    }
    relacoes.push_str("</Relationships>");
    let arquivos: Vec<(String, Vec<u8>)> = [
        ("[Content_Types].xml".to_string(), concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
            r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>"#,
            r#"<Default Extension="png" ContentType="image/png"/>"#,
            r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).as_bytes().to_vec()),
        ("_rels/.rels".to_string(), concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
            r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).as_bytes().to_vec()),
        ("word/document.xml".to_string(), documento.into_bytes()),
        ("word/_rels/document.xml.rels".to_string(), relacoes.into_bytes()),
    ].into_iter().chain(imagens.into_iter().enumerate().map(|(i, png)| (format!("word/media/imagem{}.png", i + 1), png))).collect();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opcoes = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (nome, bytes) in &arquivos {
        zip.start_file(nome.as_str(), opcoes).and_then(|_| zip.write_all(bytes).map_err(Into::into))
            .map_err(|e| format!("Não consegui montar o documento: {e}"))?;
    }
    let bytes = zip.finish().map_err(|e| format!("Não consegui montar o documento: {e}"))?.into_inner();
    gravar_atomico(destino, &bytes).map_err(|e| format!("Erro ao salvar o documento: {e}"))
}

/// O mesmo texto corrido do .docx em OpenDocument (.odt), para LibreOffice e afins.
pub fn gravar_odt(pdf: &DocumentoPdf, paginas: &[featherpdf_core::PaginaFluxo], destino: &Path) -> Result<(), String> {
    use featherpdf_core::BlocoFluxo;
    use std::fmt::Write as _;
    use std::io::Write as _;
    let vis = if paginas.iter().any(|p| p.blocos.iter().any(|b| matches!(b, BlocoFluxo::Imagem { .. }))) {
        Some(Visualizador::novo(pdf.serializar()?)?)
    } else { None };
    let trechos_em = |saida: &mut String, trechos: &[(String, bool)]| for (t, negrito) in trechos {
        if *negrito { let _ = write!(saida, r#"<text:span text:style-name="Negrito">{}</text:span>"#, xml(t)); }
        else { saida.push_str(&xml(t)); }
    };
    // Um estilo automático por parágrafo, coluna e tabela (o LibreOffice junta os iguais ao salvar).
    let (mut estilos, mut corpo) = (String::new(), String::new());
    let mut imagens: Vec<Vec<u8>> = Vec::new();
    let mut k = 0;
    for (i, p) in paginas.iter().enumerate() {
        if i > 0 { corpo.push_str(r#"<text:p text:style-name="Quebra"/>"#); }
        for b in &p.blocos {
            k += 1;
            match b {
                BlocoFluxo::Paragrafo { trechos, tamanho, centro, recuo, primeira } => {
                    let alinhamento = if *centro { r#" fo:text-align="center""# } else { "" };
                    let (recuo, primeira) = if *centro { (0.0, 0.0) } else { (recuo.max(0.0), *primeira) };
                    let _ = write!(estilos, r#"<style:style style:name="P{k}" style:family="paragraph"><style:paragraph-properties fo:margin-left="{recuo:.1}pt" fo:text-indent="{primeira:.1}pt" fo:margin-bottom="{:.1}pt"{alinhamento}/><style:text-properties fo:font-size="{tamanho:.1}pt"/></style:style>"#, tamanho * 0.5);
                    let _ = write!(corpo, r#"<text:p text:style-name="P{k}">"#);
                    trechos_em(&mut corpo, trechos);
                    corpo.push_str("</text:p>");
                }
                BlocoFluxo::Tabela { recuo, celulas } => {
                    let total: f32 = celulas.iter().map(|c| c.largura).sum();
                    let _ = write!(estilos, r#"<style:style style:name="Tab{k}" style:family="table"><style:table-properties style:width="{total:.1}pt" fo:margin-left="{:.1}pt" table:align="left"/></style:style>"#, recuo.max(0.0));
                    let _ = write!(corpo, r#"<table:table table:style-name="Tab{k}">"#);
                    for (j, c) in celulas.iter().enumerate() {
                        let _ = write!(estilos, r#"<style:style style:name="Col{k}_{j}" style:family="table-column"><style:table-column-properties style:column-width="{:.1}pt"/></style:style>"#, c.largura);
                        let _ = write!(corpo, r#"<table:table-column table:style-name="Col{k}_{j}"/>"#);
                    }
                    corpo.push_str("<table:table-row>");
                    for c in celulas {
                        corpo.push_str(r#"<table:table-cell table:style-name="Celula" office:value-type="string">"#);
                        if c.paragrafos.is_empty() { corpo.push_str("<text:p/>"); }
                        for (trechos, tamanho) in &c.paragrafos {
                            k += 1;
                            let _ = write!(estilos, r#"<style:style style:name="P{k}" style:family="paragraph"><style:text-properties fo:font-size="{:.1}pt"/></style:style>"#, tamanho.max(4.0));
                            let _ = write!(corpo, r#"<text:p text:style-name="P{k}">"#);
                            trechos_em(&mut corpo, trechos);
                            corpo.push_str("</text:p>");
                        }
                        corpo.push_str("</table:table-cell>");
                    }
                    corpo.push_str("</table:table-row></table:table>");
                }
                BlocoFluxo::Imagem { caixa, recuo } => {
                    let Some(png) = vis.as_ref().and_then(|v| recorte_png(v, pdf, p.pagina, *caixa)) else { continue };
                    imagens.push(png);
                    let n = imagens.len();
                    let _ = write!(estilos, r#"<style:style style:name="P{k}" style:family="paragraph"><style:paragraph-properties fo:margin-left="{:.1}pt"/></style:style>"#, recuo.max(0.0));
                    let _ = write!(corpo, r#"<text:p text:style-name="P{k}"><draw:frame draw:name="Imagem {n}" text:anchor-type="as-char" svg:width="{:.1}pt" svg:height="{:.1}pt"><draw:image xlink:href="Pictures/imagem{n}.png" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/></draw:frame></text:p>"#,
                        caixa[2] - caixa[0], caixa[3] - caixa[1]);
                }
            }
        }
    }
    let espacos = concat!(
        r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" "#,
        r#"xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" "#,
        r#"xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" "#,
        r#"xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" office:version="1.3""#);
    let conteudo = format!(concat!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content {espacos}><office:automatic-styles>"#,
        r#"<style:style style:name="Quebra" style:family="paragraph"><style:paragraph-properties fo:break-before="page"/></style:style>"#,
        r#"<style:style style:name="Negrito" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>"#,
        r#"<style:style style:name="Celula" style:family="table-cell"><style:table-cell-properties fo:padding="2pt" fo:border="0.5pt solid #000000"/></style:style>"#,
        r#"{estilos}</office:automatic-styles><office:body><office:text>{corpo}</office:text></office:body></office:document-content>"#),
        espacos = espacos, estilos = estilos, corpo = corpo);
    let primeira = paginas.first().cloned().unwrap_or_default();
    let [me, mc, md, mb] = primeira.margens;
    let estilos_doc = format!(concat!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-styles {espacos}><office:automatic-styles>"#,
        r#"<style:page-layout style:name="Pagina"><style:page-layout-properties fo:page-width="{l:.1}pt" fo:page-height="{a:.1}pt" "#,
        r#"fo:margin-top="{mc:.1}pt" fo:margin-right="{md:.1}pt" fo:margin-bottom="{mb:.1}pt" fo:margin-left="{me:.1}pt"/></style:page-layout></office:automatic-styles>"#,
        r#"<office:master-styles><style:master-page style:name="Standard" style:page-layout-name="Pagina"/></office:master-styles></office:document-styles>"#),
        espacos = espacos, l = primeira.largura.max(72.0), a = primeira.altura.max(72.0), mc = mc, md = md, mb = mb, me = me);
    let mut manifesto = String::from(concat!(
        r#"<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3">"#,
        r#"<manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.text"/>"#,
        r#"<manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="styles.xml" manifest:media-type="text/xml"/>"#));
    for n in 1..=imagens.len() { let _ = write!(manifesto, r#"<manifest:file-entry manifest:full-path="Pictures/imagem{n}.png" manifest:media-type="image/png"/>"#); }
    manifesto.push_str("</manifest:manifest>");
    let erro = |e: zip::result::ZipError| format!("Não consegui montar o documento: {e}");
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    // O `mimetype` vem primeiro e sem compressão: é como os programas reconhecem o ODF.
    zip.start_file("mimetype", zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).map_err(erro)?;
    zip.write_all(b"application/vnd.oasis.opendocument.text").map_err(|e| erro(e.into()))?;
    let opcoes = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let arquivos = [("content.xml".to_string(), conteudo.into_bytes()), ("styles.xml".into(), estilos_doc.into_bytes()), ("META-INF/manifest.xml".into(), manifesto.into_bytes())]
        .into_iter().chain(imagens.into_iter().enumerate().map(|(i, png)| (format!("Pictures/imagem{}.png", i + 1), png)));
    for (nome, bytes) in arquivos {
        zip.start_file(nome.as_str(), opcoes).map_err(erro)?;
        zip.write_all(&bytes).map_err(|e| erro(e.into()))?;
    }
    let bytes = zip.finish().map_err(erro)?.into_inner();
    gravar_atomico(destino, &bytes).map_err(|e| format!("Erro ao salvar o documento: {e}"))
}

/// "MAC … · PC …" para gravar na assinatura, só quando a pessoa pede. Tudo local: o IP público
/// saía por HTTP puro para um serviço de fora (qualquer um no caminho via e trocava).
// shortcut: o MAC só é lido no Linux (/sys/class/net); no Windows a parte do MAC fica de fora.
pub fn dados_do_computador() -> String {
    let mac = std::fs::read_dir("/sys/class/net").ok().and_then(|d| {
        let mut nomes: Vec<_> = d.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n != "lo")).collect();
        nomes.sort();
        nomes.iter().filter_map(|p| std::fs::read_to_string(p.join("address")).ok())
            .map(|m| m.trim().to_string()).find(|m| !m.is_empty() && m != "00:00:00:00:00:00")
    });
    let pc = std::env::var("COMPUTERNAME").ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok()).map(|h| h.trim().to_string()).filter(|h| !h.is_empty());
    [mac.map(|v| format!("MAC {v}")), pc.map(|v| format!("PC {v}"))]
        .into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;

    /// PDF de 2 páginas montado à mão, com a tabela xref certa. `objs` são os corpos dos objetos 1..n.
    fn montar_pdf(objs: &[String]) -> Vec<u8> {
        let mut b = b"%PDF-1.4\n".to_vec();
        let mut pos = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            pos.push(b.len());
            b.extend(format!("{} 0 obj\n{}\nendobj\n", i + 1, o).bytes());
        }
        let xref = b.len();
        b.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
        for p in pos { b.extend(format!("{p:010} 00000 n \n").bytes()); }
        b.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).bytes());
        b
    }

    fn objs_base() -> Vec<String> {
        let conteudo = "BT /F1 18 Tf 72 700 Td (Contrato de teste) Tj ET";
        vec![
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 /MediaBox [0 0 595 842] >>".into(),
            "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".into(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
            format!("<< /Length {} >>\nstream\n{conteudo}\nendstream", conteudo.len()),
            "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".into(),
        ]
    }

    /// Os PDFs estragados de propósito: (nome, bytes).
    fn pdfs_estragados() -> Vec<(&'static str, Vec<u8>)> {
        let base = montar_pdf(&objs_base());
        let com = |i: usize, corpo: &str| { let mut o = objs_base(); o[i] = corpo.into(); montar_pdf(&o) };
        let mut xref_errado = String::from_utf8(base.clone()).unwrap();
        // Todos os deslocamentos da tabela 7 bytes para a frente.
        let ini = xref_errado.find("xref\n").unwrap();
        let tabela: String = xref_errado[ini..].lines().map(|l| match l.strip_suffix(" 00000 n ") {
            Some(n) => format!("{:010} 00000 n \n", n.parse::<usize>().unwrap() + 7), None => format!("{l}\n") }).collect();
        xref_errado.replace_range(ini.., &tabela);
        let mut sem_obj5 = objs_base(); sem_obj5[4] = "null".into();
        let mut v = vec![
            ("truncado no meio", base[..base.len() / 2].to_vec()),
            ("xref com deslocamento errado", xref_errado.into_bytes()),
            ("objeto do conteúdo que falta", montar_pdf(&sem_obj5)),
            ("Length grande demais", com(4, "<< /Length 99999 >>\nstream\nBT /F1 18 Tf 72 700 Td (Contrato) Tj ET\nendstream")),
            ("Length curto demais", com(4, "<< /Length 3 >>\nstream\nBT /F1 18 Tf 72 700 Td (Contrato) Tj ET\nendstream")),
            ("página sem MediaBox", com(1, "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>")),
            ("fonte que não existe", com(3, "<< /Type /Font /Subtype /Type1 /BaseFont /NaoExisteNenhuma /FontDescriptor 99 0 R >>")),
            ("árvore de páginas em ciclo", com(1, "<< /Type /Pages /Kids [3 0 R 2 0 R 6 0 R] /Count 2 /MediaBox [0 0 595 842] >>")),
            ("conteúdo com lixo", com(4, "<< /Length 40 >>\nstream\n((( ]]] Tj Tj BT ET ET q Q Q Q 1 2 3 cm\nendstream")),
            ("só o cabeçalho", b"%PDF-1.7\n".to_vec()),
        ];
        v.push(("sem tabela xref", base[..base.windows(4).position(|w| w == b"xref").unwrap()].to_vec()));
        v
    }

    /// Abrir, desenhar a 1ª página, buscar e salvar um PDF estragado nunca dá pânico nem trava;
    /// quando não dá, sai uma mensagem; o que sai ao salvar reabre com as mesmas páginas.
    #[test]
    fn pdf_estragado_nao_derruba_nem_trava() {
        let pasta = std::env::temp_dir().join(format!("featherpdf-estragados-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        for (nome, bytes) in pdfs_estragados() {
            let caminho = pasta.join(format!("{}.pdf", nome.replace(' ', "_")));
            std::fs::write(&caminho, &bytes).unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            let c = caminho.clone();
            std::thread::spawn(move || {
                let r = std::panic::catch_unwind(|| -> Result<(bool, String), String> {
                    let pdf = abrir(&c)?;
                    let total = pdf.total_paginas();
                    let vis = Visualizador::do_arquivo(&c, total).map_or_else(|| Visualizador::novo(pdf.serializar()?), Ok)?;
                    let desenho = vis.desenhar(1, 0.3).map(|r| r.largura).map_err(|e| format!("desenho: {e}"));
                    let texto = pdf.texto_pagina(1).map(|t| featherpdf_core::achar(&t, "contrato", Default::default()).len());
                    let salvo = pdf.bytes_para_gravar()?;
                    let de_novo = DocumentoPdf::de_bytes(&salvo, None).map(|d| d.total_paginas());
                    assert_eq!(de_novo, Ok(total), "o que sai ao salvar reabre igual");
                    Ok((pdf.reparado(), format!("{total} pág.; desenho {desenho:?}; busca {texto:?}")))
                });
                let _ = tx.send(r.map_err(|_| ()));
            });
            match rx.recv_timeout(std::time::Duration::from_secs(20)) {
                Err(_) => panic!("{nome}: travou"),
                Ok(Err(())) => panic!("{nome}: pânico"),
                Ok(Ok(r)) => {
                    println!("{nome}: {r:?}");
                    // Cortado, tabela estragada ou páginas faltando: abre, mas marcado (Ctrl+S pede outro nome).
                    let reparar = ["truncado no meio", "xref com deslocamento errado", "sem tabela xref", "árvore de páginas em ciclo"].contains(&nome);
                    match r {
                        Ok((reparado, _)) => assert_eq!(reparado, reparar, "{nome}"),
                        Err(e) => assert!(nome == "só o cabeçalho" && e == featherpdf_core::DANIFICADO, "{nome}: {e}"),
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// O limite de tinta: A4 vazia passa, uma linha curta de texto não.
    #[test]
    fn limite_de_tinta_separa_branca_de_uma_linha() {
        let tinta = |pdf: &DocumentoPdf| {
            let r = Visualizador::novo(pdf.serializar().unwrap()).unwrap().desenhar(1, 0.5).unwrap();
            featherpdf_core::tinta(&r.rgba, r.largura, r.altura, [0.05, 0.05, 0.95, 0.95], &[])
        };
        let mut pdf = criar_a4().unwrap();
        assert!(tinta(&pdf) < TINTA_BRANCA);
        pdf.inserir_texto(1, 72.0, 400.0, "Recebido em", 11.0, false, [0.0; 3]).unwrap();
        assert!(tinta(&pdf) > TINTA_BRANCA * 2.0, "{}", tinta(&pdf));
    }

    /// Página só com texto bem claro (sem tinta escura) não sai no fluxo: o conteúdo não está vazio.
    #[test]
    fn fluxo_nao_tira_pagina_de_texto_claro() {
        let mut pdf = criar_a4().unwrap();
        pdf.inserir_texto(1, 72.0, 400.0, "Recebido em", 11.0, false, [0.0; 3]).unwrap();
        pdf.inserir_em_branco(2).unwrap();
        pdf.inserir_texto(2, 72.0, 400.0, "Rascunho", 40.0, false, [0.85; 3]).unwrap();
        let (bytes, _) = executar_fluxo(pdf, &[Bloco::TirarBrancas]).unwrap();
        assert_eq!(DocumentoPdf::de_bytes(&bytes, None).unwrap().total_paginas(), 2);
    }

    /// Página com 12 linhas "de texto" (traços pretos) descendo `graus` para a direita, 800 × 1000.
    pub(crate) fn scan_torto(graus: f32) -> image::GrayImage {
        let mut img = image::GrayImage::from_pixel(800, 1000, image::Luma([255]));
        let t = graus.to_radians().tan();
        for linha in 0..12 { for x in 60..740u32 { for g in 0..8 {
            let y = 120.0 + linha as f32 * 60.0 + x as f32 * t + g as f32;
            if (x / 9) % 5 != 4 { img.put_pixel(x, y as u32, image::Luma([0])); }
        } } }
        img
    }

    #[test]
    fn pontinhos_saem_e_ponto_final_fica() {
        let (l, h) = (1000u32, 1000u32);
        let mut b = vec![255u8; (l * h) as usize];
        let mut pinta = |x: u32, y: u32| b[(y * l + x) as usize] = 0;
        // Uma "letra" (bloco 6×10) com ponto final (1×1) colado; um pontinho solto longe de tudo; uma mancha grande solta.
        for y in 100..110 { for x in 100..106 { pinta(x, y); } }
        pinta(108, 109);
        pinta(500, 500);
        for y in 700..710 { for x in 700..710 { pinta(x, y); } }
        let mut apagados = Vec::new();
        let n = super::tirar_pontinhos(&b, l, h, 128.0, |x, y| apagados.push((x, y)));
        assert_eq!(n, 1, "só o pontinho solto");
        assert_eq!(apagados, vec![(500, 500)]);
    }

    #[test]
    fn endireitar_scan_torto() {
        let img = scan_torto(2.5);
        let (w, h) = img.dimensions();
        let medido = super::inclinacao_cinza(&img).unwrap();
        assert!((medido - 2.5).abs() <= 0.2, "{medido}");
        // Num PDF: o scan ocupa a página; depois de endireitar, a página desenhada mede quase 0.
        let mut pdf = crate::criar_a4().unwrap();
        let rgb: Vec<u8> = img.pixels().flat_map(|p| [p.0[0]; 3]).collect();
        pdf.inserir_imagem(1, [0.0, 0.0, 595.0, 744.0], featherpdf_core::ImagemNova::Pixels { largura: w, altura: h, rgb, alfa: None }).unwrap();
        let feitas = pdf.endireitar(&[1], &super::inclinacao).unwrap();
        assert_eq!(feitas.len(), 1);
        assert!(pdf.endireitar(&[1], &super::inclinacao).unwrap().is_empty(), "a segunda vez não gira de novo");
        let v = crate::Visualizador::novo(pdf.serializar().unwrap()).unwrap();
        let r = v.desenhar(1, 1.0).unwrap();
        let cinza = image::GrayImage::from_fn(r.largura, r.altura, |x, y| { let i = ((y * r.largura + x) * 4) as usize; image::Luma([r.rgba[i]]) });
        let depois = super::inclinacao_cinza(&cinza).unwrap();
        assert!(depois.abs() <= 0.3, "depois de endireitar: {depois}");
        // Scan com transparência (/SMask do mesmo tamanho): a máscara não é escolhida no lugar dele.
        for _ in 0..6 {
            let mut com_alfa = crate::criar_a4().unwrap();
            let rgb: Vec<u8> = img.pixels().flat_map(|p| [p.0[0]; 3]).collect();
            com_alfa.inserir_imagem(1, [0.0, 0.0, 595.0, 744.0], featherpdf_core::ImagemNova::Pixels { largura: w, altura: h, rgb, alfa: Some(vec![255; (w * h) as usize]) }).unwrap();
            assert_eq!(com_alfa.endireitar(&[1], &super::inclinacao).unwrap().len(), 1);
        }
    }

    #[test]
    fn scan_sem_cor_vai_em_cinza_e_caneta_azul_fica() {
        let canais = |dados: Vec<u8>, w: u32, h: u32| {
            let img = featherpdf_core::ImagemCrua { largura: w, altura: h, componentes: 3, jpeg: false, dados: &dados };
            let (jpeg, ..) = super::reamostrar_jpeg(img, w, 85).unwrap();
            image::load_from_memory(&jpeg).unwrap().color().channel_count()
        };
        let (w, h) = (200u32, 100u32);
        // Papel quase branco com texto preto e um leve tom do scanner (diferença de até 12 entre canais).
        let scan: Vec<u8> = (0..w * h).flat_map(|i| { let v = if i % 7 == 0 { 30 } else { 235 }; [v, v + 6, (v + 12).min(255)] }).collect();
        assert_eq!(canais(scan.clone(), w, h), 1, "scan sem cor de verdade vai em cinza");
        let img = featherpdf_core::ImagemCrua { largura: w, altura: h, componentes: 3, jpeg: false, dados: &scan };
        let (jpeg, ..) = super::reamostrar_jpeg_cor(img, w, 85, false).unwrap();
        assert_eq!(image::load_from_memory(&jpeg).unwrap().color().channel_count(), 3, "com a chave desligada fica colorido");
        // O mesmo com um traço de caneta azul (1% dos pontos): fica colorido.
        let mut caneta = scan;
        for i in 0..(w * h / 100) as usize { let k = (i * 97 % (w * h) as usize) * 3; caneta[k..k + 3].copy_from_slice(&[20, 40, 200]); }
        assert_eq!(canais(caneta, w, h), 3, "cor de verdade fica");
        let foto: Vec<u8> = (0..w * h).flat_map(|i| [(i % 256) as u8, (i / 3 % 256) as u8, (i * 7 % 256) as u8]).collect();
        assert_eq!(canais(foto, w, h), 3);
    }

    #[test]
    fn desenhador_em_segundo_plano_ou_fica_o_anterior() {
        let a4 = criar_a4().unwrap();
        let anterior = Visualizador::novo(a4.serializar().unwrap()).unwrap();
        let (vis, t) = Visualizador::em_segundo_plano(&anterior, move || a4.serializar());
        assert_eq!(vis.total_paginas(), 1);
        assert!(t.recv().unwrap().is_ok());
        // Erro (e até pânico): quem espera recebe o desenho anterior, não trava.
        let (vis, t) = Visualizador::em_segundo_plano(&anterior, || Err("quebrou".into()));
        assert_eq!(vis.total_paginas(), 1);
        assert_eq!(t.recv().unwrap(), Err("quebrou".into()));
        let (vis, t) = Visualizador::em_segundo_plano(&anterior, || panic!("pânico"));
        assert_eq!(vis.total_paginas(), 1);
        assert!(t.recv().unwrap().is_err());
        // Vários pedidos seguidos: todos ficam prontos e avisam, sem travar.
        let pedidos: Vec<_> = (0..20).map(|_| { let a4 = criar_a4().unwrap(); Visualizador::em_segundo_plano(&anterior, move || a4.serializar()) }).collect();
        for (vis, t) in pedidos { assert_eq!(vis.total_paginas(), 1); assert!(t.recv().unwrap().is_ok()); }
    }

    #[test]
    fn caderno_so_mexe_em_folha() {
        // Folha: papel claro com linhas de tinta. Foto: degradê. Logotipo: pequeno.
        let folha: Vec<u8> = (0..600 * 800).map(|i| if (i / 600) % 40 == 0 { 30 } else { 200 }).collect();
        let foto: Vec<u8> = (0..600 * 800).map(|i| ((i % 600) * 255 / 600) as u8).collect();
        let logo: Vec<u8> = (0..100 * 100).map(|i| if i % 7 == 0 { 0 } else { 255 }).collect();
        assert!(parece_papel(&folha, 600, 800));
        assert!(!parece_papel(&foto, 600, 800));
        assert!(!parece_papel(&logo, 100, 100));
    }

    #[test]
    fn giro_da_vista_desenha_deitada_sem_mexer_no_arquivo() {
        let mut pdf = criar_a4().unwrap();
        // Marca escura no canto de cima à esquerda.
        pdf.inserir_texto(1, 20.0, 790.0, "MMMM", 40.0, false, [0.0; 3]).unwrap();
        let bytes = pdf.serializar().unwrap();
        let v = Visualizador::novo(bytes.clone()).unwrap();
        // Quadrante (0 = cima/esquerda, 1 = cima/direita, 2 = baixo/esquerda, 3 = baixo/direita) mais escuro.
        let escuro = |r: &PaginaRaster| (0..4).max_by_key(|q| r.rgba.chunks_exact(4).enumerate().filter(|(i, p)| {
            let (x, y) = (*i as u32 % r.largura, *i as u32 / r.largura);
            p[0] < 128 && (x >= r.largura / 2) as usize + 2 * (y >= r.altura / 2) as usize == *q
        }).count()).unwrap();
        let r = v.desenhar(1, 0.25).unwrap();
        assert_eq!(escuro(&r), 0);
        for (graus, canto) in [(90, 1), (180, 3), (270, 2), (-90, 2)] {
            let g = v.girado(graus);
            let d = g.desenhar(1, 0.25).unwrap();
            assert_eq!(escuro(&d), canto, "{graus}°");
            let (l, a) = g.tamanhos()[0];
            assert_eq!(((l * 0.25) as u32, (a * 0.25) as u32), (d.largura, d.altura), "{graus}°");
        }
        // Trecho da vista girada é o pedaço certo do desenho inteiro.
        let g = v.girado(90);
        let (inteiro, t) = (g.desenhar(1, 0.25).unwrap(), g.desenhar_trecho(1, 0.25, [100, 10, 50, 40]).unwrap());
        let px = |r: &PaginaRaster, x: u32, y: u32| r.rgba[((y * r.largura + x) * 4) as usize];
        assert!((0..40).all(|y| (0..50).all(|x| px(&t, x, y).abs_diff(px(&inteiro, 100 + x, 10 + y)) < 40)));
        assert_eq!(v.tamanhos()[0], (595.0, 842.0), "o documento continua em pé");
    }

    #[test]
    fn pagina_grande_sai_em_pedacos_colados() {
        let v = Visualizador::novo(criar_a4().unwrap().serializar().unwrap()).unwrap();
        // A4 a 8× = 4763×6736: passa dos 20 MP de um desenho só.
        let r = v.desenhar_grande(1, 8.0).unwrap();
        assert_eq!((r.largura, r.altura), ((595.0f32 * 8.0) as u32, (842.0f32 * 8.0) as u32));
        assert_eq!(r.rgba.len(), r.largura as usize * r.altura as usize * 4);
        assert!(r.rgba.chunks_exact(4).all(|p| p == [255, 255, 255, 255]), "página em branco sai branca, sem buraco");
    }

    #[test]
    fn desenha_lendo_o_arquivo_do_disco() {
        let destino = std::env::temp_dir().join(format!("featherpdf-teste-mapa-{}.pdf", std::process::id()));
        std::fs::write(&destino, criar_a4().unwrap().serializar().unwrap()).unwrap();
        let v = Visualizador::do_arquivo(&destino, 1).expect("lê o PDF do disco");
        assert!(v.desenhar(1, 0.5).is_ok());
        // Outro programa regerando o PDF no mesmo lugar: com o arquivo mapeado, isto era SIGBUS.
        std::fs::File::options().write(true).open(&destino).unwrap().set_len(0).unwrap();
        assert!(v.desenhar(1, 0.5).is_ok());
        std::fs::write(&destino, criar_a4().unwrap().serializar().unwrap()).unwrap();
        assert!(Visualizador::do_arquivo(&destino, 2).is_none(), "outra contagem de páginas cai na cópia regravada");
        let _ = std::fs::remove_file(&destino);
    }

    #[test]
    fn imagem_grande_lida_em_pedacos_do_disco_sai_igual() {
        // 3000×3000 (36 MB pronta) não cabe na RAM do cache: vai para o arquivo e volta em pedaços.
        let (l, a) = (3000u32, 3000u32);
        let rgb = (0..l * a).flat_map(|i| { let (x, y) = (i % l, i / l); [(x * 255 / l) as u8, (y * 255 / a) as u8, ((x + y) * 255 / (l + a)) as u8] }).collect();
        let mut pdf = criar_a4().unwrap();
        pdf.so_imagens(vec![(featherpdf_core::ImagemNova::Pixels { largura: l, altura: a, rgb, alfa: None }, l, a)],
            featherpdf_core::AjusteImagem::A4).unwrap();
        let v = Visualizador::novo(pdf.serializar().unwrap()).unwrap();
        let inteira = v.desenhar(1, 6.0).unwrap();
        for t in [[500u32, 1500, 900, 700], [2400, 2600, 800, 600], [0, 1200, 600, 500]] {
            let p = v.desenhar_trecho(1, 6.0, t).unwrap();
            let mut ruins = 0;
            for y in 0..t[3] { for x in 0..t[2] {
                let i = (((y + t[1]) * inteira.largura + x + t[0]) * 4) as usize;
                let j = ((y * p.largura + x) * 4) as usize;
                if (0..3).any(|c| inteira.rgba[i + c].abs_diff(p.rgba[j + c]) > 3) { ruins += 1; }
            }}
            assert_eq!(ruins, 0, "trecho {t:?}");
        }
    }

    #[test]
    fn trecho_com_imagem_sai_igual_a_pagina_inteira() {
        // O hayro em vendor/ pula o que cai fora do trecho e guarda a imagem pronta entre um desenho e outro.
        let (l, a) = (400u32, 300u32);
        let rgb = (0..l * a).flat_map(|i| [(i % l) as u8, (i / l) as u8, ((i * 7) % 251) as u8]).collect();
        let mut pdf = criar_a4().unwrap();
        pdf.so_imagens(vec![(featherpdf_core::ImagemNova::Pixels { largura: l, altura: a, rgb, alfa: None }, l, a)],
            featherpdf_core::AjusteImagem::A4).unwrap();
        let v = Visualizador::novo(pdf.serializar().unwrap()).unwrap();
        let inteira = v.desenhar(1, 1.0).unwrap();
        // O segundo trecho já pega a imagem do cache; o terceiro fica numa borda.
        for t in [[100u32, 200, 300, 250], [150, 250, 300, 250], [0, 0, 80, 60]] {
            let p = v.desenhar_trecho(1, 1.0, t).unwrap();
            for y in 0..t[3] { for x in 0..t[2] {
                let i = (((y + t[1]) * inteira.largura + x + t[0]) * 4) as usize;
                let j = ((y * p.largura + x) * 4) as usize;
                assert!((0..3).all(|c| inteira.rgba[i + c].abs_diff(p.rgba[j + c]) <= 2), "trecho {t:?} pixel {x},{y}");
            }}
        }
    }

    #[test]
    fn webp_sem_perda_volta_igual() {
        let destino = std::env::temp_dir().join(format!("featherpdf-teste-{}.webp", std::process::id()));
        let rgba = vec![10, 20, 30, 255, 200, 100, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255];
        gravar_webp(&destino, 2, 2, rgba.clone()).unwrap();
        let lido = image::open(&destino).unwrap().to_rgba8().into_raw();
        let _ = std::fs::remove_file(&destino);
        assert_eq!(lido, rgba);
    }

    #[test]
    fn fotos_saem_com_nome_por_pagina_e_nao_sobrescrevem() {
        use featherpdf_core::ImagemExtraida;
        let pasta = std::env::temp_dir().join(format!("featherpdf-teste-fotos-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let fotos = [
            ImagemExtraida { pagina: 1, largura: 1, altura: 1, componentes: 3, jpeg: true, dados: b"jpeg cru".to_vec() },
            ImagemExtraida { pagina: 1, largura: 2, altura: 1, componentes: 1, jpeg: false, dados: vec![0, 255] },
        ];
        let ler = |i: usize| fotos.get(i).cloned();
        assert_eq!(gravar_fotos(&pasta, "doc", &[1, 1, 1], |i| if i == 2 {
            Some(ImagemExtraida { pagina: 1, largura: 9, altura: 9, componentes: 3, jpeg: false, dados: vec![1] })
        } else { ler(i) }).unwrap(), (2, 1), "a estragada é pulada");
        assert_eq!(std::fs::read(pasta.join("doc - página 1 - foto 1.jpg")).unwrap(), b"jpeg cru");
        let cinza = image::open(pasta.join("doc - página 1 - foto 2.webp")).unwrap().to_rgba8().into_raw();
        assert_eq!(cinza, [0, 0, 0, 255, 255, 255, 255, 255]);
        assert!(gravar_fotos(&pasta, "doc", &[1], ler).is_err(), "não sobrescreve");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn odt_abre_como_zip_com_mimetype_primeiro() {
        use featherpdf_core::{BlocoFluxo, CelulaFluxo, PaginaFluxo};
        let pdf = criar_a4().unwrap();
        let pagina = PaginaFluxo { pagina: 1, largura: 595.0, altura: 842.0, margens: [56.0; 4], blocos: vec![
            BlocoFluxo::Paragrafo { trechos: vec![("Título & <só>".into(), true)], tamanho: 16.0, centro: true, recuo: 0.0, primeira: 0.0 },
            BlocoFluxo::Tabela { recuo: 0.0, celulas: vec![CelulaFluxo { largura: 100.0, paragrafos: vec![(vec![("Nome".into(), false)], 10.0)] }] },
        ] };
        let destino = std::env::temp_dir().join(format!("featherpdf-teste-{}.odt", std::process::id()));
        gravar_odt(&pdf, &[pagina.clone(), pagina], &destino).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&destino).unwrap()).unwrap();
        assert_eq!(z.by_index(0).unwrap().name(), "mimetype");
        let mut conteudo = String::new();
        std::io::Read::read_to_string(&mut z.by_name("content.xml").unwrap(), &mut conteudo).unwrap();
        assert!(conteudo.contains("Título &amp; &lt;só&gt;") && conteudo.contains("Quebra") && conteudo.contains("<table:table "));
        std::fs::remove_file(&destino).ok();
    }

    #[test]
    fn tiff_com_duas_paginas_e_svg() {
        let pdf = criar_a4().unwrap();
        let bytes = pdf.serializar().unwrap();
        let vis = Visualizador::novo(bytes).unwrap();
        assert!(vis.svg(1).unwrap().starts_with("<svg"));
        let destino = std::env::temp_dir().join(format!("featherpdf-teste-{}.tif", std::process::id()));
        gravar_tiff(&destino, &[1, 1], 20, |n| vis.desenhar(n, 20.0 / 72.0).map(|r| (r.largura, r.altura, r.rgba))).unwrap();
        let mut d = tiff::decoder::Decoder::new(std::fs::File::open(&destino).unwrap()).unwrap();
        assert!(d.more_images());
        d.next_image().unwrap();
        assert!(!d.more_images());
        std::fs::remove_file(&destino).ok();
    }

    #[test]
    fn tiff_de_varias_paginas_vira_rgb() {
        use tiff::encoder::{colortype::{Gray8, RGB8}, TiffEncoder};
        let mut bytes = std::io::Cursor::new(Vec::new());
        let mut t = TiffEncoder::new(&mut bytes).unwrap();
        t.write_image::<RGB8>(2, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
        t.write_image::<Gray8>(1, 2, &[0, 200]).unwrap();
        drop(t);
        let p = paginas_tiff(bytes.get_ref()).unwrap();
        assert_eq!(p, vec![(2, 1, vec![255, 0, 0, 0, 0, 255]), (1, 2, vec![0, 0, 0, 200, 200, 200])]);
        assert!(paginas_tiff(b"II*\0lixo").is_err());
    }

    /// `FEATHERPDF_TIFF=a.tif,b.tif cargo test tiff_do_disco -- --ignored --nocapture`: páginas e pixels escuros.
    #[test]
    #[ignore]
    fn tiff_do_disco() {
        for c in std::env::var("FEATHERPDF_TIFF").unwrap().split(',') {
            let p = paginas_tiff(&std::fs::read(c).unwrap()).unwrap();
            for (l, a, rgb) in &p {
                let escuros = rgb.chunks_exact(3).filter(|px| px[0] < 128).count();
                println!("{c}: {l}×{a}, {escuros} escuros de {}, primeiro {:?}", l * a, &rgb[..3]);
            }
        }
    }

    #[test]
    fn papel_cinza_vira_branco() {
        // Papel em 180, tinta em 60: o papel sai branco e a tinta preta; imagem lisa não mexe.
        let mut px = vec![180u8; 100 * 100];
        for v in px.iter_mut().take(1500) { *v = 60; }
        let crua = |d: &[u8]| clarear_fundo_jpeg(featherpdf_core::ImagemCrua { largura: 100, altura: 100, componentes: 1, jpeg: false, dados: d });
        let (jpeg, _, _) = crua(&px).unwrap();
        let d = image::load_from_memory(&jpeg).unwrap().to_luma8();
        assert!(d.get_pixel(50, 90).0[0] > 245 && d.get_pixel(0, 0).0[0] < 10);
        assert!(crua(&[180u8; 100 * 100]).is_none());
    }

    #[test]
    fn a4_do_exportador_compartilhado_e_serializavel() {
        let mut pdf = criar_a4().unwrap();
        assert_eq!(pdf.total_paginas(), 1);
        assert!(pdf.modificado());
        pdf.girar_paginas(&[1], 90).unwrap();
        let bytes = pdf.serializar().unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(DocumentoPdf::de_bytes(&bytes, None).unwrap().total_paginas(), 1);
    }

    #[test]
    fn a4_produz_imagem_png_de_visualizacao() {
        let pdf = criar_a4().unwrap();
        let r = Visualizador::novo(pdf.serializar().unwrap()).unwrap().desenhar(1, 1.0).unwrap();
        assert!(r.largura > 0 && r.altura > 0 && r.rgba.len() == (r.largura * r.altura * 4) as usize);
    }

    #[test]
    fn entrada_de_renderizacao_invalida_rejeitada() {
        let pdf = criar_a4().unwrap();
        let bytes = pdf.serializar().unwrap();
        let vis = Visualizador::novo(bytes.clone()).unwrap();
        assert!(vis.desenhar(0, 1.0).is_err());
        assert!(vis.desenhar(2, 1.0).is_err());
        assert!(vis.desenhar(1, 100.0).is_err());
        assert_eq!(vis.total_paginas(), 1);
        let (l, a) = vis.tamanhos()[0];
        assert!((l - 595.0).abs() < 1.0 && (a - 842.0).abs() < 1.0);
        let raster = vis.desenhar(1, 0.5).unwrap();
        assert_eq!(raster.rgba.len(), (raster.largura * raster.altura * 4) as usize);
        assert!(Visualizador::novo(b"nao e pdf".to_vec()).is_err());
    }

    /// Pasta temporária só deste teste; apagada ao sair.
    struct Pasta(PathBuf);
    impl Pasta {
        fn nova(nome: &str) -> Self {
            let p = std::env::temp_dir().join(format!("featherpdf-teste-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Pasta(p)
        }
    }
    impl Drop for Pasta { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

    #[test]
    fn salvar_como_grava_e_confirma_origem() {
        let pasta = Pasta::nova("salvar");
        let destino = pasta.0.join("novo.pdf");
        let mut pdf = criar_a4().unwrap();
        salvar_como(&mut pdf, &destino).unwrap();
        assert!(destino.exists());
        assert!(!pdf.modificado());
        assert_eq!(pdf.origem(), Some(destino.as_path()));
    }

    #[test]
    fn salvar_por_cima_substitui_o_arquivo() {
        let pasta = Pasta::nova("sobrescrever");
        let destino = pasta.0.join("doc.pdf");
        std::fs::write(&destino, b"conteudo antigo").unwrap();
        salvar_como(&mut criar_a4().unwrap(), &destino).unwrap();
        assert!(std::fs::read(&destino).unwrap().starts_with(b"%PDF-"));
    }

    #[cfg(unix)]
    #[test]
    fn salvar_mantem_permissao_e_link() {
        use std::os::unix::fs::PermissionsExt;
        let pasta = Pasta::nova("permissao");
        let real = pasta.0.join("real.pdf");
        let link = pasta.0.join("link.pdf");
        std::fs::write(&real, b"antigo").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        salvar_como(&mut criar_a4().unwrap(), &link).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert!(std::fs::read(&real).unwrap().starts_with(b"%PDF-"));
        assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn abrir_aceita_lixo_antes_do_cabecalho() {
        let pasta = Pasta::nova("lixo");
        let limpo = pasta.0.join("limpo.pdf");
        let mut pdf = criar_a4().unwrap();
        pdf.duplicar_paginas(&[1]).unwrap();
        salvar_como(&mut pdf, &limpo).unwrap();
        let mut sujo = b"Content-Type: application/pdf\r\n\r\n".to_vec();
        sujo.extend(std::fs::read(&limpo).unwrap());
        let caminho = pasta.0.join("boleto.pdf");
        std::fs::write(&caminho, &sujo).unwrap();
        assert_eq!(abrir(&caminho).unwrap().total_paginas(), 2);
        // Depois de 1 KiB de lixo não é mais PDF.
        let mut longe = vec![b' '; 2048];
        longe.extend(std::fs::read(&limpo).unwrap());
        std::fs::write(&caminho, &longe).unwrap();
        assert!(abrir(&caminho).is_err());
    }

    #[test]
    fn abrir_recusa_arquivo_sem_cabecalho_pdf() {
        let pasta = Pasta::nova("cabecalho");
        let falso = pasta.0.join("falso.pdf");
        std::fs::write(&falso, b"isto nao e um pdf").unwrap();
        assert!(abrir(&falso).is_err());
    }

    #[test]
    fn salvar_e_abrir_mantem_as_paginas() {
        let pasta = Pasta::nova("ida-e-volta");
        let destino = pasta.0.join("tres.pdf");
        let mut pdf = criar_a4().unwrap();
        pdf.duplicar_paginas(&[1]).unwrap();
        pdf.duplicar_paginas(&[1]).unwrap();
        let total = pdf.total_paginas();
        salvar_como(&mut pdf, &destino).unwrap();
        assert_eq!(abrir(&destino).unwrap().total_paginas(), total);
    }

    /// O leitor é trocado depois de `Leitor::PAGINAS` páginas, e a página sai igual antes e depois.
    #[test]
    fn o_leitor_se_renova_sem_mudar_o_desenho() {
        let mut pdf = criar_a4().unwrap();
        for _ in 0..Leitor::PAGINAS + 1 { pdf.duplicar_paginas(&[1]).unwrap(); }
        let vis = Visualizador::novo(pdf.serializar().unwrap()).unwrap();
        let (outra, antes, primeira) = (vis.clone(), vis.doc(), vis.desenhar(1, 0.2).unwrap());
        for p in 1..=Leitor::PAGINAS as u32 { vis.desenhar(p, 0.1).unwrap(); }
        assert!(std::sync::Arc::ptr_eq(&antes, &vis.doc()), "até aqui o mesmo");
        vis.desenhar(Leitor::PAGINAS as u32 + 1, 0.1).unwrap();
        assert!(!std::sync::Arc::ptr_eq(&antes, &vis.doc()) && std::sync::Arc::ptr_eq(&outra.doc(), &vis.doc()));
        assert_eq!((vis.total_paginas(), vis.desenhar(1, 0.2).unwrap().rgba), (Leitor::PAGINAS as u32 + 2, primeira.rgba));
    }

    /// `FEATHERPDF_MEDIR=arquivo.pdf cargo test --release -p featherpdf-io medir_rolagem -- --ignored --nocapture`:
    /// a memória de desenhar o documento todo, com e sem renovar o leitor.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "medição: rode à mão"]
    fn medir_rolagem() {
        let rss = || std::fs::read_to_string("/proc/self/statm").unwrap().split(' ').nth(1).unwrap().parse::<usize>().unwrap() * 4 / 1024;
        let caminho = std::path::PathBuf::from(std::env::var("FEATHERPDF_MEDIR").expect("FEATHERPDF_MEDIR=arquivo.pdf"));
        let total = abrir(&caminho).unwrap().total_paginas();
        for renovar in [true, false] {
            let antes = rss();
            let vis = Visualizador::do_arquivo(&caminho, total).unwrap();
            let t = std::time::Instant::now();
            for p in 1..=total {
                if !renovar { vis.pdf.wait().desenhadas.lock().unwrap().clear(); }
                vis.desenhar(p, 0.5).unwrap();
            }
            println!("renovar {renovar}: {:.1} s, {antes} -> {} MB", t.elapsed().as_secs_f64(), rss());
        }
    }

    #[test]
    fn xml_tira_caracteres_de_controle() {
        assert_eq!(xml("a\u{3}b\u{0}<\t\n"), "ab&lt;\t\n");
    }
}
