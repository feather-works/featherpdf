//! Comentários (anotações do PDF: nota, caixa de texto, destaque, sublinhado,
//! riscado, tinta e carimbo) e camadas (conteúdo opcional, OCG). Cada
//! anotação nova leva a aparência pronta (/AP), para qualquer leitor
//! desenhar igual.

use lopdf::{dictionary, Dictionary, Object, ObjectId, Stream};

use crate::inserir::{cor, win_ansi};
use crate::objetos::ItemTj;
use crate::DocumentoPdf;
use feather_draw::{largura_texto, FontePdf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marcacao { Destacar, Sublinhar, Riscar, Ondulado }

#[derive(Debug, Clone, PartialEq)]
pub enum AnotacaoNova {
    /// Ícone de nota com o canto de cima à esquerda no ponto.
    Nota { ponto: (f32, f32), texto: String },
    CaixaTexto { caixa: [f32; 4], texto: String },
    /// Uma caixa por linha de texto marcada; `texto` é o trecho marcado.
    Marcacao { tipo: Marcacao, caixas: Vec<[f32; 4]>, texto: String },
    /// Traços à mão livre, no espaço da página.
    Tinta { tracos: Vec<Vec<(f32, f32)>> },
    Carimbo { caixa: [f32; 4], titulo: String, detalhe: String },
    /// Forma de revisão (retângulo, elipse, linha, seta) de `de` até `ate`, no espaço da página.
    Forma { tipo: FormaComentario, de: (f32, f32), ate: (f32, f32) },
    /// Polígono (`fechado`) ou polilinha de revisão pelos vértices, no espaço da página. `nuvem`: o
    /// polígono com borda de nuvem (/BE /S /C), a nuvem de revisão do Acrobat.
    Poligono { pontos: Vec<(f32, f32)>, fechado: bool, nuvem: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormaComentario { Retangulo, Elipse, Linha, Seta }

/// Cada lado vira arcos de ~2r para fora do polígono (a mesma nuvem que a aba Medir desenhava), em PDF:
/// a curva quadrática de cada arco escrita como cúbica.
fn arcos_de_nuvem(pontos: &[(f32, f32)], r: f32) -> String {
    let n = pontos.len() as f32;
    let centro = (pontos.iter().map(|p| p.0).sum::<f32>() / n, pontos.iter().map(|p| p.1).sum::<f32>() / n);
    let mut s = String::new();
    for i in 0..pontos.len() {
        let (a, b) = (pontos[i], pontos[(i + 1) % pontos.len()]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        if len < 0.5 { continue; }
        let arcos = (len / (2.0 * r)).round().max(1.0) as usize;
        let (mut nx, mut ny) = (dy / len, -dx / len);
        let meio = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        if (meio.0 - centro.0) * nx + (meio.1 - centro.1) * ny < 0.0 { nx = -nx; ny = -ny; }
        for k in 0..arcos {
            let (t0, t1) = (k as f32 / arcos as f32, (k + 1) as f32 / arcos as f32);
            let tm = (t0 + t1) / 2.0;
            let p0 = (a.0 + dx * t0, a.1 + dy * t0);
            let q = (a.0 + dx * tm + nx * r * 1.6, a.1 + dy * tm + ny * r * 1.6);
            let p1 = (a.0 + dx * t1, a.1 + dy * t1);
            let c1 = (p0.0 + 2.0 / 3.0 * (q.0 - p0.0), p0.1 + 2.0 / 3.0 * (q.1 - p0.1));
            let c2 = (p1.0 + 2.0 / 3.0 * (q.0 - p1.0), p1.1 + 2.0 / 3.0 * (q.1 - p1.1));
            s += &format!(" {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c", c1.0, c1.1, c2.0, c2.1, p1.0, p1.1);
        }
    }
    s
}

/// Comentário existente, para o painel. `responde_a` é o índice (na mesma página) do
/// comentário respondido (/IRT); `estado` vem da última marca de revisão (/State).
#[derive(Debug, Clone, PartialEq)]
pub struct Anotacao {
    pub pagina: u32, pub indice: usize, pub tipo: &'static str, pub texto: String, pub autor: String, pub caixa: [f32; 4],
    pub responde_a: Option<usize>, pub data: String, pub estado: Option<String>,
    /// /CA: 1 é opaco; 0,1 quase transparente.
    pub opacidade: f32,
    /// /C em RGB (0–1); preto se não diz ou não é RGB.
    pub cor: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Camada { pub id: (u32, u16), pub nome: String, pub visivel: bool, /** Travada (/Locked): o leitor não deixa ligar nem desligar. */ pub travada: bool, /** Quando aparece (/Usage). */ pub uso: crate::Visibilidade }

const AMARELO: [f32; 3] = [1.0, 0.85, 0.2];
const VERMELHO: [f32; 3] = [0.85, 0.15, 0.13];
const AZUL: [f32; 3] = [0.1, 0.35, 0.85];

/// Cor do carimbo pelo sentido do texto: verde (aprovado, pago), vermelho (reprovado), azul.
pub fn cor_do_carimbo(titulo: &str) -> [f32; 3] {
    let t = titulo.to_lowercase();
    // O vermelho primeiro: "Não aprovado" e "Not approved" têm "aprov"/"approv" dentro.
    if ["reprov", "confiden", "cancel", "urgente", "não", "not ", "rejeit", "reject", "void", "expired", "secret"].iter().any(|p| t.contains(p)) { VERMELHO }
    else if ["aprov", "approv", "pago", "paid", "conferido", "ok"].iter().any(|p| t.contains(p)) { [0.13, 0.55, 0.25] }
    else { AZUL }
}

pub(crate) fn retangulo(c: [f32; 4]) -> Object { c.iter().map(|&v| v.into()).collect::<Vec<Object>>().into() }

/// Da página para a vista: a página como aparece na tela com /Rotate `giro` (horário). x vai para a direita da
/// tela e y para cima.
fn para_vista(giro: i64, (x, y): (f32, f32)) -> (f32, f32) {
    match giro { 90 => (y, -x), 180 => (-x, -y), 270 => (-y, x), _ => (x, y) }
}

/// A volta de `para_vista`, como /Matrix da aparência desenhada na vista.
fn matriz_da_vista(giro: i64) -> [f32; 6] {
    match giro { 90 => [0.0, 1.0, -1.0, 0.0, 0.0, 0.0], 180 => [-1.0, 0.0, 0.0, -1.0, 0.0, 0.0], 270 => [0.0, -1.0, 1.0, 0.0, 0.0, 0.0], _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] }
}

/// A caixa que cobre os quatro cantos de `c` passados por `f`.
fn caixa_por(c: [f32; 4], f: impl Fn((f32, f32)) -> (f32, f32)) -> [f32; 4] {
    [(c[0], c[1]), (c[2], c[1]), (c[0], c[3]), (c[2], c[3])].into_iter().map(f)
        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, (x, y)| [k[0].min(x), k[1].min(y), k[2].max(x), k[3].max(y)])
}

/// Põe o /Rect `c` no comentário e faz a aparência pelo dicionário (`aparencia_pelo_tipo`).
fn desenho(pdf: &mut DocumentoPdf, d: &mut Dictionary, c: [f32; 4]) -> Result<([f32; 4], ObjectId), String> {
    d.set("Rect", retangulo(c));
    let (conteudo, recursos, caixa) = aparencia_pelo_tipo(d).ok_or("Não consegui desenhar o comentário.")?;
    Ok((caixa, pdf.aparencia(caixa, conteudo, recursos)))
}

/// O carimbo: moldura dupla, o título em maiúsculas no meio e, se houver, o detalhe (nome, data) embaixo.
fn desenho_carimbo(c: [f32; 4], titulo: &str, detalhe: &str, tinta: [f32; 3]) -> (String, Dictionary) {
    let (l, a) = (c[2] - c[0], c[3] - c[1]);
    let tem_detalhe = !detalhe.trim().is_empty();
    let titulo_m = titulo.to_uppercase();
    let largura_t = largura_texto(&titulo_m, FontePdf::Negrito, 1.0).max(0.1);
    let t = ((l - 12.0) / largura_t).min(a * if tem_detalhe { 0.5 } else { 0.7 }).max(4.0);
    let base_t = if tem_detalhe { c[1] + a * 0.42 } else { c[1] + (a - t * 0.72) / 2.0 };
    let mut conteudo = format!("{} RG {} rg 2 w {:.2} {:.2} {:.2} {:.2} re S\n1 w {:.2} {:.2} {:.2} {:.2} re S\nBT /F1 {t:.2} Tf 1 0 0 1 {:.2} {:.2} Tm {} Tj ET\n",
        cor(tinta), cor(tinta), c[0] + 1.0, c[1] + 1.0, l - 2.0, a - 2.0, c[0] + 4.0, c[1] + 4.0, l - 8.0, a - 8.0,
        c[0] + (l - largura_t * t) / 2.0, base_t, hexa(&titulo_m));
    if tem_detalhe {
        let td = (a * 0.16).clamp(4.0, 10.0);
        let ld = largura_texto(detalhe, FontePdf::Helvetica, td);
        conteudo += &format!("BT /F2 {td:.2} Tf 1 0 0 1 {:.2} {:.2} Tm {} Tj ET\n", c[0] + ((l - ld) / 2.0).max(6.0), c[1] + a * 0.18, hexa(detalhe));
    }
    let rec = dictionary! { "Font" => dictionary! { "F1" => DocumentoPdf::fonte_helvetica(true), "F2" => DocumentoPdf::fonte_helvetica(false) } };
    (conteudo, rec)
}

/// A caixa de cada quadrilátero do /QuadPoints (oito números por trecho marcado).
fn caixas_dos_quadros(n: &[f32]) -> Vec<[f32; 4]> {
    n.as_chunks::<8>().0.iter().map(|q| {
        let (xs, ys) = ([q[0], q[2], q[4], q[6]], [q[1], q[3], q[5], q[7]]);
        [xs.iter().copied().fold(f32::MAX, f32::min), ys.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max), ys.iter().copied().fold(f32::MIN, f32::max)]
    }).collect()
}

/// O desenho de um comentário pelo dicionário dele (tipo, /Rect, /C, /IC, /BS, pontos), no espaço da página:
/// conteúdo, recursos e a caixa (o /Rect). Serve ao comentário novo e ao de outro programa que veio sem /AP.
fn aparencia_pelo_tipo(d: &Dictionary) -> Option<(String, Dictionary, [f32; 4])> {
    let numeros = |k: &[u8]| -> Vec<f32> { d.get(k).and_then(Object::as_array).map(|v| v.iter().filter_map(|x| x.as_float().ok()).collect()).unwrap_or_default() };
    let r = numeros(b"Rect");
    let [a, b, c, e] = r[..] else { return None };
    let caixa = [a.min(c), b.min(e), a.max(c), b.max(e)];
    if !caixa.iter().all(|v| v.is_finite()) { return None; }
    let rgb = |k: &[u8]| match numeros(k)[..] { [g] => Some([g; 3]), [r, g, b] => Some([r, g, b]), [c, m, y, k] => Some([(1.0 - c) * (1.0 - k), (1.0 - m) * (1.0 - k), (1.0 - y) * (1.0 - k)]), _ => None };
    let tipo = d.get(b"Subtype").and_then(Object::as_name).ok()?;
    let tinta = rgb(b"C").unwrap_or(match tipo { b"Text" | b"Highlight" => AMARELO, b"Underline" => AZUL, b"Caret" => [0.1, 0.35, 0.85], _ => VERMELHO });
    let w = d.get(b"BS").ok().and_then(|bs| bs.as_dict().ok()).and_then(|bs| bs.get(b"W").ok()).and_then(|w| w.as_float().ok())
        .or_else(|| numeros(b"Border").get(2).copied()).unwrap_or(1.0).clamp(0.0, 50.0);
    let traco = format!("{} RG {w:.2} w 1 J 1 j\n", cor(tinta));
    // Preenchimento (/IC) de quadrado, círculo e polígono; sem ele só o contorno.
    let fundo = rgb(b"IC").map(|f| format!("{} rg ", cor(f)));
    let fecha = if fundo.is_some() { "B" } else { "S" };
    let pontos = |k: &[u8]| -> Vec<(f32, f32)> { numeros(k).as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).collect() };
    let linha = |p: &[(f32, f32)]| -> String {
        let mut s = String::new();
        for (i, (x, y)) in p.iter().enumerate() { s += &format!("{x:.2} {y:.2} {} ", if i == 0 { "m" } else { "l" }); }
        s
    };
    let (l, bx, rx, t) = (caixa[0] + w / 2.0, caixa[1] + w / 2.0, caixa[2] - w / 2.0, caixa[3] - w / 2.0);
    let mut recursos = Dictionary::new();
    let conteudo = match tipo {
        b"Text" => {
            // O ícone tem 20 pt; num /Rect menor ele encolhe junto (cortado pela borda, ficava pela metade).
            let f = ((caixa[2] - caixa[0]).min(caixa[3] - caixa[1]) / 20.0).clamp(0.05, 1.0);
            format!("q {f:.3} 0 0 {f:.3} {:.2} {:.2} cm {} rg 0.45 0.35 0 RG 1 w 1 3 18 16 re B 0.3 0.25 0 RG 0.8 w 4 15 m 15 15 l 4 11.5 m 15 11.5 l 4 8 m 11 8 l S Q",
                caixa[0], caixa[3] - 20.0 * f, cor(tinta))
        }
        b"Square" => format!("{traco}{}{l:.2} {bx:.2} {:.2} {:.2} re {fecha}", fundo.unwrap_or_default(), rx - l, t - bx),
        b"Circle" => {
            let (cx, cy, ex, ey, k) = ((l + rx) / 2.0, (bx + t) / 2.0, (rx - l) / 2.0, (t - bx) / 2.0, 0.5523);
            format!("{traco}{}{:.2} {cy:.2} m {:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c \
                {:.2} {:.2} {:.2} {:.2} {cx:.2} {:.2} c {:.2} {:.2} {:.2} {:.2} {:.2} {cy:.2} c {fecha}", fundo.unwrap_or_default(),
                cx + ex, cx + ex, cy + k * ey, cx + k * ex, cy + ey, cy + ey, cx - k * ex, cy + ey, cx - ex, cy + k * ey, cx - ex,
                cx - ex, cy - k * ey, cx - k * ex, cy - ey, cy - ey, cx + k * ex, cy - ey, cx + ex, cy - k * ey, cx + ex)
        }
        b"Line" => {
            let p = pontos(b"L");
            if p.len() < 2 { return None; }
            let mut s = format!("{traco}{}S", linha(&p[..2]));
            // Ponta de seta (/LE, começo e fim): as duas abas a 25° da linha.
            let pontas: Vec<Vec<u8>> = d.get(b"LE").and_then(Object::as_array).map(|v| v.iter().map(|n| n.as_name().map(<[u8]>::to_vec).unwrap_or_default()).collect()).unwrap_or_default();
            let ponta = (w * 5.0).max(6.0);
            for (i, (de, ate)) in [(p[1], p[0]), (p[0], p[1])].into_iter().enumerate() {
                if !matches!(pontas.get(i).map(Vec::as_slice), Some(b"OpenArrow" | b"ClosedArrow")) { continue; }
                let (dx, dy) = (ate.0 - de.0, ate.1 - de.1);
                let comp = dx.hypot(dy);
                if comp < 0.01 { continue; }
                let (ux, uy, cs, sn) = (dx / comp, dy / comp, 25f32.to_radians().cos(), 25f32.to_radians().sin());
                let aba = |k: f32| (ate.0 - ponta * (ux * cs - k * uy * sn), ate.1 - ponta * (uy * cs + k * ux * sn));
                let ((ax, ay), (bx2, by2)) = (aba(1.0), aba(-1.0));
                s += &format!("\n{ax:.2} {ay:.2} m {:.2} {:.2} l {bx2:.2} {by2:.2} l S", ate.0, ate.1);
            }
            s
        }
        b"PolyLine" => { let p = pontos(b"Vertices"); if p.len() < 2 { return None; } format!("{traco}{}S", linha(&p)) }
        b"Polygon" => { let p = pontos(b"Vertices"); if p.len() < 3 { return None; } format!("{traco}{}{}h {fecha}", fundo.unwrap_or_default(), linha(&p)) }
        b"Ink" => {
            let tracos: Vec<Vec<(f32, f32)>> = d.get(b"InkList").and_then(Object::as_array).map(|v| v.iter().filter_map(|t| t.as_array().ok())
                .map(|t| t.iter().filter_map(|x| x.as_float().ok()).collect::<Vec<f32>>().as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).collect()).collect()).unwrap_or_default();
            if tracos.iter().all(|t| t.len() < 2) { return None; }
            tracos.iter().filter(|t| t.len() > 1).fold(traco, |s, t| s + &linha(t) + "S\n")
        }
        b"Highlight" | b"Underline" | b"StrikeOut" | b"Squiggly" => {
            let qs = caixas_dos_quadros(&numeros(b"QuadPoints"));
            if qs.is_empty() { return None; }
            if tipo == b"Highlight" { recursos.set("ExtGState", dictionary! { "G0" => dictionary! { "Type" => "ExtGState", "BM" => "Multiply" } }); }
            qs.iter().map(|q| {
                let alto = q[3] - q[1];
                let meio = |f: f32| format!("{} RG {:.2} w {:.2} {:.2} m {:.2} {:.2} l S\n", cor(tinta), (alto * 0.07).max(0.6), q[0], q[1] + alto * f, q[2], q[1] + alto * f);
                match tipo {
                    b"Highlight" => format!("/G0 gs {} rg {:.2} {:.2} {:.2} {alto:.2} re f\n", cor(tinta), q[0], q[1], q[2] - q[0]),
                    b"Underline" => meio(0.12),
                    b"StrikeOut" => meio(0.5),
                    _ => ondas(tinta, *q),
                }
            }).collect()
        }
        b"Caret" => format!("{} rg {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l f", cor(tinta), caixa[0], caixa[1], (caixa[0] + caixa[2]) / 2.0, caixa[3], caixa[2], caixa[1]),
        b"FileAttachment" | b"Sound" => {
            // O clipe do `anexar_em_comentario` (16 × 24) ou um alto-falante, encolhidos para caber no /Rect.
            let f = ((caixa[2] - caixa[0]) / 16.0).min((caixa[3] - caixa[1]) / 24.0).clamp(0.05, 2.0);
            let icone = if tipo == b"Sound" { "0.25 0.25 0.3 rg 2 9 m 6 9 l 12 4 l 12 20 l 6 15 l 2 15 l h f" }
                else { "0.25 0.25 0.3 RG 1.6 w 1 J 1 j 5 4 m 5 18 l 5 22.5 11 22.5 11 18 c 11 7 l 11 4.5 8 4.5 8 7 c 8 16 l S" };
            format!("q {f:.3} 0 0 {f:.3} {:.2} {:.2} cm {icone} Q", caixa[0], caixa[1])
        }
        b"Stamp" => {
            // O título vem do /Name ("NotApproved" → "NOT APPROVED"; os nossos já vêm sem espaço).
            let nome = d.get(b"Name").and_then(Object::as_name).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_else(|_| "Draft".into());
            let mut titulo = String::new();
            for (i, ch) in nome.chars().enumerate() {
                if i > 0 && ch.is_uppercase() && !titulo.ends_with(' ') { titulo.push(' '); }
                titulo.push(ch);
            }
            let (conteudo, rec) = desenho_carimbo(caixa, &titulo, "", rgb(b"C").unwrap_or(cor_do_carimbo(&titulo)));
            recursos = rec;
            conteudo
        }
        b"FreeText" => {
            let texto = d.get(b"Contents").ok().and_then(|t| lopdf::decode_text_string(t).ok()).unwrap_or_default();
            if texto.trim().is_empty() { return None; }
            let da = d.get(b"DA").ok().and_then(|t| t.as_str().ok()).map(|t| String::from_utf8_lossy(t).into_owned()).unwrap_or_default();
            let tamanho = da.split_whitespace().collect::<Vec<_>>().windows(2).find(|j| j[1] == "Tf").and_then(|j| j[0].parse::<f32>().ok())
                .filter(|t| *t > 0.0).unwrap_or(11.0).min(72.0);
            // A cor da letra é a do /DA ("0 0 1 rg" ou "0.5 g"); o /C da caixa de texto é o fundo.
            let partes: Vec<&str> = da.split_whitespace().collect();
            let letra = partes.iter().rposition(|p| *p == "rg" || *p == "g").and_then(|i| {
                let n = if partes[i] == "rg" { 3 } else { 1 };
                let v: Vec<f32> = partes.get(i.checked_sub(n)?..i)?.iter().filter_map(|x| x.parse().ok()).collect();
                match v[..] { [g] => Some([g; 3]), [r, g, b] => Some([r, g, b]), _ => None }
            }).unwrap_or([0.0; 3]);
            recursos.set("Font", dictionary! { "Helv" => DocumentoPdf::fonte_helvetica(false) });
            let fundo_c = rgb(b"C").map(|f| format!("{} rg {:.2} {:.2} {:.2} {:.2} re f ", cor(f), caixa[0], caixa[1], caixa[2] - caixa[0], caixa[3] - caixa[1])).unwrap_or_default();
            let mut s = format!("{fundo_c}q {:.2} {:.2} {:.2} {:.2} re W n BT /Helv {tamanho:.2} Tf {} rg\n", caixa[0], caixa[1], caixa[2] - caixa[0], caixa[3] - caixa[1], cor(letra));
            let mut y = caixa[3] - 2.0 - tamanho * 0.8;
            for l in quebrar(&texto, caixa[2] - caixa[0] - 4.0, tamanho, FontePdf::Helvetica) {
                if y < caixa[1] - tamanho { break; }
                s += &format!("1 0 0 1 {:.2} {y:.2} Tm {} Tj\n", caixa[0] + 2.0, hexa(&l));
                y -= tamanho * 1.2;
            }
            s + "ET Q"
        }
        _ => return None,
    };
    Some((conteudo, recursos, caixa))
}

/// Texto em hexa WinAnsi (letra fora vira `?`).
pub(crate) fn hexa(t: &str) -> String {
    let b: String = t.chars().map(|c| win_ansi(c).unwrap_or(b'?')).map(|b| format!("{b:02X}")).collect();
    format!("<{b}>")
}

/// Linha em zigue-zague no pé da caixa (aparência do sublinhado ondulado).
fn ondas(tinta: [f32; 3], q: [f32; 4]) -> String {
    let alto = q[3] - q[1];
    let (passo, amp, base) = ((alto * 0.25).max(1.5), (alto * 0.06).max(0.7), q[1] + alto * 0.1);
    let mut s = format!("{} RG {:.2} w {:.2} {:.2} m", cor(tinta), (alto * 0.05).max(0.5), q[0], base);
    let mut x = q[0];
    let mut cima = true;
    while x < q[2] {
        x = (x + passo).min(q[2]);
        s += &format!(" {x:.2} {:.2} l", base + if cima { amp } else { -amp });
        cima = !cima;
    }
    s + " S\n"
}

/// Quebra em linhas que cabem em `largura` (Helvetica `tamanho`).
fn quebrar(texto: &str, largura: f32, tamanho: f32, fonte: FontePdf) -> Vec<String> {
    let mut linhas = Vec::new();
    for paragrafo in texto.lines() {
        let mut atual = String::new();
        for palavra in paragrafo.split(' ') {
            let teste = if atual.is_empty() { palavra.to_string() } else { format!("{atual} {palavra}") };
            if largura_texto(&teste, fonte, tamanho) > largura && !atual.is_empty() {
                linhas.push(std::mem::replace(&mut atual, palavra.to_string()));
            } else { atual = teste; }
        }
        linhas.push(atual);
    }
    linhas
}

/// Data no formato do PDF (D:AAAAMMDDHHmmSSZ), em UTC.
pub(crate) fn data_pdf() -> String {
    let (a, m, d, s) = agora();
    format!("D:{a:04}{m:02}{d:02}{:02}{:02}{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// Hoje como "dd/mm/aaaa" no fuso do computador (carimbo, rodapé): em UTC, às 21h no Brasil já seria amanhã.
pub fn hoje() -> String {
    chrono::Local::now().format("%d/%m/%Y").to_string()
}

/// Ano, mês, dia e segundos do dia agora, em UTC.
pub(crate) fn agora() -> (i64, u32, u32, i64) {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (a, m, d) = data_civil(s.div_euclid(86_400));
    (a, m, d, s.rem_euclid(86_400))
}

/// Dias desde 1970 para (ano, mês, dia) — algoritmo civil de Howard Hinnant.
pub fn data_civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// O nome do tipo de comentário (`None`: não é comentário, como link, campo ou popup).
pub(crate) fn tipo_de_comentario(subtipo: &[u8]) -> Option<&'static str> {
    Some(match subtipo {
        b"Text" => "Nota", b"FreeText" => "Caixa de texto", b"Highlight" => "Destaque", b"Underline" => "Sublinhado",
        b"StrikeOut" => "Riscado", b"Squiggly" => "Ondulado", b"Ink" => "Desenho", b"Stamp" => "Carimbo",
        b"Square" => "Retângulo", b"Circle" => "Elipse", b"Line" => "Linha", b"Polygon" => "Polígono",
        b"PolyLine" => "Polilinha", b"Caret" => "Inserção", b"FileAttachment" => "Anexo", b"Sound" => "Som",
        _ => return None,
    })
}

impl DocumentoPdf {
    /// Form XObject da aparência, desenhado no espaço da página (BBox = caixa).
    pub(crate) fn aparencia(&mut self, caixa: [f32; 4], conteudo: String, recursos: Dictionary) -> ObjectId {
        self.documento.add_object(Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Form", "BBox" => retangulo(caixa), "Resources" => recursos,
        }, conteudo.into_bytes()))
    }

    pub(crate) fn fonte_helvetica(negrito: bool) -> Dictionary {
        dictionary! { "Type" => "Font", "Subtype" => "Type1", "Encoding" => "WinAnsiEncoding",
            "BaseFont" => if negrito { "Helvetica-Bold" } else { "Helvetica" } }
    }

    /// Caixas (uma por linha) das letras com o centro dentro de `r`, e o texto delas.
    pub fn caixas_de_texto(&self, pagina: u32, r: [f32; 4]) -> Result<(Vec<[f32; 4]>, String), String> {
        let a = self.analisar_com(pagina, true)?;
        let (mut caixas, mut texto) = (Vec::new(), String::new());
        for lugar in a.lugares.iter().filter(|l| !l.escritas.is_empty()) {
            let mut caixa: Option<[f32; 4]> = None;
            let mut linha = String::new();
            for item in lugar.escritas.iter().filter_map(|i| a.letras.get(i)).flatten() {
                let ItemTj::Glifo { texto: t, caixa: c, .. } = item else { continue };
                let (x, y) = ((c[0] + c[2]) / 2.0, (c[1] + c[3]) / 2.0);
                if x < r[0] || x > r[2] || y < r[1] || y > r[3] { continue; }
                caixa = Some(caixa.map_or(*c, |k| [k[0].min(c[0]), k[1].min(c[1]), k[2].max(c[2]), k[3].max(c[3])]));
                linha.push_str(t);
            }
            if let Some(c) = caixa {
                caixas.push(c);
                if !texto.is_empty() { texto.push(' '); }
                texto.push_str(linha.trim());
            }
        }
        Ok((caixas, texto))
    }

    /// Cria a anotação na página, com a aparência pronta. `autor` vai no /T.
    pub fn anotar(&mut self, pagina: u32, nova: &AnotacaoNova, autor: &str) -> Result<(), String> {
        let id = self.id_pagina(pagina)?;
        let mut d = dictionary! { "Type" => "Annot", "M" => Object::string_literal(data_pdf()), "F" => 4 };
        if !autor.is_empty() { d.set("T", lopdf::text_string(autor)); }
        let texto_pdf = lopdf::text_string;
        // Nota, caixa de texto e carimbo têm letra: numa página com /Rotate eles são desenhados na vista (de pé na
        // tela) e a /Matrix da aparência os leva para a página. O resto segue o texto ou o traço da página.
        let (caixa_pagina, giro) = self.geometria(pagina)?;
        let giro = if giro % 90 == 0 { giro } else { 0 };
        let vista = |p| para_vista(giro, p);
        let na_vista;
        let nova = match nova {
            _ if giro == 0 => nova,
            AnotacaoNova::Nota { ponto, texto } => { na_vista = AnotacaoNova::Nota { ponto: vista(*ponto), texto: texto.clone() }; &na_vista }
            AnotacaoNova::CaixaTexto { caixa, texto } => { na_vista = AnotacaoNova::CaixaTexto { caixa: caixa_por(*caixa, vista), texto: texto.clone() }; &na_vista }
            AnotacaoNova::Carimbo { caixa, titulo, detalhe } => {
                na_vista = AnotacaoNova::Carimbo { caixa: caixa_por(*caixa, vista), titulo: titulo.clone(), detalhe: detalhe.clone() };
                &na_vista
            }
            _ => nova,
        };
        let girada = giro != 0 && matches!(nova, AnotacaoNova::Nota { .. } | AnotacaoNova::CaixaTexto { .. } | AnotacaoNova::Carimbo { .. });
        let (caixa, ap) = match nova {
            AnotacaoNova::Nota { ponto: (x, y), texto } => {
                d.set("Subtype", "Text");
                d.set("Name", "Comment");
                d.set("Contents", texto_pdf(texto));
                d.set("C", AMARELO.iter().map(|&v| v.into()).collect::<Vec<Object>>());
                desenho(self, &mut d, [*x, y - 20.0, x + 20.0, *y])?
            }
            AnotacaoNova::CaixaTexto { caixa: c, texto } => {
                let tamanho = 11.0;
                // Letra que a Helvetica não tem saía "?" na página, sem aviso.
                if let Some(ch) = texto.chars().find(|&ch| ch != '\n' && win_ansi(ch).is_none()) {
                    return Err(format!("A caixa de texto só desenha letras do português e do inglês; “{ch}” não entra."));
                }
                // O que não cabia sumia da página (só ficava no /Contents): a caixa cresce para baixo até caber.
                let linhas = quebrar(texto, c[2] - c[0] - 8.0, tamanho, FontePdf::Helvetica).len() as f32;
                let altura = 6.0 + tamanho * 0.8 + (linhas - 1.0).max(0.0) * tamanho * 1.2 + 4.0;
                // O pé da página (na vista, se girada) é o limite.
                let pe = if girada { caixa_por(caixa_pagina, vista)[1] } else { caixa_pagina[1] };
                let c = &if c[3] - c[1] < altura { [c[0], (c[3] - altura).max(pe), c[2], c[3]] } else { *c };
                d.set("Subtype", "FreeText");
                d.set("Contents", texto_pdf(texto));
                d.set("DA", Object::string_literal(format!("/Helv {tamanho} Tf 0 g")));
                let mut conteudo = format!("0.3 0.3 0.3 RG 0.8 w {:.2} {:.2} {:.2} {:.2} re S\nBT /Helv {tamanho} Tf 0 g\n", c[0] + 0.4, c[1] + 0.4, c[2] - c[0] - 0.8, c[3] - c[1] - 0.8);
                let mut y = c[3] - 4.0 - tamanho * 0.8;
                for linha in quebrar(texto, c[2] - c[0] - 8.0, tamanho, FontePdf::Helvetica) {
                    if y < c[1] + 2.0 { break; }
                    conteudo += &format!("1 0 0 1 {:.2} {:.2} Tm {} Tj\n", c[0] + 4.0, y, hexa(&linha));
                    y -= tamanho * 1.2;
                }
                conteudo += "ET";
                let rec = dictionary! { "Font" => dictionary! { "Helv" => Self::fonte_helvetica(false) } };
                (*c, self.aparencia(*c, conteudo, rec))
            }
            AnotacaoNova::Marcacao { tipo, caixas, texto } => {
                if caixas.is_empty() { return Err("Nenhum texto debaixo da marca.".into()); }
                let (sub, tinta) = match tipo { Marcacao::Destacar => ("Highlight", AMARELO), Marcacao::Sublinhar => ("Underline", AZUL), Marcacao::Riscar => ("StrikeOut", VERMELHO), Marcacao::Ondulado => ("Squiggly", VERMELHO) };
                // A mesma marca duas vezes no mesmo trecho só escurecia o destaque: fica a parte nova.
                let ja = self.trechos_marcados(id, sub.as_bytes());
                let cobre = |q: &[f32; 4]| ja.iter().any(|j| j[0] <= q[0] + 1.0 && j[1] <= q[1] + 1.0 && j[2] >= q[2] - 1.0 && j[3] >= q[3] - 1.0);
                let caixas: Vec<[f32; 4]> = caixas.iter().copied().filter(|q| !cobre(q)).collect();
                if caixas.is_empty() { return Err("Esse trecho já tem essa marca.".into()); }
                let c = caixas.iter().fold(caixas[0], |k, c| [k[0].min(c[0]), k[1].min(c[1]), k[2].max(c[2]), k[3].max(c[3])]);
                d.set("Subtype", sub);
                if !texto.is_empty() { d.set("Contents", texto_pdf(texto)); }
                d.set("C", tinta.iter().map(|&v| v.into()).collect::<Vec<Object>>());
                d.set("QuadPoints", caixas.iter().flat_map(|q| [q[0], q[3], q[2], q[3], q[0], q[1], q[2], q[1]]).map(Object::from).collect::<Vec<Object>>());
                desenho(self, &mut d, c)?
            }
            AnotacaoNova::Tinta { tracos } => {
                let pontos: Vec<(f32, f32)> = tracos.iter().flatten().copied().collect();
                if pontos.len() < 2 { return Err("Traço curto demais.".into()); }
                let m = 2.0;
                let c = pontos.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]);
                let c = [c[0] - m, c[1] - m, c[2] + m, c[3] + m];
                d.set("Subtype", "Ink");
                d.set("C", AZUL.iter().map(|&v| v.into()).collect::<Vec<Object>>());
                d.set("BS", dictionary! { "W" => 1.5 });
                d.set("InkList", tracos.iter().map(|t| Object::Array(t.iter().flat_map(|p| [p.0.into(), p.1.into()]).collect())).collect::<Vec<Object>>());
                desenho(self, &mut d, c)?
            }
            AnotacaoNova::Forma { tipo, de, ate } => {
                let ((x0, y0), (x1, y1)) = (*de, *ate);
                if (x1 - x0).hypot(y1 - y0) < 3.0 { return Err("Arraste para desenhar a forma.".into()); }
                let w = 2.0;
                // O contorno fica por dentro do /Rect (meia espessura); a linha precisa de folga para a ponta da seta.
                let m = match tipo { FormaComentario::Linha => w, FormaComentario::Seta => w + 10.0, _ => w / 2.0 };
                let c = [x0.min(x1) - m, y0.min(y1) - m, x0.max(x1) + m, y0.max(y1) + m];
                d.set("C", VERMELHO.iter().map(|&v| v.into()).collect::<Vec<Object>>());
                d.set("BS", dictionary! { "W" => w });
                match tipo {
                    FormaComentario::Retangulo => d.set("Subtype", "Square"),
                    FormaComentario::Elipse => d.set("Subtype", "Circle"),
                    FormaComentario::Linha | FormaComentario::Seta => {
                        d.set("Subtype", "Line");
                        d.set("L", vec![x0.into(), y0.into(), x1.into(), y1.into()]);
                        if *tipo == FormaComentario::Seta { d.set("LE", vec![Object::Name(b"None".to_vec()), Object::Name(b"OpenArrow".to_vec())]); }
                    }
                }
                desenho(self, &mut d, c)?
            }
            AnotacaoNova::Poligono { pontos, fechado, nuvem } => {
                // O ponto de fechar (igual ao primeiro) sai: /Polygon já se fecha sozinho.
                let mut pontos = pontos.clone();
                if *fechado && pontos.len() > 1 && pontos.first() == pontos.last() { pontos.pop(); }
                if pontos.len() < if *fechado { 3 } else { 2 } { return Err("Pontos de menos para a forma.".into()); }
                let (w, raio) = (if *nuvem { 1.5 } else { 2.0 }, 7.0);
                // A nuvem passa para fora dos lados (os arcos vão até 1,6 raio).
                let m = w + if *nuvem { raio * 1.6 } else { 0.0 };
                let c = pontos.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |k, p| [k[0].min(p.0), k[1].min(p.1), k[2].max(p.0), k[3].max(p.1)]);
                let c = [c[0] - m, c[1] - m, c[2] + m, c[3] + m];
                d.set("Subtype", if *fechado { "Polygon" } else { "PolyLine" });
                d.set("C", VERMELHO.iter().map(|&v| v.into()).collect::<Vec<Object>>());
                d.set("BS", dictionary! { "W" => w });
                d.set("Vertices", pontos.iter().flat_map(|p| [p.0.into(), p.1.into()]).collect::<Vec<Object>>());
                if !(*nuvem && *fechado) { desenho(self, &mut d, c)? } else {
                    d.set("BE", dictionary! { "S" => "C", "I" => 1 });
                    let conteudo = format!("{} RG {w} w 1 J 1 j\n{:.2} {:.2} m{} s", cor(VERMELHO), pontos[0].0, pontos[0].1, arcos_de_nuvem(&pontos, raio));
                    (c, self.aparencia(c, conteudo, Dictionary::new()))
                }
            }
            AnotacaoNova::Carimbo { caixa: c, titulo, detalhe } => {
                let tinta = cor_do_carimbo(titulo);
                d.set("Subtype", "Stamp");
                d.set("Name", lopdf::Object::Name(titulo.replace(' ', "").into_bytes()));
                d.set("Contents", texto_pdf(format!("{titulo} {detalhe}").trim()));
                d.set("C", tinta.iter().map(|&v| v.into()).collect::<Vec<Object>>());
                let (conteudo, rec) = desenho_carimbo(*c, titulo, detalhe, tinta);
                (*c, self.aparencia(*c, conteudo, rec))
            }
        };
        let caixa = if girada {
            let m = matriz_da_vista(giro);
            if let Ok(f) = self.documento.get_object_mut(ap).and_then(Object::as_stream_mut) { f.dict.set("Matrix", m.iter().map(|&v| v.into()).collect::<Vec<Object>>()); }
            caixa_por(caixa, |(u, v)| (m[0] * u + m[2] * v, m[1] * u + m[3] * v))
        } else { caixa };
        d.set("Rect", retangulo(caixa));
        d.set("P", Object::Reference(id));
        d.set("AP", dictionary! { "N" => Object::Reference(ap) });
        let anotacao = self.documento.add_object(d);
        self.por_anotacao(id, anotacao)
    }

    /// Comentários sem /AP (Okular, pdf-lib, scripts gravam só o /Rect, a cor e os pontos) ficavam invisíveis:
    /// o desenho só aparece com a aparência. Faz uma pelo tipo, com a cor (/C, /IC) e a espessura (/BS /W), e
    /// devolve quantas. Não marca o documento como alterado: é o desenho do que já está no arquivo. Documento
    /// assinado fica como está (um objeto novo mudaria o que a assinatura cobre ao salvar).
    // shortcut: anotação escrita direto na lista /Annots (sem referência) fica sem desenho; tratar se aparecer.
    pub fn desenhar_comentarios_sem_aparencia(&mut self) -> usize {
        let assinado = self.documento.objects.values().any(|o| o.as_dict().is_ok_and(|d| d.has(b"ByteRange")));
        if assinado { return 0; }
        let sem: Vec<ObjectId> = crate::paginas_numeradas(&self.documento).flat_map(|(_, p)| self.lista_anotacoes(p))
            .filter_map(|o| o.as_reference().ok())
            .filter(|r| self.documento.get_dictionary(*r).is_ok_and(|d| !d.has(b"AP") && d.get(b"Subtype").and_then(Object::as_name)
                .is_ok_and(|t| tipo_de_comentario(t).is_some() && t != b"Popup")))
            .collect();
        let mut n = 0;
        for id in sem {
            let Ok(d) = self.documento.get_dictionary(id) else { continue };
            let Some((conteudo, recursos, caixa)) = aparencia_pelo_tipo(d) else { continue };
            let ap = self.aparencia(caixa, conteudo, recursos);
            if let Ok(d) = self.documento.get_dictionary_mut(id) { d.set("AP", dictionary! { "N" => Object::Reference(ap) }); n += 1; }
        }
        n
    }

    /// Caixas (dos QuadPoints) das marcas `sub` (Highlight, Underline…) que a página já tem.
    fn trechos_marcados(&self, pagina: lopdf::ObjectId, sub: &[u8]) -> Vec<[f32; 4]> {
        self.lista_anotacoes(pagina).iter().filter_map(|o| match o { Object::Reference(r) => self.documento.get_dictionary(*r).ok(), o => o.as_dict().ok() })
            .filter(|d| d.get(b"Subtype").and_then(Object::as_name).ok() == Some(sub))
            .flat_map(|d| {
                let n: Vec<f32> = d.get(b"QuadPoints").and_then(Object::as_array).map(|v| v.iter().filter_map(|x| x.as_float().ok()).collect()).unwrap_or_default();
                caixas_dos_quadros(&n)
            }).collect()
    }

    /// Comentários de todas as páginas (sem links, campos de formulário e balões).
    pub fn anotacoes(&self) -> Vec<Anotacao> {
        let mut todas = Vec::new();
        for (pagina, id) in crate::paginas_numeradas(&self.documento) {
            let lista = self.lista_anotacoes(id);
            for (indice, o) in lista.iter().enumerate() {
                let d = match o { Object::Reference(r) => self.documento.get_dictionary(*r).ok(), o => o.as_dict().ok() };
                let Some(d) = d else { continue };
                let Some(tipo) = tipo_de_comentario(d.get(b"Subtype").and_then(Object::as_name).unwrap_or(b"")) else { continue };
                let texto_de = |k: &[u8]| d.get(k).ok().and_then(|o| lopdf::decode_text_string(o).ok()).unwrap_or_default();
                let n: Vec<f32> = d.get(b"Rect").and_then(Object::as_array).map(|v| v.iter().filter_map(|x| x.as_float().ok()).collect()).unwrap_or_default();
                let caixa = if n.len() == 4 { [n[0].min(n[2]), n[1].min(n[3]), n[0].max(n[2]), n[1].max(n[3])] } else { [0.0; 4] };
                let data = d.get(b"M").ok().and_then(|o| o.as_str().ok()).map(|b| crate::revisao::data_legivel(&String::from_utf8_lossy(b))).unwrap_or_default();
                let responde_a = d.get(b"IRT").and_then(Object::as_reference).ok()
                    .and_then(|r| lista.iter().position(|o| o.as_reference().ok() == Some(r)));
                todas.push(Anotacao { pagina, indice, tipo, texto: texto_de(b"Contents"), autor: texto_de(b"T"), caixa, responde_a, data,
                    estado: d.get(b"State").ok().and_then(|o| lopdf::decode_text_string(o).ok()),
                    opacidade: d.get(b"CA").and_then(Object::as_float).ok().filter(|v| v.is_finite()).map_or(1.0, |v| v.clamp(0.0, 1.0)),
                    cor: d.get(b"C").and_then(Object::as_array).ok().and_then(|c| match c.iter().map(|x| x.as_float().ok()).collect::<Option<Vec<f32>>>()?[..] {
                        [r, g, b] => Some([r, g, b].map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 })), _ => None }).unwrap_or([0.0; 3]) });
            }
        }
        todas
    }

    /// Apaga a anotação `indice` da página (e o balão dela, se tiver).
    pub fn apagar_anotacao(&mut self, pagina: u32, indice: usize) -> Result<(), String> {
        let id = self.id_pagina(pagina)?;
        let mut lista = self.lista_anotacoes(id);
        if indice >= lista.len() { return Err("Esse comentário não existe mais.".into()); }
        let alvo = lista.remove(indice);
        if let Object::Reference(r) = alvo {
            // Vão junto o balão (/Parent) e as respostas e marcas de estado (/IRT), e as deles, em cadeia
            // (resposta de resposta, balão de cada resposta): senão ficavam soltas, como comentários novos.
            let mut fora = std::collections::HashSet::from([r]);
            loop {
                let antes = fora.len();
                for o in &lista {
                    let Ok(x) = o.as_reference() else { continue };
                    let ligado = self.documento.get_dictionary(x).is_ok_and(|d|
                        [&b"Parent"[..], b"IRT"].iter().any(|k| d.get(k).and_then(Object::as_reference).is_ok_and(|p| fora.contains(&p))));
                    if ligado { fora.insert(x); }
                }
                if fora.len() == antes { break; }
            }
            lista.retain(|o| !o.as_reference().is_ok_and(|x| fora.contains(&x)));
        }
        self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Annots", lista);
        self.modificado = true;
        Ok(())
    }

    /// OCProperties e a configuração padrão (/D) dela, já resolvidas.
    fn config_camadas(&self) -> Option<(Dictionary, Dictionary)> {
        let resolver = |o: &Object| match o { Object::Reference(r) => self.documento.get_dictionary(*r).ok().cloned(), o => o.as_dict().ok().cloned() };
        let props = resolver(self.documento.catalog().ok()?.get(b"OCProperties").ok()?)?;
        let d = resolver(props.get(b"D").ok()?)?;
        Some((props, d))
    }

    /// Camadas do documento, na ordem do /OCGs, com a visibilidade padrão.
    pub fn camadas(&self) -> Vec<Camada> {
        let Some((props, d)) = self.config_camadas() else { return vec![] };
        let ids = |o: Result<&Object, lopdf::Error>| -> Vec<ObjectId> {
            o.and_then(Object::as_array).map(|v| v.iter().filter_map(|x| x.as_reference().ok()).collect()).unwrap_or_default()
        };
        let base_off = d.get(b"BaseState").and_then(Object::as_name).is_ok_and(|n| n == b"OFF");
        let (on, off, travadas) = (ids(d.get(b"ON")), ids(d.get(b"OFF")), ids(d.get(b"Locked")));
        ids(props.get(b"OCGs")).into_iter().map(|id| {
            let nome = self.documento.get_dictionary(id).ok().and_then(|g| g.get(b"Name").ok())
                .and_then(|n| lopdf::decode_text_string(n).ok()).unwrap_or_else(|| format!("Camada {}", id.0));
            let visivel = if off.contains(&id) { false } else if on.contains(&id) { true } else { !base_off };
            Camada { id, nome, visivel, travada: travadas.contains(&id), uso: crate::camadas::uso_da_camada(self, id) }
        }).collect()
    }

    /// Liga ou desliga a camada na configuração padrão (vale para todo leitor).
    pub fn mostrar_camada(&mut self, id: (u32, u16), visivel: bool) -> Result<(), String> {
        let (mut props, mut d) = self.config_camadas().ok_or("Este PDF não tem camadas.")?;
        let tirar = |d: &mut Dictionary, k: &[u8]| {
            let v: Vec<Object> = d.get(k).and_then(Object::as_array).cloned().unwrap_or_default()
                .into_iter().filter(|o| o.as_reference().ok() != Some(id)).collect();
            d.set(k.to_vec(), v);
        };
        tirar(&mut d, b"ON");
        tirar(&mut d, b"OFF");
        let chave: &[u8] = if visivel { b"ON" } else { b"OFF" };
        let mut v = d.get(chave).and_then(Object::as_array).cloned().unwrap_or_default();
        v.push(Object::Reference(id));
        d.set(chave.to_vec(), v);
        // Grava de volta onde estava: objeto próprio ou dentro do pai.
        let props_ref = self.documento.catalog().ok().and_then(|c| c.get(b"OCProperties").ok()).and_then(|o| o.as_reference().ok());
        match props.get(b"D").ok().and_then(|o| o.as_reference().ok()) {
            Some(r) => { self.documento.objects.insert(r, Object::Dictionary(d)); }
            None => props.set("D", d),
        }
        match props_ref {
            Some(r) => { self.documento.objects.insert(r, Object::Dictionary(props)); }
            None => self.documento.catalog_mut().map_err(|e| e.to_string())?.set("OCProperties", props),
        }
        self.modificado = true;
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::objetos::testes::pdf_com;

    #[test]
    fn comentarios_entram_e_saem() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Texto para destacar) Tj ET");
        let (caixas, texto) = pdf.caixas_de_texto(1, [60.0, 690.0, 300.0, 720.0]).unwrap();
        assert_eq!((caixas.len(), texto.as_str()), (1, "Texto para destacar"));
        pdf.anotar(1, &AnotacaoNova::Marcacao { tipo: Marcacao::Destacar, caixas, texto }, "Ana").unwrap();
        pdf.anotar(1, &AnotacaoNova::Nota { ponto: (300.0, 700.0), texto: "Olá".into() }, "Ana").unwrap();
        pdf.anotar(1, &AnotacaoNova::Carimbo { caixa: [300.0, 400.0, 450.0, 450.0], titulo: "Aprovado".into(), detalhe: "Ana · 19/10/2026".into() }, "").unwrap();
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let lista = pdf.anotacoes();
        assert_eq!(lista.iter().map(|a| a.tipo).collect::<Vec<_>>(), ["Destaque", "Nota", "Carimbo"]);
        // Destacar de novo o mesmo trecho não empilha outro destaque.
        let mut outra = pdf.clone();
        let (caixas, texto) = outra.caixas_de_texto(1, [60.0, 690.0, 300.0, 720.0]).unwrap();
        assert!(outra.anotar(1, &AnotacaoNova::Marcacao { tipo: Marcacao::Destacar, caixas, texto }, "Ana").is_err());
        assert_eq!((lista[1].texto.as_str(), lista[1].autor.as_str()), ("Olá", "Ana"));
        let mut pdf = pdf;
        pdf.apagar_anotacao(1, 1).unwrap();
        assert_eq!(pdf.anotacoes().len(), 2);
        assert!(data_pdf().starts_with("D:20"));
    }

    #[test]
    fn comentario_com_letra_fica_de_pe_em_pagina_girada() {
        let mut pdf = pdf_com("q Q");
        let pg = pdf.id_pagina(1).unwrap();
        pdf.documento.get_dictionary_mut(pg).unwrap().set("Rotate", 90);
        let caixa = [300.0, 400.0, 450.0, 450.0];
        pdf.anotar(1, &AnotacaoNova::Carimbo { caixa, titulo: "Aprovado".into(), detalhe: String::new() }, "").unwrap();
        pdf.anotar(1, &AnotacaoNova::CaixaTexto { caixa, texto: "oi".into() }, "").unwrap();
        // Destaque segue o texto da página: sem giro na aparência.
        pdf.anotar(1, &AnotacaoNova::Forma { tipo: FormaComentario::Retangulo, de: (10.0, 10.0), ate: (60.0, 60.0) }, "").unwrap();
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let lista = pdf.lista_anotacoes(pdf.id_pagina(1).unwrap());
        let num = |o: &Object| o.as_float().unwrap();
        for (i, girada) in [(0, true), (1, true), (2, false)] {
            let d = pdf.documento.get_dictionary(lista[i].as_reference().unwrap()).unwrap();
            let ap = d.get(b"AP").unwrap().as_dict().unwrap().get(b"N").unwrap().as_reference().unwrap();
            let f = pdf.documento.get_object(ap).unwrap().as_stream().unwrap();
            assert_eq!(f.dict.has(b"Matrix"), girada);
            if !girada { continue; }
            let m: Vec<f32> = f.dict.get(b"Matrix").unwrap().as_array().unwrap().iter().map(num).collect();
            assert_eq!(m, [0.0, 1.0, -1.0, 0.0, 0.0, 0.0]);
            // A caixa (na vista: 50 de largura, 150 de altura) volta pela /Matrix ao lugar escolhido na página.
            let r: Vec<f32> = d.get(b"Rect").unwrap().as_array().unwrap().iter().map(num).collect();
            let b: Vec<f32> = f.dict.get(b"BBox").unwrap().as_array().unwrap().iter().map(num).collect();
            assert_eq!((b[2] - b[0], b[3] - b[1]), (50.0, 150.0));
            assert_eq!(r, caixa);
        }
    }

    #[test]
    fn comentario_sem_aparencia_ganha_desenho() {
        let mut pdf = pdf_com("BT /F1 14 Tf 72 700 Td (Texto marcado aqui) Tj ET");
        let pg = pdf.id_pagina(1).unwrap();
        let n = |v: &[f32]| v.iter().map(|&x| x.into()).collect::<Vec<Object>>();
        let sem_ap = [
            dictionary! { "Subtype" => "Square", "Rect" => n(&[100.0, 500.0, 200.0, 560.0]), "C" => n(&[0.0, 0.0, 1.0]), "IC" => n(&[1.0, 1.0, 0.0]) },
            dictionary! { "Subtype" => "Circle", "Rect" => n(&[220.0, 500.0, 320.0, 560.0]), "BS" => dictionary! { "W" => 3 } },
            dictionary! { "Subtype" => "Line", "Rect" => n(&[100.0, 400.0, 300.0, 450.0]), "L" => n(&[100.0, 400.0, 300.0, 450.0]) },
            dictionary! { "Subtype" => "Ink", "Rect" => n(&[350.0, 400.0, 450.0, 500.0]), "InkList" => vec![Object::Array(n(&[350.0, 400.0, 400.0, 500.0, 450.0, 400.0]))] },
            dictionary! { "Subtype" => "Polygon", "Rect" => n(&[100.0, 250.0, 200.0, 350.0]), "Vertices" => n(&[100.0, 250.0, 200.0, 250.0, 150.0, 350.0]) },
            dictionary! { "Subtype" => "Highlight", "Rect" => n(&[72.0, 695.0, 250.0, 715.0]), "QuadPoints" => n(&[72.0, 715.0, 250.0, 715.0, 72.0, 695.0, 250.0, 695.0]) },
            dictionary! { "Subtype" => "StrikeOut", "Rect" => n(&[72.0, 695.0, 150.0, 715.0]), "QuadPoints" => n(&[72.0, 715.0, 150.0, 715.0, 72.0, 695.0, 150.0, 695.0]) },
            dictionary! { "Subtype" => "FreeText", "Rect" => n(&[300.0, 250.0, 500.0, 350.0]), "DA" => Object::string_literal("/Helv 12 Tf 0 0 1 rg"), "C" => n(&[0.9, 0.95, 1.0]), "Contents" => lopdf::text_string("Comentário de outro programa, sem desenho") },
            dictionary! { "Subtype" => "Text", "Rect" => n(&[450.0, 680.0, 470.0, 700.0]), "Contents" => Object::string_literal("nota") },
            dictionary! { "Subtype" => "Caret", "Rect" => n(&[250.0, 690.0, 258.0, 700.0]) },
            dictionary! { "Subtype" => "Stamp", "Rect" => n(&[350.0, 100.0, 550.0, 160.0]), "Name" => "NotApproved" },
            dictionary! { "Subtype" => "FileAttachment", "Rect" => n(&[520.0, 700.0, 536.0, 724.0]) },
            dictionary! { "Subtype" => "Link", "Rect" => n(&[0.0, 0.0, 9.0, 9.0]) },
        ];
        let ids: Vec<Object> = sem_ap.into_iter().map(|mut d| { d.set("Type", "Annot"); pdf.documento.add_object(d).into() }).collect();
        pdf.documento.get_dictionary_mut(pg).unwrap().set("Annots", ids.clone());
        pdf.modificado = false;
        assert_eq!(pdf.desenhar_comentarios_sem_aparencia(), 12, "o link fica sem");
        assert!(!pdf.modificado, "abrir não pede para salvar");
        assert_eq!(pdf.desenhar_comentarios_sem_aparencia(), 0, "uma vez só");
        if let Ok(destino) = std::env::var("FEATHERPDF_AMOSTRA") { std::fs::write(destino, pdf.serializar().unwrap()).unwrap(); }
        // Assinado: nada muda.
        let mut assinado = pdf_com("q Q");
        let a = assinado.documento.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Square", "Rect" => n(&[1.0, 1.0, 9.0, 9.0]) });
        let pg = assinado.id_pagina(1).unwrap();
        assinado.documento.get_dictionary_mut(pg).unwrap().set("Annots", vec![Object::Reference(a)]);
        assinado.documento.add_object(dictionary! { "Type" => "Sig", "ByteRange" => n(&[0.0, 1.0, 2.0, 3.0]) });
        assert_eq!(assinado.desenhar_comentarios_sem_aparencia(), 0);
    }

    #[test]
    fn cor_do_carimbo_pelo_titulo() {
        let verde = [0.13, 0.55, 0.25];
        assert_eq!(cor_do_carimbo("Aprovado"), verde);
        assert_eq!(cor_do_carimbo("Approved"), verde);
        assert_eq!(cor_do_carimbo("Não aprovado"), VERMELHO);
        assert_eq!(cor_do_carimbo("Not Approved"), VERMELHO);
        assert_eq!(cor_do_carimbo("Rascunho"), AZUL);
    }

    #[test]
    fn camadas_ligam_e_desligam() {
        let mut pdf = pdf_com("q Q");
        let g = pdf.documento.add_object(dictionary! { "Type" => "OCG", "Name" => lopdf::text_string("Elétrica") });
        let props = dictionary! { "OCGs" => vec![Object::Reference(g)], "D" => dictionary! { "Order" => vec![Object::Reference(g)] } };
        pdf.documento.catalog_mut().unwrap().set("OCProperties", props);
        assert_eq!(pdf.camadas()[0].visivel, true);
        pdf.mostrar_camada(g, false).unwrap();
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!((pdf.camadas()[0].nome.as_str(), pdf.camadas()[0].visivel), ("Elétrica", false));
    }

    #[test]
    fn formas_de_revisao() {
        let mut pdf = crate::testes::pdf_teste();
        for (tipo, de, ate) in [(FormaComentario::Retangulo, (100.0, 100.0), (200.0, 150.0)), (FormaComentario::Elipse, (200.0, 300.0), (100.0, 250.0)),
                                (FormaComentario::Linha, (50.0, 50.0), (150.0, 60.0)), (FormaComentario::Seta, (300.0, 300.0), (300.0, 400.0))] {
            pdf.anotar(1, &AnotacaoNova::Forma { tipo, de, ate }, "Ana").unwrap();
        }
        assert!(pdf.anotar(1, &AnotacaoNova::Forma { tipo: FormaComentario::Linha, de: (5.0, 5.0), ate: (6.0, 6.0) }, "").is_err(), "clique sem arrastar");
        let mut pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let a = pdf.anotacoes();
        assert_eq!(a.iter().map(|a| a.tipo).collect::<Vec<_>>(), ["Retângulo", "Elipse", "Linha", "Linha"]);
        assert_eq!(a[1].caixa, [99.0, 249.0, 201.0, 301.0], "caixa em ordem mesmo arrastando para trás, com meia espessura de folga (o traço fica por dentro)");
        assert!(a[3].caixa[3] >= 400.0 + 10.0, "a seta tem folga para a ponta");
        pdf.anotar(1, &AnotacaoNova::Poligono { pontos: vec![(10.0, 10.0), (60.0, 10.0), (35.0, 50.0), (10.0, 10.0)], fechado: true, nuvem: false }, "").unwrap();
        pdf.anotar(1, &AnotacaoNova::Poligono { pontos: vec![(10.0, 100.0), (60.0, 120.0), (90.0, 100.0)], fechado: false, nuvem: false }, "").unwrap();
        pdf.anotar(1, &AnotacaoNova::Poligono { pontos: vec![(200.0, 200.0), (300.0, 200.0), (300.0, 260.0)], fechado: true, nuvem: true }, "").unwrap();
        assert!(pdf.anotar(1, &AnotacaoNova::Poligono { pontos: vec![(1.0, 1.0), (5.0, 5.0), (1.0, 1.0)], fechado: true, nuvem: false }, "").is_err(), "dois pontos não fecham");
        let tipos: Vec<_> = pdf.anotacoes().iter().map(|a| a.tipo).collect();
        assert_eq!(&tipos[4..], ["Polígono", "Polilinha", "Polígono"]);
        let nuvem = pdf.lista_anotacoes(pdf.id_pagina(1).unwrap())[6].as_reference().unwrap();
        let d = pdf.documento.get_dictionary(nuvem).unwrap();
        assert_eq!(d.get(b"BE").unwrap().as_dict().unwrap().get(b"S").unwrap().as_name().unwrap(), b"C", "borda de nuvem do Acrobat");
        let r: Vec<f32> = d.get(b"Rect").unwrap().as_array().unwrap().iter().map(|x| x.as_float().unwrap()).collect();
        assert!(r[0] < 200.0 - 11.0 && r[3] > 260.0 + 11.0, "a caixa cobre os arcos: {r:?}");
        let id = pdf.id_pagina(1).unwrap();
        let ultimo = pdf.lista_anotacoes(id)[4].as_reference().unwrap();
        assert_eq!(pdf.documento.get_dictionary(ultimo).unwrap().get(b"Vertices").unwrap().as_array().unwrap().len(), 6, "o ponto de fechar repetido sai");
        // A cor troca depois, como nas outras formas.
        pdf.definir_cor(1, a[0].indice, [0.1, 0.35, 0.85], None).unwrap();
        assert_eq!(pdf.anotacoes()[0].cor, [0.1, 0.35, 0.85]);
    }
}
