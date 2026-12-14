//! Comprimir e proteger com senha. As duas devolvem os bytes de uma cópia;
//! o documento aberto não muda.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use lopdf::encryption::crypt_filters::{Aes128CryptFilter, Aes256CryptFilter, CryptFilter};
use lopdf::{Document, EncryptionState, EncryptionVersion, Object, ObjectId, Permissions, SaveOptions};

use crate::objetos::{mult, Matriz};
use crate::DocumentoPdf;

/// Onde estão os bytes do arquivo (para "Onde está o peso").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Peso { pub imagens: u64, pub fontes: u64, pub resto: u64 }

/// Imagem lida do PDF para o adaptador reamostrar: `dados` é o JPEG cru
/// (`jpeg`) ou os pixels de 8 bits, `componentes` por pixel (1 ou 3).
pub struct ImagemCrua<'a> { pub largura: u32, pub altura: u32, pub componentes: u8, pub jpeg: bool, pub dados: &'a [u8] }

/// Reamostra a imagem para caber em `lado` px no lado maior (sem aumentar) e grava em JPEG
/// com a `qualidade` (1–100); devolve o JPEG e o tamanho dele.
pub type Reamostrar<'a> = &'a dyn Fn(ImagemCrua<'_>, u32, u8) -> Option<(Vec<u8>, u32, u32)>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpcoesCompressao {
    /// Resolução das imagens no tamanho em que aparecem na página (`None`: não mexe nelas).
    pub dpi: Option<f32>,
    /// Qualidade do JPEG regravado (1–100).
    pub qualidade: u8,
    /// Miniaturas, dados privados de editor (PieceInfo, em qualquer objeto), imagens alternativas,
    /// dados de captura web, streams vazios e links e marcadores
    /// que levam a página que não existe.
    pub limpar: bool,
    pub anexos: bool,
    /// Recomprime os streams sem perda com o zopfli: ~8% menor, bem mais lento.
    pub zopfli: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// `editar` muda o conteúdo; `montar` insere, gira e exclui páginas (bits separados, como no Acrobat).
pub struct Permissoes { pub imprimir: bool, pub alta_qualidade: bool, pub copiar: bool, pub preencher: bool, pub comentar: bool, pub editar: bool, pub montar: bool,
    /// Leitor de tela pode extrair o texto (ligado por padrão: desligar tira o acesso de quem não enxerga).
    pub leitor_de_tela: bool }

impl Permissoes {
    fn bits(self) -> Permissions {
        let mut p = Permissions::empty();
        for (sim, bit) in [
            (self.imprimir, Permissions::PRINTABLE), (self.imprimir && self.alta_qualidade, Permissions::PRINTABLE_IN_HIGH_QUALITY),
            (self.copiar, Permissions::COPYABLE), (self.preencher, Permissions::FILLABLE),
            (self.comentar, Permissions::ANNOTABLE), (self.editar, Permissions::MODIFIABLE), (self.montar, Permissions::ASSEMBLABLE),
            (self.leitor_de_tela || self.copiar, Permissions::COPYABLE_FOR_ACCESSIBILITY),
        ] { if sim { p |= bit; } }
        p
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Protecao {
    /// Vazia: abre sem senha (só as permissões valem).
    pub senha_abrir: String,
    /// O que fica liberado e a senha de quem pode mudar isso.
    pub limitar: Option<(Permissoes, String)>,
    /// AES-256 (PDF 2.0); `false` usa AES-128 para leitores antigos.
    pub aes256: bool,
}

pub(crate) fn aleatorio<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| format!("Sem fonte de números aleatórios: {e}"))?;
    Ok(b)
}

fn gravar(doc: &mut Document) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let opcoes = SaveOptions::builder().use_object_streams(true).use_xref_streams(true).compression_level(9).build();
    doc.save_with_options(&mut bytes, opcoes).map_err(|e| format!("Falha ao gravar o PDF: {e}"))?;
    Ok(bytes)
}

pub(crate) fn eh_imagem(o: &Object) -> bool {
    matches!(o, Object::Stream(s) if s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Image"))
}

/// Ids dos programas de fonte (FontFile, FontFile2, FontFile3) citados pelos descritores.
fn programas_de_fonte(doc: &Document) -> HashSet<ObjectId> {
    doc.objects.values().filter_map(|o| o.as_dict().ok())
        .filter(|d| d.get(b"Type").and_then(Object::as_name).is_ok_and(|n| n == b"FontDescriptor"))
        .flat_map(|d| [&b"FontFile"[..], b"FontFile2", b"FontFile3"].into_iter().filter_map(|k| d.get(k).and_then(Object::as_reference).ok()))
        .collect()
}

/// Troca as referências por `mapa` em todo o objeto.
pub(crate) fn trocar_refs(o: &mut Object, mapa: &HashMap<ObjectId, ObjectId>) {
    trocar_refs_ate(o, mapa, 0);
}

/// O objeto vem do arquivo: aninhamento sem teto estourava a pilha (PDF feito para isso).
fn trocar_refs_ate(o: &mut Object, mapa: &HashMap<ObjectId, ObjectId>, fundo: u32) {
    if fundo > 256 { return; }
    match o {
        Object::Reference(id) => if let Some(n) = mapa.get(id) { *id = *n },
        Object::Array(a) => a.iter_mut().for_each(|x| trocar_refs_ate(x, mapa, fundo + 1)),
        Object::Dictionary(d) => d.iter_mut().for_each(|(_, x)| trocar_refs_ate(x, mapa, fundo + 1)),
        Object::Stream(s) => s.dict.iter_mut().for_each(|(_, x)| trocar_refs_ate(x, mapa, fundo + 1)),
        _ => {}
    }
}

/// Streams iguais (mesmo dicionário e mesmo conteúdo) viram um só: a mesma
/// logo repetida em cada página costuma vir duplicada.
fn juntar_iguais(doc: &mut Document) -> usize {
    let mut vistos: HashMap<(String, &[u8]), ObjectId> = HashMap::new();
    let mut mapa = HashMap::new();
    for (id, o) in &doc.objects {
        if let Object::Stream(s) = o {
            let chave = (format!("{:?}", s.dict), s.content.as_slice());
            match vistos.get(&chave) { Some(&primeiro) => { mapa.insert(*id, primeiro); } None => { vistos.insert(chave, *id); } }
        }
    }
    if mapa.is_empty() { return 0; }
    for id in mapa.keys() { doc.objects.remove(id); }
    for o in doc.objects.values_mut() { trocar_refs(o, &mapa); }
    trocar_refs_no_trailer(doc, &mapa);
    mapa.len()
}

fn trocar_refs_no_trailer(doc: &mut Document, mapa: &HashMap<ObjectId, ObjectId>) {
    for (_, x) in doc.trailer.iter_mut() { trocar_refs(x, mapa); }
}

/// Componentes por pixel do espaço de cor, quando dá para reamostrar.
fn componentes(doc: &Document, cs: &Object) -> Option<u8> {
    match cs {
        Object::Name(n) if n == b"DeviceRGB" => Some(3),
        Object::Name(n) if n == b"DeviceGray" => Some(1),
        Object::Reference(id) => componentes(doc, doc.get_object(*id).ok()?),
        Object::Array(a) if a.first().and_then(|x| x.as_name().ok()) == Some(b"ICCBased") => {
            let perfil = doc.get_object(a.get(1)?.as_reference().ok()?).ok()?.as_stream().ok()?;
            match perfil.dict.get(b"N").and_then(Object::as_i64).ok()? { 1 => Some(1), 3 => Some(3), _ => None }
        }
        _ => None,
    }
}

/// A foto `id` lida de `doc` (corpo de `DocumentoPdf::extrair_foto`, sem o resto do documento).
pub(crate) fn extrair_foto_de(doc: &Document, pagina: u32, id: ObjectId) -> Option<ImagemExtraida> {
    let s = doc.get_object(id).and_then(Object::as_stream).ok()?;
    let num = |k: &[u8]| s.dict.get(k).and_then(Object::as_i64).ok().and_then(|n| u32::try_from(n).ok());
    // JPEG sai como está, em qualquer espaço de cor: é o arquivo original da foto.
    // Com /Decode o PDF inverte as cores por fora do JPEG; só o JPEG com a marca Adobe (que os
    // leitores de JPEG já desinvertem) sai certo assim. Os outros caem no ler_imagem, que recusa.
    // Marcador APP14 (FF EE, tamanho, "Adobe"), não a palavra solta (o XMP também a tem); e só em CMYK,
    // onde a inversão Adobe existe: um JPEG RGB com /Decode invertido é um negativo de propósito.
    let inverte = s.dict.get(b"Decode").and_then(Object::as_array).is_ok_and(|d| d.iter().enumerate()
        .any(|(i, v)| v.as_float().map_or(true, |v| v != (i % 2) as f32)));
    // JPEG embrulhado de novo em filtros sem perda ([/FlateDecode /DCTDecode], de otimizadores de PDF):
    // desfeitos esses, sobra o arquivo JPEG.
    let filtros = s.filters().unwrap_or_default();
    let jpeg = match filtros.split_last() {
        Some((&b"DCTDecode", [])) => Some(s.content.clone()),
        Some((&b"DCTDecode", antes)) => {
            let mut sem_dct = s.clone();
            sem_dct.dict.set("Filter", antes.iter().map(|f| Object::Name(f.to_vec())).collect::<Vec<Object>>());
            sem_dct.decompressed_content_with_limit(crate::TETO_FLUXO).ok()
        }
        _ => None,
    };
    if let (Some(jpeg), Some(l), Some(a)) = (jpeg, num(b"Width"), num(b"Height")) {
        let adobe_cmyk = s.dict.get(b"ColorSpace").and_then(Object::as_name).ok() == Some(b"DeviceCMYK")
            && jpeg[..jpeg.len().min(1 << 16)].windows(9).any(|w| w[..2] == [0xFF, 0xEE] && &w[4..] == b"Adobe");
        if !inverte || adobe_cmyk { return Some(ImagemExtraida { pagina, largura: l, altura: a, componentes: 3, jpeg: true, dados: jpeg }); }
    }
    if let Some((largura, altura, dados)) = paleta_em_rgb(doc, s) {
        return Some(ImagemExtraida { pagina, largura, altura, componentes: 3, jpeg: false, dados });
    }
    let (largura, altura, componentes, jpeg, dados) = ler_imagem(doc, id)?;
    Some(ImagemExtraida { pagina, largura, altura, componentes, jpeg, dados })
}

/// Imagem de paleta (/Indexed sobre RGB ou cinza, 1 a 8 bits) em RGB de 8 bits: `(largura, altura, rgb)`.
/// A máscara de cor (/Mask) se perde: a foto sai opaca.
fn paleta_em_rgb(doc: &Document, s: &lopdf::Stream) -> Option<(u32, u32, Vec<u8>)> {
    let d = &s.dict;
    let num = |k: &[u8]| d.get(k).and_then(Object::as_i64).ok();
    let (w, h, bpc) = (u32::try_from(num(b"Width")?).ok()?, u32::try_from(num(b"Height")?).ok()?, num(b"BitsPerComponent")?);
    if ![1, 2, 4, 8].contains(&bpc) || w == 0 || h == 0 || (w as u64) * (h as u64) * 3 > TETO_IMAGEM { return None; }
    let mut cs = d.get(b"ColorSpace").ok()?;
    if let Object::Reference(r) = cs { cs = doc.get_object(*r).ok()?; }
    let a = cs.as_array().ok()?;
    if a.first().and_then(|x| x.as_name().ok()) != Some(b"Indexed") || a.len() < 4 { return None; }
    let base = componentes(doc, &a[1])?;
    let maximo = a[2].as_i64().ok()?;
    // /Decode só se for o neutro da paleta ([0 2^bpc-1]).
    if let Ok(dec) = d.get(b"Decode").and_then(Object::as_array) {
        let v: Vec<f32> = dec.iter().filter_map(|x| x.as_float().ok()).collect();
        if v != [0.0, ((1 << bpc) - 1) as f32] { return None; }
    }
    let tabela = match &a[3] {
        Object::String(b, _) => b.clone(),
        Object::Reference(r) => match doc.get_object(*r).ok()? {
            Object::String(b, _) => b.clone(),
            Object::Stream(t) => t.decompressed_content_with_limit(1 << 16).ok()?,
            _ => return None,
        },
        Object::Stream(t) => t.decompressed_content_with_limit(1 << 16).ok()?,
        _ => return None,
    };
    let dados = if s.filters().is_ok_and(|f| !f.is_empty()) { s.decompressed_content_with_limit(crate::TETO_FLUXO).ok()? } else { s.content.clone() };
    // Cada linha começa num byte novo.
    let por_linha = (w as usize * bpc as usize).div_ceil(8);
    if dados.len() < por_linha * h as usize { return None; }
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    for linha in dados.chunks_exact(por_linha).take(h as usize) {
        for x in 0..w as usize {
            let bit = x * bpc as usize;
            let i = ((linha[bit / 8] >> (8 - bpc as usize - bit % 8)) & ((1u16 << bpc) - 1) as u8) as i64;
            let k = i.min(maximo) as usize * base as usize;
            let cor = tabela.get(k..k + base as usize)?;
            if base == 1 { rgb.extend([cor[0]; 3]); } else { rgb.extend_from_slice(cor); }
        }
    }
    Some((w, h, rgb))
}

/// Imagem que dá para decodificar: largura, altura, componentes, se é JPEG
/// e os dados (o JPEG cru ou os pixels de 8 bits).
pub(crate) fn ler_imagem(doc: &Document, id: ObjectId) -> Option<(u32, u32, u8, bool, Vec<u8>)> {
    let s = doc.get_object(id).and_then(Object::as_stream).ok()?;
    let d = &s.dict;
    let num = |k: &[u8]| d.get(k).and_then(Object::as_i64).ok();
    let (w, h) = (num(b"Width")?, num(b"Height")?);
    // Máscara de cor, Decode e máscara de bits não sobrevivem ao JPEG.
    if num(b"BitsPerComponent") != Some(8) || d.has(b"Mask") || d.has(b"Decode")
        || d.get(b"ImageMask").and_then(Object::as_bool).unwrap_or(false) || w <= 0 || h <= 0 { return None; }
    let comp = componentes(doc, d.get(b"ColorSpace").ok()?)?;
    let filtros = s.filters().unwrap_or_default();
    if filtros == [&b"DCTDecode"[..]] { return Some((w as u32, h as u32, comp, true, s.content.clone())); }
    if !filtros.iter().all(|f| *f == b"FlateDecode") { return None; }
    let (w, h) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    let esperado = (w as u64).checked_mul(h as u64)?.checked_mul(comp as u64)?;
    if esperado > TETO_IMAGEM { return None; }
    // Descomprime com teto antes de confiar no fluxo: 1 KB podia inflar para gigabytes.
    // O preditor (DecodeParms) põe um byte por linha a mais; o lopdf o desfaz depois.
    // Sem /Filter os pixels já estão no fluxo (o lopdf não comprime imagem pequena).
    if filtros.is_empty() { return (s.content.len() as u64 == esperado).then(|| (w, h, comp, false, s.content.clone())); }
    let limite = esperado + h as u64 + 1;
    let cru = crate::inflar_com_teto(&s.content, limite)?;
    let pixels = if d.has(b"DecodeParms") { s.decompressed_content_with_limit(crate::TETO_FLUXO).ok()? } else { cru };
    (pixels.len() as u64 == esperado).then_some((w, h, comp, false, pixels))
}

/// O maior bitmap de imagem que se descomprime (400 MB: uma foto de 10.000 × 13.000 em RGB).
const TETO_IMAGEM: u64 = 400 << 20;

/// Canais do JPEG, lidos do cabeçalho do quadro (SOF0…SOF2).
fn canais_jpeg(jpeg: &[u8]) -> Option<u8> {
    let mut i = 2;
    while i + 9 < jpeg.len() {
        if jpeg[i] != 0xFF { return None; }
        let marca = jpeg[i + 1];
        let tam = u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]) as usize;
        if matches!(marca, 0xC0..=0xC2) { return Some(jpeg[i + 9]); }
        i += 2 + tam;
    }
    None
}

/// O LZW decodifica até o marcador de fim, sem erro e sem passar do teto (o lopdf devolve calado o que
/// conseguiu quando o fluxo está danificado: regravar isso cortaria a página).
fn lzw_inteiro(dados: &[u8], early_change: bool) -> bool {
    use weezl::{decode::Decoder, BitOrder, LzwStatus};
    let mut d = if early_change { Decoder::with_tiff_size_switch(BitOrder::Msb, 8) } else { Decoder::new(BitOrder::Msb, 8) };
    let (mut entrada, mut saida, mut total) = (dados, vec![0u8; 1 << 16], 0usize);
    loop {
        let r = d.decode_bytes(entrada, &mut saida);
        entrada = &entrada[r.consumed_in..];
        total += r.consumed_out;
        if total > crate::TETO_FLUXO { return false; }
        match r.status {
            Ok(LzwStatus::Done) => return true,
            Ok(LzwStatus::Ok) if r.consumed_in > 0 || r.consumed_out > 0 => {}
            _ => return false,
        }
    }
}

/// Fluxos LZW regravados em Flate (sem perda; o LZW é proibido no PDF/A e comprime pior). Só os de um filtro,
/// inteiros (até o marcador de fim) e com /DecodeParms que o lopdf aplica (dicionário; `[<<…>>]` vira ele).
/// Com `estrito`, o primeiro que não dá vira erro; sem, ele fica como estava. Devolve quantos trocou.
pub(crate) fn lzw_para_flate(doc: &mut Document, estrito: bool) -> Result<usize, String> {
    let mut n = 0;
    for o in doc.objects.values_mut() {
        let Object::Stream(s) = o else { continue };
        let Ok(filtros) = s.filters() else { continue };
        if !filtros.iter().any(|x| x == b"LZWDecode") { continue; }
        let parametros = match s.dict.get(b"DecodeParms") {
            Err(_) => Some(None),
            Ok(Object::Dictionary(d)) => Some(Some(d.clone())),
            Ok(Object::Array(a)) if a.len() == 1 => a[0].as_dict().ok().map(|d| Some(d.clone())),
            _ => None,
        };
        let early = parametros.as_ref().and_then(|p| p.as_ref()).and_then(|p| p.get(b"EarlyChange").and_then(Object::as_i64).ok()) != Some(0);
        if filtros.len() != 1 || parametros.is_none() || !lzw_inteiro(&s.content, early) {
            if estrito { return Err("Fluxo LZW danificado ou com outros filtros: não dá para regravar sem perder conteúdo.".into()); }
            continue;
        }
        let antes = s.clone();
        match parametros.flatten() { Some(p) => s.dict.set("DecodeParms", p), None => { s.dict.remove(b"DecodeParms"); } }
        match s.decompress_with_limit(crate::TETO_FLUXO).map_err(|e| e.to_string()).and_then(|_| s.compress().map_err(|e| e.to_string())) {
            Ok(_) => n += 1,
            Err(e) if estrito => return Err(format!("Fluxo LZW: {e}")),
            Err(_) => *s = antes,
        }
    }
    Ok(n)
}

/// Chave na página endireitada, com o ângulo (chave própria: os leitores ignoram).
const MARCA_ENDIREITADA: &[u8] = b"FeatherPDFEndireitada";

pub(crate) fn trocar_por_jpeg(doc: &mut Document, id: ObjectId, jpeg: Vec<u8>, largura: u32, altura: u32) {
    // Já era de um canal (DeviceGray, CalGray, ICCBased com /N 1): fica como está, com o perfil.
    let um_canal = doc.get_object(id).and_then(Object::as_stream).ok().and_then(|s| s.dict.get(b"ColorSpace").ok()).is_some_and(|cs| {
        let cs = doc.dereference(cs).map(|(_, o)| o).unwrap_or(cs);
        match cs {
            Object::Name(n) => n == b"DeviceGray" || n == b"CalGray",
            Object::Array(a) => match a.first().and_then(|n| n.as_name().ok()) {
                Some(b"CalGray") => true,
                Some(b"ICCBased") => a.get(1).and_then(|p| doc.dereference(p).ok()).and_then(|(_, p)| p.as_stream().ok())
                    .and_then(|p| p.dict.get(b"N").and_then(Object::as_i64).ok()) == Some(1),
                _ => false,
            },
            _ => false,
        }
    });
    let Ok(s) = doc.get_object_mut(id).and_then(Object::as_stream_mut) else { return };
    // Colorida que veio de volta em cinza (scan sem cor de verdade): o espaço de cor acompanha; um /Decode
    // de três canais fica só com o par do primeiro.
    let mut mascara = None;
    if canais_jpeg(&jpeg) == Some(1) && !um_canal {
        s.dict.set("ColorSpace", "DeviceGray");
        if let Ok(d) = s.dict.get(b"Decode").and_then(Object::as_array).map(|a| a.iter().take(2).cloned().collect::<Vec<_>>()) { s.dict.set("Decode", d); }
        mascara = s.dict.get(b"SMask").and_then(Object::as_reference).ok();
    }
    s.dict.remove(b"DecodeParms");
    s.dict.set("Filter", Object::Name(b"DCTDecode".to_vec()));
    s.dict.set("Width", largura as i64);
    s.dict.set("Height", altura as i64);
    s.allows_compression = false;
    s.set_content(jpeg);
    // O /Matte da máscara tem um valor por canal do pai: de RGB para cinza vira a luminância.
    if let Some(Ok(m)) = mascara.map(|m| doc.get_object_mut(m).and_then(Object::as_stream_mut)) {
        let v: Vec<f32> = m.dict.get(b"Matte").and_then(Object::as_array).map(|a| a.iter().filter_map(|x| x.as_float().ok()).collect()).unwrap_or_default();
        if let [r, g, b] = v[..] { m.dict.set("Matte", vec![Object::Real(0.299 * r + 0.587 * g + 0.114 * b)]); }
    }
}

fn matriz_4(o: &Object) -> Option<[f32; 4]> {
    let v: Vec<f32> = o.as_array().ok()?.iter().filter_map(|x| x.as_float().ok()).collect();
    (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
}

fn matriz(o: &Object) -> Option<Matriz> {
    let v: Vec<f32> = o.as_array().ok()?.iter().filter_map(|x| x.as_float().ok()).collect();
    (v.len() == 6).then(|| [v[0], v[1], v[2], v[3], v[4], v[5]])
}

/// Nome -> id dos XObjects de um dicionário /Resources.
fn xobjetos(doc: &Document, recursos: Option<&Object>) -> HashMap<Vec<u8>, ObjectId> {
    let dict = |o: &Object| match o { Object::Reference(r) => doc.get_dictionary(*r).ok().cloned(), o => o.as_dict().ok().cloned() };
    recursos.and_then(dict).and_then(|r| r.get(b"XObject").ok().and_then(dict))
        .map(|x| x.iter().filter_map(|(k, v)| Some((k.clone(), v.as_reference().ok()?))).collect()).unwrap_or_default()
}

/// Maior tamanho (pt) em que cada imagem aparece e as páginas onde aparece,
/// percorrendo o conteúdo das páginas e dos formulários.
pub(crate) fn exibicoes(doc: &Document) -> HashMap<ObjectId, ((f32, f32), BTreeSet<u32>)> {
    type Saida = HashMap<ObjectId, ((f32, f32), BTreeSet<u32>)>;
    fn percorrer(doc: &Document, conteudo: &[u8], recursos: HashMap<Vec<u8>, ObjectId>, base: Matriz,
                 pagina: u32, saida: &mut Saida, fundo: usize, orcamento: &mut u32) {
        let Ok(c) = lopdf::content::Content::decode(conteudo) else { return };
        let (mut ctm, mut pilha) = (base, Vec::new());
        for op in &c.operations {
            match op.operator.as_str() {
                "q" => pilha.push(ctm),
                "Q" => ctm = pilha.pop().unwrap_or(base),
                "cm" => if let Some(m) = matriz(&Object::Array(op.operands.clone())) { ctm = mult(m, ctm) },
                "Do" => {
                    let Some(&id) = op.operands.first().and_then(|n| n.as_name().ok()).and_then(|n| recursos.get(n)) else { continue };
                    let Ok(s) = doc.get_object(id).and_then(Object::as_stream) else { continue };
                    match s.dict.get(b"Subtype").and_then(Object::as_name) {
                        Ok(b"Image") => {
                            let t = (ctm[0].hypot(ctm[1]), ctm[2].hypot(ctm[3]));
                            let e = saida.entry(id).or_default();
                            e.0 = (e.0 .0.max(t.0), e.0 .1.max(t.1));
                            e.1.insert(pagina);
                        }
                        // O orçamento corta o formulário que se desenha várias vezes a si mesmo (cresce exponencial).
                        Ok(b"Form") if fundo < 12 && *orcamento > 0 => {
                            *orcamento -= 1;
                            let m = s.dict.get(b"Matrix").ok().and_then(matriz).unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                            let proprios = xobjetos(doc, s.dict.get(b"Resources").ok());
                            let recursos = if proprios.is_empty() { recursos.clone() } else { proprios };
                            let dados = s.decompressed_content_with_limit(crate::TETO_FLUXO).unwrap_or_else(|_| s.content.clone());
                            percorrer(doc, &dados, recursos, mult(m, ctm), pagina, saida, fundo + 1, orcamento);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    let mut saida = Saida::new();
    let mut orcamento = 10_000;
    for (pagina, id) in crate::paginas_numeradas(doc) {
        let (recursos, herdados) = crate::objetos::recursos_da_pagina(doc, id).unwrap_or((None, vec![]));
        let mut nomes = xobjetos(doc, recursos.map(|r| Object::Dictionary(r.clone())).as_ref());
        for h in herdados { for (k, v) in xobjetos(doc, Some(&Object::Reference(h))) { nomes.entry(k).or_insert(v); } }
        let conteudo = doc.get_page_content_with_limit(id, crate::TETO_FLUXO).unwrap_or_default();
        percorrer(doc, &conteudo, nomes, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], pagina, &mut saida, 0, &mut orcamento);
    }
    // A máscara de transparência aparece onde a imagem dona dela aparece.
    let mascaras: Vec<(ObjectId, ((f32, f32), BTreeSet<u32>))> = saida.iter().filter_map(|(id, t)| {
        let m = doc.get_object(*id).and_then(Object::as_stream).ok()?.dict.get(b"SMask").ok()?.as_reference().ok()?;
        Some((m, t.clone()))
    }).collect();
    for (m, t) in mascaras { saida.entry(m).or_insert(t); }
    saida
}

/// Reamostra as imagens que passam de 1,2 × `dpi` no tamanho em que aparecem (o Ghostscript usa 1,5)
/// e regrava em JPEG as demais quando isso as deixa ao menos 10% menores.
fn reduzir_imagens(doc: &mut Document, dpi: f32, qualidade: u8, reamostrar: Reamostrar<'_>) -> usize {
    let exibidas: HashMap<ObjectId, (f32, f32)> = exibicoes(doc).into_iter().map(|(id, (t, _))| (id, t)).collect();
    // Imagem fora do conteúdo das páginas (aparência de anotação, padrão): limite pela página.
    let pagina = doc.get_pages().into_values().filter_map(|id| doc.get_dictionary(id).ok()?.get(b"MediaBox").ok().and_then(matriz_4))
        .map(|c| (c[2] - c[0]).abs().max((c[3] - c[1]).abs())).fold(0.0f32, f32::max).max(612.0);
    let ids: Vec<ObjectId> = doc.objects.iter().filter(|(_, o)| eh_imagem(o)).map(|(id, _)| *id).collect();
    // A máscara de transparência (/SMask) de outra imagem não vira JPEG (borda com halo); com /Matte, a
    // máscara e a imagem têm de ter o mesmo tamanho, e reduzir uma só as descasaria.
    let smask = |id: ObjectId| doc.get_object(id).and_then(Object::as_stream).ok().and_then(|s| s.dict.get(b"SMask").ok()?.as_reference().ok());
    let mascaras: HashSet<ObjectId> = ids.iter().filter_map(|&id| smask(id)).collect();
    let com_matte: HashSet<ObjectId> = ids.iter().copied().filter(|&id| smask(id).and_then(|m| doc.get_object(m).and_then(Object::as_stream).ok()).is_some_and(|m| m.dict.has(b"Matte"))).collect();
    let mut trocadas = 0;
    for id in ids {
        if mascaras.contains(&id) || com_matte.contains(&id) { continue; }
        let Some((w, h, componentes, jpeg, dados)) = ler_imagem(doc, id) else { continue };
        // Imagem que não aparece em lugar nenhum (ou só em padrão/anotação): só regrava, sem reduzir.
        let alvo = exibidas.get(&id).map(|&(l, a)| ((l / 72.0 * dpi).max(a / 72.0 * dpi / h as f32 * w as f32)) as u32);
        let lado = match alvo {
            Some(alvo) if (w as f32) > alvo as f32 * 1.2 => (alvo.max(16) as f32 * w.max(h) as f32 / w as f32) as u32,
            Some(_) => w.max(h),
            None => w.max(h).min((pagina / 72.0 * dpi) as u32),
        };
        let antes = doc.get_object(id).and_then(Object::as_stream).map_or(0, |s| s.content.len());
        let Some((novo, nw, nh)) = reamostrar(ImagemCrua { largura: w, altura: h, componentes, jpeg, dados: &dados }, lado, qualidade) else { continue };
        if novo.len() as f32 > antes as f32 * 0.9 { continue; }
        trocar_por_jpeg(doc, id, novo, nw, nh);
        trocadas += 1;
    }
    trocadas
}

/// Recomprime com o zopfli os streams que não são imagem (conteúdo de página, formas, fontes),
/// os maiores primeiro, uma thread por núcleo. Fica só o que encolheu.
fn recomprimir_zopfli(doc: &mut Document) {
    // Tetos: o zopfli leva ~1 s por MB e a fila fica toda na memória; um PDF de 5 MB com 20 fluxos que
    // inflam a 256 MB cada pedia 5 GB e horas. O que passa fica com o Flate que já tinha.
    const MAX_FLUXO: usize = 16 << 20;
    let mut orcamento: usize = 256 << 20;
    let mut fila: Vec<(ObjectId, Vec<u8>, usize)> = doc.objects.iter().filter_map(|(id, o)| {
        let Object::Stream(s) = o else { return None };
        if eh_imagem(o) || s.dict.has(b"DecodeParms") { return None; }
        let filtros = s.filters().unwrap_or_default();
        let cru = match filtros.as_slice() {
            [] => s.content.clone(),
            [f] if *f == b"FlateDecode" => s.decompressed_content_with_limit(MAX_FLUXO).ok()?,
            _ => return None,
        };
        if cru.len() <= 64 || cru.len() > MAX_FLUXO || cru.len() > orcamento { return None; }
        orcamento -= cru.len();
        Some((*id, cru, s.content.len()))
    }).collect();
    fila.sort_by_key(|(_, cru, _)| std::cmp::Reverse(cru.len()));
    let proximo = std::sync::atomic::AtomicUsize::new(0);
    let nucleos = std::thread::available_parallelism().map_or(4, |n| n.get());
    let prontos: Vec<(ObjectId, Vec<u8>)> = std::thread::scope(|e| {
        let tarefas: Vec<_> = (0..nucleos).map(|_| e.spawn(|| {
            let mut meus = Vec::new();
            loop {
                let i = proximo.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((id, cru, antes)) = fila.get(i) else { break };
                let mut saida = Vec::new();
                if zopfli::compress(zopfli::Options::default(), zopfli::Format::Zlib, &cru[..], &mut saida).is_ok() && saida.len() < *antes {
                    meus.push((*id, saida));
                }
            }
            meus
        })).collect();
        tarefas.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    for (id, z) in prontos {
        if let Ok(s) = doc.get_object_mut(id).and_then(Object::as_stream_mut) {
            s.dict.set("Filter", Object::Name(b"FlateDecode".to_vec()));
            s.allows_compression = false;
            s.set_content(z);
        }
    }
}

/// Tira os arquivos anexados (a árvore EmbeddedFiles e as anotações de anexo).
pub(crate) fn tirar_anexos(doc: &mut Document) {
    if let Ok(nomes) = doc.catalog().and_then(|c| c.get(b"Names")).cloned() {
        let nomes = match nomes { Object::Reference(id) => doc.get_dictionary_mut(id).ok(), _ => doc.catalog_mut().ok().and_then(|c| c.get_mut(b"Names").ok()).and_then(|n| n.as_dict_mut().ok()) };
        if let Some(n) = nomes { n.remove(b"EmbeddedFiles"); }
    }
    let anexo = |o: &Object| o.as_dict().ok().and_then(|d| d.get(b"Subtype").ok()).and_then(|s| s.as_name().ok()) == Some(b"FileAttachment");
    for id in doc.get_pages().into_values() {
        // A lista pode vir por referência (`/Annots 12 0 R`).
        let anotacoes = match doc.get_dictionary(id).and_then(|p| p.get(b"Annots")) {
            Ok(Object::Array(a)) => a.clone(),
            Ok(Object::Reference(r)) => match doc.get_object(*r) { Ok(Object::Array(a)) => a.clone(), _ => continue },
            _ => continue,
        };
        let ficam: Vec<Object> = anotacoes.into_iter().filter(|a| match a {
            Object::Reference(r) => !doc.get_object(*r).is_ok_and(anexo), o => !anexo(o),
        }).collect();
        if let Ok(p) = doc.get_dictionary_mut(id) { p.set("Annots", ficam); }
    }
    // Anexo pode estar só no /AF (fatura Factur-X, PDF/A-3): o conteúdo de todo arquivo embutido sai.
    if let Ok(c) = doc.catalog_mut() { c.remove(b"AF"); }
    let embutidos: Vec<_> = doc.objects.iter().filter(|(_, o)| o.as_stream().ok()
        .and_then(|s| s.dict.get(b"Type").ok()).and_then(|t| t.as_name().ok()) == Some(b"EmbeddedFile")).map(|(id, _)| *id).collect();
    for id in embutidos { doc.objects.insert(id, Object::Null); }
}

/// Foto tirada de dentro do PDF, como está no arquivo: o JPEG cru (`jpeg`) ou os pixels de
/// 8 bits (`componentes` 1 = cinza, 3 = RGB).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagemExtraida {
    /// Primeira página (das pedidas) em que aparece.
    pub pagina: u32,
    pub largura: u32,
    pub altura: u32,
    pub componentes: u8,
    pub jpeg: bool,
    pub dados: Vec<u8>,
}

impl DocumentoPdf {
    /// As fotos que aparecem nas `paginas` (vazio = todas), cada uma uma vez, na ordem das
    /// páginas; e quantas ficaram de fora por estarem num formato que ainda não sai
    /// (máscara de bits, paleta, 1 bit, CMYK sem JPEG, JPEG 2000, fax).
    /// shortcut: a máscara de transparência (/SMask) não acompanha a foto; juntar em PNG com alfa se pedirem.
    /// As fotos das `paginas` (vazio = todas), cada uma uma vez, na página em que aparece
    /// primeiro; a máscara de transparência não conta. Só a lista: ler é com [`Self::extrair_foto`],
    /// uma por vez (um escaneado inteiro lido de uma vez passava de vários GB).
    pub fn fotos_para_extrair(&self, paginas: &[u32]) -> Vec<(u32, ObjectId)> {
        let doc = &self.documento;
        let exibidas = exibicoes(doc);
        let mascaras: HashSet<ObjectId> = exibidas.keys().filter_map(|id| {
            doc.get_object(*id).and_then(Object::as_stream).ok()?.dict.get(b"SMask").ok()?.as_reference().ok()
        }).collect();
        let mut achadas: Vec<(u32, ObjectId)> = exibidas.iter().filter(|(id, _)| !mascaras.contains(*id))
            .filter_map(|(id, (_, pags))| pags.iter().copied().find(|p| paginas.is_empty() || paginas.contains(p)).map(|p| (p, *id)))
            .collect();
        achadas.sort();
        achadas
    }

    /// Lê uma foto da lista de [`Self::fotos_para_extrair`]. `None`: formato que ainda não sai.
    pub fn extrair_foto(&self, pagina: u32, id: ObjectId) -> Option<ImagemExtraida> { extrair_foto_de(&self.documento, pagina, id) }

    /// Endireita página escaneada torta: `medir` dá a inclinação das linhas na imagem (graus; positivo = desce
    /// para a direita, com y para baixo) e o conteúdo da página gira o contrário em volta do centro. Só a imagem
    /// que cobre metade da página ou mais, desenhada sem girar; de 0,15° a 6°. A camada de OCR gira junto.
    /// Devolve as páginas mexidas e o ângulo.
    // shortcut: scan em CCITT (fax) não é lido por `extrair_foto` e fica como está; ler pelo io se aparecer.
    pub fn endireitar(&mut self, paginas: &[u32], medir: &dyn Fn(ImagemCrua<'_>) -> Option<f32>) -> Result<Vec<(u32, f32)>, String> {
        let exibidas = exibicoes(&self.documento);
        // A máscara de transparência entra em `exibicoes` com o tamanho da dona: não é candidata.
        let mascaras: HashSet<ObjectId> = exibidas.keys().filter_map(|id| {
            self.documento.get_object(*id).and_then(Object::as_stream).ok()?.dict.get(b"SMask").ok()?.as_reference().ok()
        }).collect();
        let mut feitas = Vec::new();
        for &p in paginas {
            let id_pg = self.id_pagina(p)?;
            // Já endireitada (os pixels continuam tortos: medir de novo giraria outra vez).
            if self.documento.get_dictionary(id_pg).is_ok_and(|d| d.has(MARCA_ENDIREITADA)) { continue; }
            // Gira em volta do centro da área visível (CropBox), não da folha.
            let Some(caixa) = self.herdado(id_pg, b"CropBox").or_else(|| self.herdado(id_pg, b"MediaBox")).and_then(matriz_4) else { continue };
            let (lp, ap) = ((caixa[2] - caixa[0]).abs(), (caixa[3] - caixa[1]).abs());
            // A maior imagem da página, se cobre metade dela e está em pé (proporção da tela = a dos pixels).
            let Some((id, (l, a))) = exibidas.iter().filter(|(id, (_, pags))| pags.contains(&p) && !mascaras.contains(*id)).map(|(id, (t, _))| (*id, *t))
                .max_by(|x, y| (x.1 .0 * x.1 .1).total_cmp(&(y.1 .0 * y.1 .1))) else { continue };
            if l * a < lp * ap * 0.5 { continue; }
            let Some(img) = self.extrair_foto(p, id) else { continue };
            let proporcao = (l / a) / (img.largura as f32 / img.altura.max(1) as f32);
            if !(0.95..=1.05).contains(&proporcao) { continue; }
            let Some(graus) = medir(ImagemCrua { largura: img.largura, altura: img.altura, componentes: img.componentes, jpeg: img.jpeg, dados: &img.dados }) else { continue };
            if !(0.15..=6.0).contains(&graus.abs()) { continue; }
            // Linha que desce para a direita na imagem desce também na página: gira no sentido anti-horário.
            let r = graus.to_radians();
            let (cos, sen) = (r.cos(), r.sin());
            let (cx, cy) = ((caixa[0] + caixa[2]) / 2.0, (caixa[1] + caixa[3]) / 2.0);
            let (e, f) = (cx - cos * cx + sen * cy, cy - sen * cx - cos * cy);
            let abre = self.fluxo(format!("q {cos:.6} {sen:.6} {:.6} {cos:.6} {e:.3} {f:.3} cm\n", -sen));
            let fecha = self.fluxo("\nQ".into());
            self.envolver(id_pg, abre, fecha)?;
            if let Ok(d) = self.documento.get_dictionary_mut(id_pg) { d.set(MARCA_ENDIREITADA, Object::Real(graus)); }
            feitas.push((p, graus));
        }
        if !feitas.is_empty() { self.modificado = true; }
        Ok(feitas)
    }

    /// Passa `f` (clarear fundo, limpar caderno, tirar pontinhos) nas imagens escaneadas das `paginas`: só a que
    /// cobre metade da página ou mais. Figura menor (gráfico, logotipo) fica como está, mesmo com cara de papel:
    /// nos PDFs reais o filtro antigo (qualquer imagem) clareava 191 imagens onde só 16 eram scans. A imagem que
    /// também aparece em outra página muda lá também. Devolve quantas mudaram.
    pub fn limpar_fundo(&mut self, paginas: &[u32], f: &dyn Fn(ImagemCrua<'_>) -> Option<(Vec<u8>, u32, u32)>) -> usize {
        let exibidas = exibicoes(&self.documento);
        let mut ids = BTreeSet::new();
        for &p in paginas {
            let Ok(id_pg) = self.id_pagina(p) else { continue };
            let Some(c) = self.herdado(id_pg, b"MediaBox").and_then(matriz_4) else { continue };
            let area = ((c[2] - c[0]) * (c[3] - c[1])).abs();
            ids.extend(exibidas.iter().filter(|(_, ((l, a), pags))| pags.contains(&p) && l * a >= area * 0.5).map(|(id, _)| *id));
        }
        let mut n = 0;
        for id in ids {
            let Some((w, h, componentes, jpeg, dados)) = ler_imagem(&self.documento, id) else { continue };
            let Some((novo, nw, nh)) = f(ImagemCrua { largura: w, altura: h, componentes, jpeg, dados: &dados }) else { continue };
            trocar_por_jpeg(&mut self.documento, id, novo, nw, nh);
            n += 1;
        }
        if n > 0 { self.modificado = true; }
        n
    }

    /// Bytes de imagem, de fonte e o resto, dentro de um arquivo de `total` bytes.
    pub fn peso(&self, total: u64) -> Peso {
        let fontes = programas_de_fonte(&self.documento);
        let mut p = Peso::default();
        for (id, o) in &self.documento.objects {
            let Object::Stream(s) = o else { continue };
            let n = s.content.len() as u64;
            if eh_imagem(o) { p.imagens += n } else if fontes.contains(id) { p.fontes += n }
        }
        p.resto = total.saturating_sub(p.imagens + p.fontes);
        p
    }

    /// Cópia menor: imagens reamostradas, streams iguais juntados, tudo
    /// recomprimido e os objetos em streams de objetos.
    pub fn comprimido(&self, opcoes: OpcoesCompressao, reamostrar: Reamostrar<'_>) -> Result<Vec<u8>, String> {
        let mut doc = if opcoes.limpar {
            let mut copia = self.clone();
            copia.tirar_destinos_quebrados();
            copia.documento
        } else { self.documento.clone() };
        if opcoes.limpar {
            // Sem `delete_zero_length_streams`: ele apaga também a referência (/AP /N, /XObject /Fm0) e deixa o PDF inválido.
            for id in doc.get_pages().into_values() {
                if let Ok(p) = doc.get_dictionary_mut(id) { p.remove(b"Thumb"); }
            }
            // Dados privados de editor (o Illustrator guarda o desenho inteiro de novo no /PieceInfo de uma forma)
            // e imagens alternativas de impressão (/Alternates, que nenhum leitor atual usa), em qualquer objeto.
            for o in doc.objects.values_mut() {
                let d = match o { Object::Dictionary(d) => d, Object::Stream(s) => &mut s.dict, _ => continue };
                d.remove(b"PieceInfo");
                d.remove(b"Alternates");
            }
            // Dados de captura de página web.
            if let Ok(c) = doc.catalog_mut() { c.remove(b"SpiderInfo"); }
        }
        if opcoes.anexos { tirar_anexos(&mut doc); }
        // Antes da redução: imagem que era LZW vira Flate e também pode ser reamostrada. Fluxo LZW que não
        // abre fica como estava.
        let _ = lzw_para_flate(&mut doc, false);
        if let Some(dpi) = opcoes.dpi { reduzir_imagens(&mut doc, dpi, opcoes.qualidade, reamostrar); }
        crate::podar(&mut doc);
        juntar_iguais(&mut doc);
        if opcoes.zopfli { recomprimir_zopfli(&mut doc); }
        doc.compress();
        // O clone só sai cifrado se for cifrado de novo: sem isto, comprimir tirava a senha.
        if let Some(estado) = &self.documento.encryption_state {
            doc.encryption_state = None;
            doc.encrypt(estado).map_err(|e| format!("Falha ao manter a senha do PDF: {e}"))?;
            let mut bytes = Vec::new();
            doc.save_to(&mut bytes).map_err(|e| format!("Falha ao gravar o PDF: {e}"))?;
            return Ok(bytes);
        }
        gravar(&mut doc)
    }

    /// Cópia criptografada com senha de abrir e/ou permissões.
    pub fn protegido(&self, p: &Protecao) -> Result<Vec<u8>, String> {
        if p.senha_abrir.is_empty() && p.limitar.is_none() { return Err("Escolha uma senha ou o que limitar.".into()); }
        let mut doc = self.documento.clone();
        if doc.is_encrypted() { return Err("O PDF já está criptografado.".into()); }
        // Trocar a senha: a proteção com que o PDF foi aberto sai, só a nova vale (senão cifra duas vezes).
        doc.encryption_state = None;
        crate::podar(&mut doc);
        if !doc.trailer.has(b"ID") {
            let id = Object::String(aleatorio::<16>()?.to_vec(), lopdf::StringFormat::Hexadecimal);
            doc.trailer.set("ID", vec![id.clone(), id]);
        }
        // Sem limite, a senha do dono é sorteada: ninguém a sabe e tudo fica liberado.
        let sorteada = aleatorio::<16>()?.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let (permissoes, dono) = match &p.limitar {
            // No AES-256 (PDF 2.0) o bit do leitor de tela fica sempre ligado: a norma manda e os leitores ignoram.
            Some((perm, dono)) if !dono.is_empty() => (perm.bits() | if p.aes256 { Permissions::COPYABLE_FOR_ACCESSIBILITY } else { Permissions::empty() }, dono.as_str()),
            Some(_) => return Err("Falta a senha de quem pode mudar as permissões.".into()),
            None => (Permissions::all(), sorteada.as_str()),
        };
        let chave = aleatorio::<32>()?;
        let estado = if p.aes256 {
            let filtro: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
            EncryptionState::try_from(EncryptionVersion::V5 {
                encrypt_metadata: true, crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filtro)]),
                file_encryption_key: &chave, stream_filter: b"StdCF".to_vec(), string_filter: b"StdCF".to_vec(),
                owner_password: dono, user_password: &p.senha_abrir, permissions: permissoes,
            })
        } else {
            let filtro: Arc<dyn CryptFilter> = Arc::new(Aes128CryptFilter);
            EncryptionState::try_from(EncryptionVersion::V4 {
                document: &doc, encrypt_metadata: true, crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filtro)]),
                stream_filter: b"StdCF".to_vec(), string_filter: b"StdCF".to_vec(),
                owner_password: dono, user_password: &p.senha_abrir, permissions: permissoes,
            })
        }.map_err(|e| format!("Falha ao preparar a criptografia: {e}"))?;
        doc.compress();
        doc.encrypt(&estado).map_err(|e| format!("Falha ao criptografar: {e}"))?;
        gravar(&mut doc)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo() -> DocumentoPdf {
        let cena = feather_draw::Cena::nova(595.0, 842.0);
        let bytes = feather_io::Registro::padrao().gravar("pdf", &feather_io::Documento::Desenho(cena)).unwrap();
        DocumentoPdf::de_bytes(&bytes, None).unwrap()
    }

    #[test]
    fn mascara_de_transparencia_nao_vira_jpeg() {
        use lopdf::{dictionary, Stream};
        let mut doc = Document::with_version("1.5");
        let cinza = |dic: lopdf::Dictionary| Stream::new(dic, vec![128u8; 64 * 64]);
        let mascara = doc.add_object(cinza(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 64, "Height" => 64, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 }));
        let foto = doc.add_object(cinza(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 64, "Height" => 64, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8, "SMask" => mascara }));
        // Um "JPEG" de 4 bytes: tudo o que for oferecido fica 10% menor e é trocado.
        let trocadas = reduzir_imagens(&mut doc, 150.0, 80, &|i: ImagemCrua<'_>, _, _| Some((vec![0xFF, 0xD8, 0xFF, 0xD9], i.largura, i.altura)));
        assert_eq!(trocadas, 1);
        let filtro = |id| doc.get_object(id).unwrap().as_stream().unwrap().dict.get(b"Filter").ok().cloned();
        assert!(filtro(foto).is_some() && filtro(mascara).is_none(), "a foto vira JPEG, a máscara não");
    }

    #[test]
    fn extrai_fotos_sem_a_mascara() {
        let mut pdf = exemplo();
        pdf.inserir_em_branco(2).unwrap();
        let rgb = vec![200u8; 16 * 16 * 3];
        let mut alfa = vec![255u8; 16 * 16];
        alfa[0] = 0;
        pdf.inserir_imagem(1, [10.0, 10.0, 110.0, 110.0], crate::ImagemNova::Pixels { largura: 16, altura: 16, rgb: rgb.clone(), alfa: Some(alfa) }).unwrap();
        let jpeg = b"\xFF\xD8 de mentira".to_vec();
        pdf.inserir_imagem(2, [10.0, 10.0, 110.0, 110.0], crate::ImagemNova::Jpeg { bytes: jpeg.clone(), largura: 4, altura: 4, cinza: false }).unwrap();
        let todas: Vec<_> = pdf.fotos_para_extrair(&[]).into_iter().map(|(p, id)| pdf.extrair_foto(p, id).unwrap()).collect();
        assert_eq!(todas.len(), 2, "a máscara não sai como foto");
        assert_eq!((todas[0].pagina, todas[0].jpeg, todas[0].componentes, &todas[0].dados), (1, false, 3, &rgb));
        assert_eq!((todas[1].pagina, todas[1].jpeg, &todas[1].dados), (2, true, &jpeg));
        assert_eq!(pdf.fotos_para_extrair(&[2]).len(), 1);
        // /Decode invertido: só o JPEG com a marca Adobe sai; o outro sairia com as cores trocadas.
        let (_, id) = pdf.fotos_para_extrair(&[2])[0];
        let s = pdf.documento.get_object_mut(id).unwrap().as_stream_mut().unwrap();
        s.dict.set("Decode", vec![0.into(), 1.into(), 0.into(), 1.into(), 0.into(), 1.into()]);
        assert!(pdf.extrair_foto(2, id).is_some(), "/Decode neutro é como não ter");
        let s = pdf.documento.get_object_mut(id).unwrap().as_stream_mut().unwrap();
        s.dict.set("Decode", vec![1.into(), 0.into(), 1.into(), 0.into(), 1.into(), 0.into(), 1.into(), 0.into()]);
        s.dict.set("ColorSpace", "DeviceCMYK");
        s.set_content(b"\xFF\xD8<x:xmpmeta Adobe XMP Core>".to_vec());
        assert!(pdf.extrair_foto(2, id).is_none(), "a palavra no XMP não é o marcador");
        pdf.documento.get_object_mut(id).unwrap().as_stream_mut().unwrap().set_content(b"\xFF\xD8\xFF\xEE\x00\x0EAdobe".to_vec());
        assert!(pdf.extrair_foto(2, id).is_some_and(|f| f.jpeg));
        pdf.documento.get_object_mut(id).unwrap().as_stream_mut().unwrap().dict.set("ColorSpace", "DeviceRGB");
        assert!(pdf.extrair_foto(2, id).is_none(), "RGB com /Decode invertido: negativo de propósito");
        // JPEG dentro de Flate: sai o JPEG original.
        let s = pdf.documento.get_object_mut(id).unwrap().as_stream_mut().unwrap();
        s.dict.remove(b"Decode");
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut z, &jpeg).unwrap();
        s.set_content(z.finish().unwrap());
        s.dict.set("Filter", vec![Object::Name(b"FlateDecode".to_vec()), Object::Name(b"DCTDecode".to_vec())]);
        assert!(pdf.extrair_foto(2, id).is_some_and(|f| f.jpeg && f.dados == jpeg));
        // Paleta de 2 bits (4 cores), 3 pixels por linha (a linha ocupa 1 byte), 2 linhas.
        let paleta = pdf.documento.add_object(Object::String(vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9], lopdf::StringFormat::Hexadecimal));
        let img = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 3, "Height" => 2,
            "BitsPerComponent" => 2, "ColorSpace" => vec![Object::Name(b"Indexed".to_vec()), Object::Name(b"DeviceRGB".to_vec()), 3.into(), Object::Reference(paleta)] },
            vec![0b00_01_10_00, 0b11_00_00_00]));
        let f = pdf.extrair_foto(1, img).unwrap();
        assert_eq!((f.largura, f.altura, f.componentes, f.jpeg), (3, 2, 3, false));
        assert_eq!(f.dados, [255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9, 255, 0, 0, 255, 0, 0]);
    }

    #[test]
    fn senha_de_abrir_e_permissoes() {
        let pdf = exemplo();
        for aes256 in [true, false] {
            let perm = Permissoes { imprimir: true, alta_qualidade: false, copiar: false, preencher: true, comentar: false, editar: false, montar: true, leitor_de_tela: false };
            let p = Protecao { senha_abrir: "abre".into(), limitar: Some((perm, "dono".into())), aes256 };
            let bytes = pdf.protegido(&p).unwrap();
            let abrir = |senha: &str| Document::load_mem_with_options(&bytes, lopdf::LoadOptions::with_password(senha));
            assert!(abrir("errada").is_err());
            assert!(!abrir("abre").unwrap().get_pages().is_empty());
            let aberto = DocumentoPdf::de_bytes_com_senha(&bytes, None, Some("abre")).unwrap();
            assert_eq!(aberto.senha_de_abrir(), Some("abre"), "para abrir versões antigas do mesmo arquivo");
            assert!(!format!("{aberto:?}").contains("\"abre\""), "a senha não vai para o Debug");
            let s = aberto.seguranca().unwrap();
            assert!(s.contains(if aes256 { "AES-256" } else { "128 bits" }) && s.contains("copiar") && !s.contains("imprimir") && s.contains("alterar") && !s.contains("mexer nas páginas") && s.contains("leitor de tela") != aes256, "{s}");
            // Trocar a senha de quem já tem: a nova abre, a antiga não.
            let nova = aberto.protegido(&Protecao { senha_abrir: "nova".into(), limitar: None, aes256 }).unwrap();
            assert!(DocumentoPdf::de_bytes_com_senha(&nova, None, Some("nova")).is_ok_and(|d| d.total_paginas() == 1));
            assert!(DocumentoPdf::de_bytes_com_senha(&nova, None, Some("abre")).is_err());
        }
        assert!(pdf.seguranca().is_none());
        // RC4 de 40 bits (revisão 2): os bits de preencher, páginas e leitor de tela não existem nela.
        let mut velho = pdf.documento.clone();
        velho.trailer.set("ID", vec![Object::string_literal("0123456789abcdef"), Object::string_literal("0123456789abcdef")]);
        let p = lopdf::Permissions::PRINTABLE | lopdf::Permissions::COPYABLE | lopdf::Permissions::MODIFIABLE | lopdf::Permissions::ANNOTABLE;
        let estado = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V1 { document: &velho, owner_password: "dono", user_password: "", permissions: p }).unwrap();
        velho.encrypt(&estado).unwrap();
        let mut bytes = Vec::new();
        velho.save_to(&mut bytes).unwrap();
        let aberto = DocumentoPdf::de_bytes(&bytes, None).unwrap();
        assert_eq!(aberto.seguranca().unwrap(), "Cifrado com RC4 antigo (fraco), sem restrições.");
        assert!(aberto.dono_libera(""), "sem restrições: tirar a senha não pede a do dono");
        assert!(pdf.protegido(&Protecao { senha_abrir: String::new(), limitar: None, aes256: true }).is_err());
    }

    #[test]
    fn so_a_senha_do_dono_libera_a_protecao() {
        let pdf = exemplo();
        assert!(pdf.dono_libera(""), "sem proteção");
        for aes256 in [true, false] {
            let perm = Permissoes { imprimir: true, alta_qualidade: false, copiar: false, preencher: true, comentar: false, editar: false, montar: true, leitor_de_tela: false };
            // Só restrições: abre sem senha, mas tirar pede a do dono.
            let so = pdf.protegido(&Protecao { senha_abrir: String::new(), limitar: Some((perm, "dono".into())), aes256 }).unwrap();
            let aberto = DocumentoPdf::de_bytes(&so, None).unwrap();
            assert!(!aberto.dono_libera("") && !aberto.dono_libera("outra") && aberto.dono_libera("dono"), "aes256={aes256}");
            // Aberto com a senha do dono: libera sem perguntar.
            let com = pdf.protegido(&Protecao { senha_abrir: "abre".into(), limitar: Some((perm, "dono".into())), aes256 }).unwrap();
            assert!(!DocumentoPdf::de_bytes_com_senha(&com, None, Some("abre")).unwrap().dono_libera(""));
            assert!(DocumentoPdf::de_bytes_com_senha(&com, None, Some("dono")).unwrap().dono_libera(""));
        }
        // Senha de abrir sem restrições: quem abre pode tirar.
        let livre = pdf.protegido(&Protecao { senha_abrir: "abre".into(), limitar: None, aes256: true }).unwrap();
        assert!(DocumentoPdf::de_bytes_com_senha(&livre, None, Some("abre")).unwrap().dono_libera(""));
    }

    #[test]
    fn limpar_fundo_so_mexe_na_imagem_da_pagina_inteira() {
        let mut pdf = crate::testes::pdf_teste();
        let px = |n: u32| crate::ImagemNova::Pixels { largura: n, altura: n, rgb: vec![200; (n * n * 3) as usize], alfa: None };
        pdf.inserir_imagem(1, [0.0, 0.0, 595.0, 842.0], px(40)).unwrap();
        pdf.inserir_imagem(1, [50.0, 50.0, 150.0, 150.0], px(30)).unwrap();
        let vistas = std::cell::RefCell::new(Vec::new());
        pdf.limpar_fundo(&[1], &|img| { vistas.borrow_mut().push(img.largura); None });
        assert_eq!(*vistas.borrow(), vec![40], "só o scan, não a figura pequena");
    }

    #[test]
    fn lzw_vira_flate_sem_perder_nada() {
        let mut pdf = exemplo();
        let texto = b"BT /F1 12 Tf 72 700 Td (LZW antigo) Tj ET ".repeat(50);
        let lzw = weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8).encode(&texto).unwrap();
        let id = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Filter" => "LZWDecode" }, lzw));
        // Cortado ao meio e com lixo no fim: fica como estava (o estrito recusa).
        let codificar = |t: &[u8]| weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8).encode(t).unwrap();
        let mut cortado = codificar(&texto); cortado.truncate(cortado.len() / 2);
        let mut lixo = codificar(&texto); let meio = lixo.len() / 2; lixo.truncate(meio); lixo.extend([0xFF; 40]);
        let c = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Filter" => "LZWDecode" }, cortado.clone()));
        let l = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Filter" => "LZWDecode" }, lixo));
        // Imagem com predictor PNG dentro de um array: o predictor é aplicado.
        let linhas: Vec<u8> = vec![2, 10, 20, 30, 2, 1, 1, 1]; // duas linhas de 3 bytes, filtro PNG Up (2)
        let png = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Filter" => vec![Object::Name(b"LZWDecode".to_vec())],
            "DecodeParms" => vec![Object::Dictionary(lopdf::dictionary! { "Predictor" => 12, "Columns" => 3 })] }, codificar(&linhas)));
        assert!(lzw_para_flate(&mut pdf.documento.clone(), true).is_err());
        let d = &mut pdf.documento;
        assert_eq!(lzw_para_flate(d, false), Ok(2));
        assert_eq!(d.get_object(c).unwrap().as_stream().unwrap().content, cortado, "cortado fica");
        assert_eq!(d.get_object(l).unwrap().as_stream().unwrap().filters().unwrap(), vec![&b"LZWDecode"[..]], "com lixo fica");
        let p = d.get_object(png).unwrap().as_stream().unwrap();
        assert_eq!(p.decompressed_content().unwrap(), vec![10, 20, 30, 11, 21, 31], "o predictor foi aplicado");
        let s = d.get_object(id).unwrap().as_stream().unwrap();
        assert_eq!(s.filters().unwrap(), vec![&b"FlateDecode"[..]]);
        assert_eq!(s.decompressed_content().unwrap(), texto);
    }

    #[test]
    fn jpeg_em_cinza_troca_o_espaco_de_cor() {
        let mut pdf = exemplo();
        let img = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 40, "Height" => 40,
            "BitsPerComponent" => 8, "ColorSpace" => "DeviceRGB", "Decode" => vec![1.into(), 0.into(), 1.into(), 0.into(), 1.into(), 0.into()] }, vec![128; 40 * 40 * 3]));
        // Cabeçalho de um JPEG de 1 canal (SOF0): é só o que trocar_por_jpeg lê.
        let cinza = vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x0B, 8, 0, 20, 0, 20, 1, 1, 0x11, 0, 0xFF, 0xD9];
        trocar_por_jpeg(&mut pdf.documento, img, cinza, 20, 20);
        let d = &pdf.documento.get_object(img).unwrap().as_stream().unwrap().dict;
        assert_eq!(d.get(b"ColorSpace").unwrap().as_name().unwrap(), b"DeviceGray");
        assert_eq!(d.get(b"Decode").unwrap().as_array().unwrap().len(), 2);
        // Cinza com perfil (ICCBased /N 1) fica com o perfil.
        let perfil = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "N" => 1 }, vec![0; 8]));
        let g = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 40, "Height" => 40,
            "BitsPerComponent" => 8, "ColorSpace" => vec![Object::Name(b"ICCBased".to_vec()), Object::Reference(perfil)] }, vec![128; 1600]));
        trocar_por_jpeg(&mut pdf.documento, g, vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x0B, 8, 0, 20, 0, 20, 1, 1, 0x11, 0, 0xFF, 0xD9], 20, 20);
        assert!(pdf.documento.get_object(g).unwrap().as_stream().unwrap().dict.get(b"ColorSpace").unwrap().as_array().is_ok(), "o perfil fica");
        assert_eq!(canais_jpeg(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0, 0, 0xFF, 0xC2, 0x00, 0x11, 8, 0, 1, 0, 1, 3]), Some(3), "pula o APP0");
    }

    #[test]
    fn limpar_tira_dados_de_editor_e_imagens_alternativas() {
        let mut pdf = exemplo();
        let privado = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! {}, vec![7; 4000]));
        let forma = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Form",
            "PieceInfo" => lopdf::dictionary! { "Illustrator" => lopdf::dictionary! { "Private" => privado } },
            "Alternates" => vec![Object::Reference(privado)] }, b"0 0 m".to_vec()));
        let pagina = pdf.id_pagina(1).unwrap();
        pdf.documento.get_dictionary_mut(pagina).unwrap().set("Teste", forma);
        pdf.documento.catalog_mut().unwrap().set("SpiderInfo", lopdf::dictionary! { "V" => 1.0 });
        let bytes = pdf.comprimido(OpcoesCompressao { dpi: None, qualidade: 75, limpar: true, anexos: false, zopfli: false }, &|_, _, _| None).unwrap();
        let d = Document::load_mem(&bytes).unwrap();
        assert!(!d.objects.values().any(|o| o.as_dict().or_else(|_| o.as_stream().map(|s| &s.dict)).is_ok_and(|d| d.has(b"PieceInfo") || d.has(b"Alternates"))));
        assert!(!d.catalog().unwrap().has(b"SpiderInfo"));
        assert!(!d.objects.values().filter_map(|o| o.as_stream().ok()).any(|s| s.decompressed_content().unwrap_or(s.content.clone()) == vec![7; 4000]), "o dado privado sai do arquivo");
    }

    #[test]
    fn comprimir_junta_streams_iguais() {
        let mut pdf = exemplo();
        let imagem = |doc: &mut Document| doc.add_object(lopdf::Stream::new(
            lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 2, "BitsPerComponent" => 8, "ColorSpace" => "DeviceGray" },
            vec![0, 255, 255, 0]));
        let (a, b) = (imagem(&mut pdf.documento), imagem(&mut pdf.documento));
        let pagina = pdf.id_pagina(1).unwrap();
        pdf.documento.get_dictionary_mut(pagina).unwrap().set("Teste", vec![Object::Reference(a), Object::Reference(b)]);
        // Fatura PDF/A-3: o XML só pelo /AF do catálogo, fora da lista de anexos.
        let xml = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! { "Type" => "EmbeddedFile" }, b"<fatura/>".to_vec()));
        let spec = pdf.documento.add_object(lopdf::dictionary! { "Type" => "Filespec", "F" => Object::string_literal("f.xml"), "EF" => lopdf::dictionary! { "F" => xml } });
        pdf.documento.catalog_mut().unwrap().set("AF", vec![Object::Reference(spec)]);
        let bytes = pdf.comprimido(OpcoesCompressao { dpi: None, qualidade: 75, limpar: true, anexos: true, zopfli: true }, &|_, _, _| None).unwrap();
        let d = Document::load_mem(&bytes).unwrap();
        assert!(!d.objects.values().filter_map(|o| o.as_stream().ok()).any(|s| s.decompressed_content().unwrap_or(s.content.clone()) == b"<fatura/>"));
        let imagens = d.objects.values().filter(|o| eh_imagem(o)).count();
        assert_eq!(imagens, 1);
        assert_eq!(DocumentoPdf::de_bytes(&bytes, None).unwrap().peso(bytes.len() as u64).imagens > 0, true);
    }

    #[test]
    fn zopfli_devolve_o_mesmo_conteudo() {
        let mut pdf = exemplo();
        let conteudo: Vec<u8> = (0..400).flat_map(|i| format!("{i} 0 m {} 10 l S\n", i * 2).into_bytes()).collect();
        let id = pdf.documento.add_object(lopdf::Stream::new(lopdf::dictionary! {}, conteudo.clone()));
        let pagina = pdf.id_pagina(1).unwrap();
        pdf.documento.get_dictionary_mut(pagina).unwrap().set("Teste", Object::Reference(id));
        let bytes = pdf.comprimido(OpcoesCompressao { dpi: None, qualidade: 75, limpar: false, anexos: false, zopfli: true }, &|_, _, _| None).unwrap();
        let d = Document::load_mem(&bytes).unwrap();
        let achou = d.objects.values().filter_map(|o| o.as_stream().ok())
            .any(|s| s.filters().unwrap_or_default() == [&b"FlateDecode"[..]] && s.decompressed_content_with_limit(crate::TETO_FLUXO).ok().as_deref() == Some(&conteudo[..]));
        assert!(achou);
    }

    #[test]
    fn abre_com_senha_mantem_ao_salvar_e_tira() {
        use crate::{DocumentoPdf, PRECISA_SENHA, SENHA_ERRADA};
        let cifrado = crate::testes::pdf_teste().protegido(&Protecao { senha_abrir: "abre".into(), limitar: None, aes256: true }).unwrap();
        assert_eq!(DocumentoPdf::de_bytes(&cifrado, None).unwrap_err(), PRECISA_SENHA);
        assert_eq!(DocumentoPdf::de_bytes_com_senha(&cifrado, None, Some("outra")).unwrap_err(), SENHA_ERRADA);
        let mut pdf = DocumentoPdf::de_bytes_com_senha(&cifrado, None, Some("abre")).unwrap();
        assert!(pdf.tem_senha());
        // Salvo de novo, continua pedindo a mesma senha.
        let salvo = pdf.bytes_para_gravar().unwrap();
        assert_eq!(DocumentoPdf::de_bytes(&salvo, None).unwrap_err(), PRECISA_SENHA);
        assert_eq!(DocumentoPdf::de_bytes_com_senha(&salvo, None, Some("abre")).unwrap().total_paginas(), 1);
        // Comprimir e extrair páginas para arquivo também mantêm a senha.
        let comprimido = pdf.comprimido(OpcoesCompressao { dpi: None, qualidade: 75, limpar: true, anexos: false, zopfli: false }, &|_, _, _| None).unwrap();
        assert_eq!(DocumentoPdf::de_bytes(&comprimido, None).unwrap_err(), PRECISA_SENHA);
        assert_eq!(DocumentoPdf::de_bytes_com_senha(&comprimido, None, Some("abre")).unwrap().total_paginas(), 1);
        let parte = pdf.extrair_para_gravar(&[1]).unwrap();
        assert_eq!(DocumentoPdf::de_bytes(&parte, None).unwrap_err(), PRECISA_SENHA);
        assert_eq!(DocumentoPdf::de_bytes_com_senha(&parte, None, Some("abre")).unwrap().total_paginas(), 1);
        pdf.tirar_senha();
        assert!(!pdf.tem_senha() && pdf.modificado());
        assert!(!DocumentoPdf::de_bytes(&pdf.bytes_para_gravar().unwrap(), None).unwrap().tem_senha());
    }
}
