//! Tarja definitiva: apaga as letras, os pixels e as anotações debaixo das
//! marcas e pinta a caixa de preto — não é um retângulo por cima. Para achar o
//! que tarjar: busca de texto e padrões (CPF, CNPJ, e-mail, telefone, CEP).

use std::collections::BTreeMap;

use lopdf::content::Operation;
use lopdf::{dictionary, Dictionary, Object, ObjectId, Stream};

use crate::objetos::{aplicar, inversa, unir, ItemTj, TipoObjeto};
use crate::otimizar::{ler_imagem, tirar_anexos, trocar_por_jpeg};
use crate::{DocumentoPdf, ImagemCrua};

/// Pinta de preto os retângulos (x0, y0, x1, y1 em pixels, origem no alto à
/// esquerda) e devolve o JPEG; `None` quando não sabe decodificar.
pub type ApagarPixels<'a> = &'a dyn Fn(ImagemCrua<'_>, &[[u32; 4]]) -> Option<(Vec<u8>, u32, u32)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Padrao { Cpf, Cnpj, Email, Telefone, Cep, Nome }

impl Padrao {
    pub const TODOS: [Padrao; 6] = [Padrao::Cpf, Padrao::Cnpj, Padrao::Email, Padrao::Telefone, Padrao::Cep, Padrao::Nome];
    pub fn nome(self) -> &'static str {
        match self { Padrao::Cpf => "CPF", Padrao::Cnpj => "CNPJ", Padrao::Email => "E-mail", Padrao::Telefone => "Telefone", Padrao::Cep => "CEP", Padrao::Nome => "Nome" }
    }
    fn mascaras(self) -> &'static [&'static str] {
        match self {
            Padrao::Cpf => &["###.###.###-##"],
            Padrao::Cnpj => &["##.###.###/####-##"],
            Padrao::Cep => &["#####-###", "##.###-###"],
            Padrao::Telefone => &["(##) #####-####", "(##) ####-####", "(##)#####-####", "(##)####-####", "## #####-####"],
            Padrao::Email | Padrao::Nome => &[],
        }
    }
}

/// Trecho achado para tarjar.
#[derive(Debug, Clone, PartialEq)]
pub struct Achado { pub pagina: u32, pub texto: String, pub caixa: [f32; 4], pub tipo: Option<Padrao> }

fn tirar_texto_alt(d: &mut Dictionary) { for k in [&b"ActualText"[..], b"Alt", b"E"] { d.remove(k); } }

fn cruza(a: [f32; 4], b: [f32; 4]) -> bool { a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3] }

/// Quanto de `c` (de 0 a 1) a caixa `r` cobre. Caixa sem área conta como coberta se cruza.
fn coberto(c: [f32; 4], r: [f32; 4]) -> f32 {
    let (l, a) = ((c[2].min(r[2]) - c[0].max(r[0])).max(0.0), (c[3].min(r[3]) - c[1].max(r[1])).max(0.0));
    let area = (c[2] - c[0]) * (c[3] - c[1]);
    if area <= 0.0 { return if cruza(c, r) { 1.0 } else { 0.0 }; }
    l * a / area
}

/// Tamanho do trecho que casa com a máscara em `i` (`#` é algarismo).
fn casa(t: &[char], i: usize, mascara: &str) -> Option<usize> {
    let n = mascara.chars().count();
    let pedaco = t.get(i..i + n)?;
    pedaco.iter().zip(mascara.chars()).all(|(&c, m)| if m == '#' { c.is_ascii_digit() } else { c == m }).then_some(n)
}

/// Trechos `(início, fim)` em caracteres que casam com o padrão, sem pegar
/// pedaço de número maior.
fn achar_padrao(t: &[char], p: Padrao) -> Vec<(usize, usize)> {
    if p == Padrao::Nome { return achar_nomes(t); }
    let mut achados = Vec::new();
    if p == Padrao::Email {
        let local = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
        let dominio = |c: char| c.is_alphanumeric() || ".-".contains(c);
        for (i, _) in t.iter().enumerate().filter(|(_, c)| **c == '@') {
            let ini = (0..i).rev().take_while(|&k| local(t[k])).last();
            let mut fim = i + 1 + t[i + 1..].iter().take_while(|&&c| dominio(c)).count();
            while fim > i + 1 && t[fim - 1] == '.' { fim -= 1; }
            if let (Some(ini), true) = (ini, t[i + 1..fim].contains(&'.')) { achados.push((ini, fim)); }
        }
        return achados;
    }
    let mut i = 0;
    while i < t.len() {
        let antes_ok = i == 0 || !t[i - 1].is_ascii_digit();
        let achou = antes_ok.then(|| p.mascaras().iter().filter_map(|m| casa(t, i, m)).max()).flatten()
            .filter(|n| t.get(i + n).is_none_or(|c| !c.is_ascii_digit()));
        match achou { Some(n) => { achados.push((i, i + n)); i += n; } None => i += 1 }
    }
    achados
}

/// Palavras que, logo antes, dizem que vem um nome de pessoa ("Nome:", "Paciente:", "Sr.").
const DEIXAS: &[&str] = &[
    "nome", "sr", "sra", "dr", "dra", "cliente", "paciente", "requerente", "requerido", "requerida", "autor", "autora",
    "réu", "ré", "titular", "responsável", "por", "contratante", "contratado", "contratada", "locador", "locadora",
    "locatário", "locatária", "comprador", "compradora", "vendedor", "vendedora", "beneficiário", "beneficiária",
    "segurado", "segurada", "aluno", "aluna", "funcionário", "funcionária", "empregado", "empregada", "testemunha",
    "outorgante", "outorgado", "outorgada", "interessado", "interessada", "favorecido", "favorecida", "emitente",
    "destinatário", "destinatária", "mãe", "pai", "cônjuge", "filho", "filha", "assinante", "procurador", "procuradora",
];
const LIGACOES: &[&str] = &["da", "de", "do", "das", "dos", "e", "d'"];
/// Sem deixa antes, uma sequência com uma destas palavras é instituição ou lugar, não pessoa.
const NAO_PESSOA: &[&str] = &[
    "rua", "avenida", "travessa", "praça", "rodovia", "secretaria", "ministério", "tribunal", "banco", "universidade",
    "prefeitura", "estado", "governo", "departamento", "instituto", "faculdade", "escola", "hospital", "empresa",
    "comarca", "vara", "justiça", "receita", "federal", "nacional", "câmara", "conselho", "associação", "sociedade",
    "fundação", "companhia", "superior", "município", "república", "cartório", "ltda", "s/a", "programa", "centro",
];

/// Nomes de pessoa por regra (sem modelo de linguagem): depois de uma deixa ("Nome:", "Paciente:"),
/// duas ou mais palavras com inicial maiúscula (ou todas maiúsculas); sem deixa, só a forma
/// "Maria da Silva Santos" (três ou mais palavras com uma ligação) que não pareça instituição.
fn achar_nomes(t: &[char]) -> Vec<(usize, usize)> {
    // Palavras: (início, fim) de letras e apóstrofo.
    let mut palavras: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if t[i].is_alphabetic() {
            let ini = i;
            while i < t.len() && (t[i].is_alphabetic() || t[i] == '\'') { i += 1; }
            palavras.push((ini, i));
        } else { i += 1; }
    }
    let texto = |(a, b): (usize, usize)| t[a..b].iter().collect::<String>();
    let maiuscula = |w: &str| {
        let mut c = w.chars();
        let primeira = c.next().is_some_and(char::is_uppercase);
        let resto: String = c.collect();
        primeira && w.chars().count() >= 2 && (resto.chars().all(char::is_lowercase) || resto.chars().all(|c| c.is_uppercase() || c == '\''))
    };
    // Entre duas palavras do mesmo nome só pode haver espaço.
    let juntas = |a: (usize, usize), b: (usize, usize)| t[a.1..b.0].iter().all(|c| *c == ' ');
    let mut achados = Vec::new();
    let mut k = 0;
    while k < palavras.len() {
        if !maiuscula(&texto(palavras[k])) { k += 1; continue; }
        let mut fim = k;
        let (mut nomes, mut ligacao, mut j) = (1, false, k + 1);
        while j < palavras.len() && juntas(palavras[j - 1], palavras[j]) {
            let w = texto(palavras[j]);
            if maiuscula(&w) && !LIGACOES.contains(&w.to_lowercase().as_str()) { nomes += 1; fim = j; }
            else if LIGACOES.contains(&w.to_lowercase().as_str()) { ligacao = true; }
            else { break; }
            j += 1;
        }
        let deixa = k > 0 && {
            let ant = texto(palavras[k - 1]).to_lowercase();
            let entre: String = t[palavras[k - 1].1..palavras[k].0].iter().collect();
            DEIXAS.contains(&ant.as_str()) && entre.trim().chars().all(|c| ":.-–".contains(c))
        };
        let palavras_do_nome: Vec<String> = palavras[k..=fim].iter().map(|&p| texto(p).to_lowercase()).collect();
        let sozinho = nomes >= 3 && ligacao && !palavras_do_nome.iter().any(|w| NAO_PESSOA.contains(&w.as_str()));
        if nomes >= 2 && (deixa || sozinho) { achados.push((palavras[k].0, palavras[fim].1)); }
        k = fim + 1;
    }
    achados
}

/// Onde `busca` (sem diferenciar maiúscula) e os `padroes` aparecem em `t`: (início, fim, padrão).
fn trechos(t: &[char], busca: &str, padroes: &[Padrao]) -> Vec<(usize, usize, Option<Padrao>)> {
    let mut v = Vec::new();
    if !busca.trim().is_empty() {
        v.extend(crate::objetos::achar_faixas(&t.iter().collect::<String>(), busca, crate::OpcoesBusca::default()).into_iter().map(|(i, f)| (i, f, None)));
    }
    for &p in padroes { v.extend(achar_padrao(t, p).into_iter().map(|(i, f)| (i, f, Some(p)))); }
    v
}

fn retangulo(doc: &lopdf::Document, o: Option<&Object>) -> Option<[f32; 4]> {
    let v = crate::objetos::vetor(doc, o);
    (v.len() == 4).then(|| [v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])])
}

/// Cada linha de texto da página letra a letra, com a caixa de cada uma (o espaço do recuo não tem caixa).
fn linhas_com_caixas(a: &crate::objetos::Analise) -> Vec<(Vec<char>, Vec<Option<[f32; 4]>>)> {
    a.lugares.iter().filter(|l| !l.escritas.is_empty()).map(|lugar| {
        let (mut t, mut caixas): (Vec<char>, Vec<Option<[f32; 4]>>) = (Vec::new(), Vec::new());
        for item in lugar.escritas.iter().filter_map(|i| a.letras.get(i)).flatten() {
            match item {
                ItemTj::Glifo { texto, caixa, .. } => for c in texto.chars() { t.push(c); caixas.push(Some(*caixa)); },
                ItemTj::Recuo(n) if n.as_float().unwrap_or(0.0) < -180.0 && t.last() != Some(&' ') => { t.push(' '); caixas.push(None); }
                ItemTj::Recuo(_) => {}
            }
        }
        (t, caixas)
    }).collect()
}

impl DocumentoPdf {
    /// A caixa das letras de cada (linha, trecho) selecionado na página: a seleção de texto dá a mesma
    /// largura a todas as letras, e "iiii MMMM" deixava M de fora da tarja. `None` onde não acha.
    pub fn caixas_dos_trechos(&self, pagina: u32, trechos: &[([f32; 4], String)]) -> Vec<Option<[f32; 4]>> {
        let Ok(a) = self.analisar_inteira(pagina, true) else { return vec![None; trechos.len()] };
        let linhas = linhas_com_caixas(&a);
        trechos.iter().map(|(linha, trecho)| {
            let busca: Vec<char> = trecho.trim().chars().collect();
            if busca.is_empty() { return None; }
            let toca = |c: &[f32; 4]| c[0] < linha[2] && c[2] > linha[0] && c[1] < linha[3] && c[3] > linha[1];
            linhas.iter().filter(|(_, c)| c.iter().flatten().any(toca)).find_map(|(t, caixas)| {
                let i = t.windows(busca.len()).position(|w| w == busca.as_slice())?;
                caixas[i..i + busca.len()].iter().flatten().fold(None, |acc, c| Some(unir(acc, *c)))
            })
        }).collect()
    }

    /// Trechos com `busca` (sem diferenciar maiúscula) e com os `padroes`, em todas as páginas, e as
    /// páginas cujo conteúdo não deu para ler (o que estiver nelas não foi procurado).
    pub fn achar_para_tarja(&self, busca: &str, padroes: &[Padrao]) -> (Vec<Achado>, Vec<u32>) {
        let (mut achados, mut ilegiveis) = (Vec::new(), Vec::new());
        for pagina in 1..=self.total_paginas() {
            let Ok(a) = self.analisar_inteira(pagina, true) else { ilegiveis.push(pagina); continue };
            for (t, caixas) in linhas_com_caixas(&a) {
                for (i, f, tipo) in trechos(&t, busca, padroes) {
                    let Some(caixa) = caixas[i..f].iter().flatten().fold(None, |acc, c| Some(unir(acc, *c))) else { continue };
                    achados.push(Achado { pagina, texto: t[i..f].iter().collect(), caixa, tipo });
                }
            }
            let Ok(id) = self.id_pagina(pagina) else { continue };
            // Texto dentro de um grupo (timbre, carimbo, página importada): a caixa é a do grupo, que a tarja tira inteiro.
            let xobjetos = self.recursos(id).1;
            for (o, l) in a.objetos.iter().zip(&a.lugares).filter(|(o, _)| o.tipo == crate::TipoObjeto::Grupo) {
                let Some(xid) = a.ops.get(l.insercao).and_then(|op| op.operands.first()).and_then(|n| n.as_name().ok()).and_then(|n| xobjetos.get(n)) else { continue };
                let Some(texto) = crate::objetos::texto_de_forma(&self.documento, *xid, 0) else { ilegiveis.push(pagina); continue };
                for linha in texto.lines() {
                    let t: Vec<char> = linha.chars().collect();
                    for (i, f, tipo) in trechos(&t, busca, padroes) { achados.push(Achado { pagina, texto: t[i..f].iter().collect(), caixa: o.caixa, tipo }); }
                }
            }
            // O texto de comentários (nota, caixa de texto) não está no conteúdo da página: a caixa é a da anotação.
            for o in self.lista_anotacoes(id) {
                let d = match &o { Object::Reference(r) => self.documento.get_dictionary(*r).ok(), Object::Dictionary(d) => Some(d), _ => None };
                let Some(d) = d else { continue };
                let (Some(texto), Some(caixa)) = (d.get(b"Contents").ok().and_then(|c| lopdf::decode_text_string(c).ok()), retangulo(&self.documento, d.get(b"Rect").ok())) else { continue };
                let t: Vec<char> = texto.chars().collect();
                for (i, f, tipo) in trechos(&t, busca, padroes) { achados.push(Achado { pagina, texto: t[i..f].iter().collect(), caixa, tipo }); }
            }
        }
        // Valor digitado em campo também não está no conteúdo: a caixa é a do campo.
        for c in self.campos() {
            let t: Vec<char> = c.valor.chars().collect();
            for (i, f, tipo) in trechos(&t, busca, padroes) { achados.push(Achado { pagina: c.pagina, texto: t[i..f].iter().collect(), caixa: c.caixa, tipo }); }
        }
        ilegiveis.dedup();
        (achados, ilegiveis)
    }

    /// Aplica as tarjas (página, caixa): some com as letras que a caixa cobre
    /// (10% ou mais), pinta de preto os pixels das imagens debaixo (ou tira a
    /// imagem, quando não sabe decodificar), tira grupos e anotações que
    /// tocam a caixa e desenhos com um quarto ou mais debaixo dela. `rotulo` vai em branco
    /// sobre a tarja. Devolve quantas letras saíram.
    pub fn tarjar(&mut self, marcas: &[(u32, [f32; 4])], rotulo: &str, apagar: ApagarPixels<'_>) -> Result<usize, String> {
        self.tarjar_com_cor(marcas, rotulo, [0.0; 3], apagar)
    }

    /// Como `tarjar`, com a tarja na `cor` (RGB 0–1); o rótulo sai branco em tarja escura e preto em clara.
    pub fn tarjar_com_cor(&mut self, marcas: &[(u32, [f32; 4])], rotulo: &str, cor: [f32; 3], apagar: ApagarPixels<'_>) -> Result<usize, String> {
        let mut por_pagina: BTreeMap<u32, Vec<[f32; 4]>> = BTreeMap::new();
        for &(p, c) in marcas { por_pagina.entry(p).or_default().push(c); }
        // Cada página com os seus recursos (herdados do /Pages viram cópia dela): o que a tarja troca ou
        // tira (imagem, propriedades) fica só na página tarjada e não escapa por um dicionário do pai.
        if !por_pagina.is_empty() { self.achatar()?; }
        let mut letras = 0;
        // PieceInfo: o original editável do Illustrator e de outros editores, com o texto tarjado; fica também
        // em formas e imagens, não só na página. Nada o desenha: sai de todo o arquivo.
        if !por_pagina.is_empty() {
            for o in self.documento.objects.values_mut() {
                if let Some(d) = match o { Object::Dictionary(d) => Some(d), Object::Stream(s) => Some(&mut s.dict), _ => None } { d.remove(b"PieceInfo"); }
            }
        }
        // Elementos da estrutura (PDF com tags) por página, lidos uma vez: varrer o arquivo a cada
        // página tarjada ficava quadrático num documento grande.
        let mut por_pg: std::collections::HashMap<ObjectId, Vec<ObjectId>> = std::collections::HashMap::new();
        let pg_de = |d: &Dictionary| d.get(b"Pg").ok().and_then(|p| p.as_reference().ok());
        for (k, o) in &self.documento.objects {
            let Ok(d) = o.as_dict() else { continue };
            let mut pg = pg_de(d);
            // O /Pg é herdado: um Span sem ele vale pela página do <P> de cima (o ActualText dele ficava).
            let mut acima = d;
            for _ in 0..64 {
                if pg.is_some() || !acima.has(b"S") { break; }
                let Some(pai) = acima.get(b"P").ok().and_then(|p| p.as_reference().ok()).and_then(|r| self.documento.get_dictionary(r).ok()) else { break };
                pg = pg_de(pai);
                acima = pai;
            }
            if let Some(pg) = pg { por_pg.entry(pg).or_default().push(*k); }
        }
        for (&pagina, caixas) in &por_pagina {
            let id = self.id_pagina(pagina)?;
            let mut a = self.analisar_inteira(pagina, true)?;
            for (&i, itens) in &a.letras {
                // Letra meio coberta também sai: escondida no preto, continuaria copiável. Uma lasca
                // (menos de 10%) é a caixa da letra vizinha encostando, que fica à vista.
                let some = |c: &[f32; 4]| caixas.iter().any(|r| coberto(*c, *r) >= 0.1);
                if !itens.iter().any(|it| matches!(it, ItemTj::Glifo { caixa, .. } if some(caixa))) { continue; }
                let mut arr = Vec::new();
                let mut atual: Vec<u8> = Vec::new();
                let soltar = |atual: &mut Vec<u8>, arr: &mut Vec<Object>| if !atual.is_empty() {
                    arr.push(Object::String(std::mem::take(atual), lopdf::StringFormat::Hexadecimal));
                };
                // As letras que saem seguidas viram um avanço só: um número por letra contaria as
                // letras e a largura de cada uma, o que basta para adivinhar o nome numa lista.
                let mut vao: Option<f32> = None;
                let fechar = |vao: &mut Option<f32>, arr: &mut Vec<Object>| if let Some(v) = vao.take() { arr.push(Object::Real(v)); };
                for it in itens {
                    match it {
                        ItemTj::Glifo { caixa, k, .. } if some(caixa) => { soltar(&mut atual, &mut arr); *vao.get_or_insert(0.0) += *k; letras += 1; }
                        ItemTj::Glifo { bytes, .. } => { fechar(&mut vao, &mut arr); atual.extend_from_slice(bytes) }
                        ItemTj::Recuo(o) => match (vao.as_mut(), o.as_float()) {
                            (Some(v), Ok(n)) => *v += n,
                            _ => { soltar(&mut atual, &mut arr); fechar(&mut vao, &mut arr); arr.push(o.clone()); }
                        },
                    }
                }
                soltar(&mut atual, &mut arr);
                fechar(&mut vao, &mut arr);
                a.ops[i] = Operation::new("TJ", vec![Object::Array(arr)]);
            }
            let (_, xobjetos) = self.recursos(id);
            let nome_em = |op: &Operation| op.operands.first().and_then(|n| n.as_name().ok()).map(<[u8]>::to_vec);
            let mut remover: Vec<usize> = Vec::new();
            let mut pixels: Vec<(ObjectId, usize, Vec<[f32; 4]>, Vec<u8>)> = Vec::new();
            // Nome de XObject cujo `Do` saiu: sai também dos recursos, senão o fluxo fica no arquivo.
            let mut sem_uso: Vec<Vec<u8>> = Vec::new();
            for (k, o) in a.objetos.iter().enumerate() {
                let toca: Vec<[f32; 4]> = caixas.iter().copied().filter(|c| cruza(o.caixa, *c)).collect();
                if toca.is_empty() { continue; }
                let lugar = &a.lugares[k];
                let nome = nome_em(&a.ops[lugar.insercao]).filter(|_| a.ops[lugar.insercao].operator == "Do");
                match o.tipo {
                    TipoObjeto::Imagem { .. } => match nome.as_ref().and_then(|n| xobjetos.get(n)).copied() {
                        Some(x) => pixels.push((x, k, toca, nome.unwrap_or_default())),
                        // Imagem embutida (BI…EI): sai do conteúdo.
                        None => remover.extend(lugar.insercao..lugar.fim),
                    },
                    // shortcut: o grupo (Form XObject) sai inteiro, mesmo o pedaço fora da caixa; ler o conteúdo dele quando houver carimbo grande tarjado.
                    TipoObjeto::Grupo => { remover.extend(lugar.insercao..lugar.fim); sem_uso.extend(nome); }
                    // shortcut: desenho com um quarto ou mais debaixo da caixa sai inteiro (texto em curvas, assinatura desenhada); um traço longo que só passa por ela (borda de tabela) fica, e um caminho único com a linha toda em curvas também; cortar o caminho pela caixa se aparecer PDF assim.
                    TipoObjeto::Desenho if toca.iter().any(|c| coberto(o.caixa, *c) >= 0.25) => remover.extend(lugar.insercao..lugar.fim),
                    _ => {}
                }
            }
            let mut preta = None;
            // A imagem pode ser a mesma em outras páginas (logo, scan repetido): apaga numa cópia só
            // desta página. A mesma imagem duas vezes aqui usa a mesma cópia (as duas tarjas valem).
            let mut copias: std::collections::HashMap<ObjectId, ObjectId> = std::collections::HashMap::new();
            for (x, k, toca, nome) in pixels {
                let lugar = &a.lugares[k];
                let alvo = match copias.get(&x) {
                    Some(c) => Some(*c),
                    None => self.documento.get_object(x).ok().cloned().map(|o| self.documento.add_object(o)),
                };
                if let Some(c) = alvo {
                    if self.apagar_pixels(c, lugar.matriz, &toca, apagar) {
                        // O XMP da original (o do Photoshop guarda uma miniatura) mostraria a imagem sem a tarja.
                        if let Ok(st) = self.documento.get_object_mut(c).and_then(lopdf::Object::as_stream_mut) { st.dict.remove(b"Metadata"); }
                        // Todo nome que desenha a mesma imagem passa para a cópia (/Im1 e /Im2 → x).
                        copias.insert(x, c);
                        self.trocar_xobjeto(id, &nome, Some(c));
                        continue;
                    }
                    if !copias.contains_key(&x) { self.documento.objects.remove(&c); }
                }
                // Sem decodificar, a imagem inteira vira um pixel preto: a página digitalizada não some da tela.
                let p = *preta.get_or_insert_with(|| self.documento.add_object(Stream::new(dictionary! {
                    "Type" => "XObject", "Subtype" => "Image", "Width" => 1, "Height" => 1, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
                }, vec![0])));
                self.trocar_xobjeto(id, &nome, Some(p));
            }
            // Uma passada só: `remove` um a um era quadrático (planta de CAD com 200 mil operações levava minutos).
            let remover: std::collections::HashSet<usize> = remover.into_iter().collect();
            let mut i = 0;
            a.ops.retain(|_| { i += 1; !remover.contains(&(i - 1)) });
            for nome in sem_uso {
                // O mesmo nome desenhado fora da caixa continua valendo.
                if !a.ops.iter().any(|op| op.operator == "Do" && nome_em(op).as_ref() == Some(&nome)) { self.trocar_xobjeto(id, &nome, None); }
            }
            // ActualText, Alt e E guardam o texto tarjado em claro: no próprio BDC ou, por nome, em /Properties.
            let mut nomes: Vec<Vec<u8>> = Vec::new();
            for op in a.ops.iter_mut().filter(|op| op.operator == "BDC") {
                match op.operands.get_mut(1) {
                    Some(Object::Dictionary(d)) => tirar_texto_alt(d),
                    Some(Object::Name(n)) => nomes.push(n.clone()),
                    _ => {}
                }
            }
            if !nomes.is_empty() { self.tirar_texto_das_propriedades(id, &nomes); }
            // PDF com tags (Word): o elemento da estrutura desta página guarda o texto em /ActualText e /Alt.
            for &e in por_pg.get(&id).map(Vec::as_slice).unwrap_or_default() { if let Ok(d) = self.documento.get_dictionary_mut(e) { tirar_texto_alt(d); } }
            // A miniatura da página mostra o que foi tarjado.
            // PieceInfo: o original editável do Illustrator e de outros editores, com o texto tarjado.
            if let Ok(p) = self.documento.get_dictionary_mut(id) { for k in [&b"Thumb"[..], b"PieceInfo", b"LastModified"] { p.remove(k); } }
            // O conteúdo antigo fica entre q/Q: o preto sai no espaço da página.
            a.ops.insert(0, Operation::new("q", vec![]));
            a.ops.push(Operation::new("Q", vec![]));
            a.ops.push(Operation::new("q", vec![]));
            a.ops.push(Operation::new("rg", cor.map(Object::Real).to_vec()));
            for c in caixas {
                a.ops.push(Operation::new("re", vec![c[0].into(), c[1].into(), (c[2] - c[0]).into(), (c[3] - c[1]).into()]));
            }
            a.ops.push(Operation::new("f", vec![]));
            a.ops.push(Operation::new("Q", vec![]));
            self.gravar_conteudo(pagina, &a.ops, None)?;
            self.tirar_anotacoes(id, caixas);
        }
        if !rotulo.trim().is_empty() {
            for &(p, c) in marcas {
                let tamanho = ((c[3] - c[1]) * 0.7).clamp(4.0, 10.0);
                let x = c[0] + 2.0;
                let y = (c[1] + c[3]) / 2.0 - tamanho * 0.35;
                // Rótulo que não cabe na fonte padrão não impede a tarja.
                let clara = 0.299 * cor[0] + 0.587 * cor[1] + 0.114 * cor[2] > 0.5;
                let _ = self.inserir_texto(p, x, y, rotulo, tamanho, true, if clara { [0.0; 3] } else { [1.0; 3] });
            }
        }
        // Nada do que a tarja tirou (conteúdo antigo, campo, aparência) pode ficar solto no arquivo.
        crate::podar(&mut self.documento);
        self.modificado = true;
        Ok(letras)
    }

    /// Pinta de preto o pedaço da imagem `x` debaixo das caixas. `matriz` leva
    /// o quadrado 0..1 da imagem para a página.
    fn apagar_pixels(&mut self, x: ObjectId, matriz: crate::objetos::Matriz, caixas: &[[f32; 4]], apagar: ApagarPixels<'_>) -> bool {
        let Some(inv) = inversa(matriz) else { return false };
        let Some((w, h, componentes, jpeg, dados)) = ler_imagem(&self.documento, x) else { return false };
        let retangulos: Vec<[u32; 4]> = caixas.iter().map(|c| {
            let cantos = [(c[0], c[1]), (c[2], c[1]), (c[0], c[3]), (c[2], c[3])].map(|(px, py)| aplicar(inv, px, py));
            let (u0, u1) = (cantos.iter().map(|p| p.0).fold(f32::MAX, f32::min), cantos.iter().map(|p| p.0).fold(f32::MIN, f32::max));
            let (v0, v1) = (cantos.iter().map(|p| p.1).fold(f32::MAX, f32::min), cantos.iter().map(|p| p.1).fold(f32::MIN, f32::max));
            let px = |u: f32, n: u32, cima: bool| ((if cima { u.ceil() } else { u.floor() }).clamp(0.0, n as f32)) as u32;
            [px(u0.clamp(0.0, 1.0) * w as f32, w, false), px((1.0 - v1.clamp(0.0, 1.0)) * h as f32, h, false),
             px(u1.clamp(0.0, 1.0) * w as f32, w, true), px((1.0 - v0.clamp(0.0, 1.0)) * h as f32, h, true)]
        }).collect();
        let Some((novo, nw, nh)) = apagar(ImagemCrua { largura: w, altura: h, componentes, jpeg, dados: &dados }, &retangulos) else { return false };
        trocar_por_jpeg(&mut self.documento, x, novo, nw, nh);
        // A máscara de transparência guarda o contorno do que foi tarjado (a assinatura).
        if let Ok(s) = self.documento.get_object_mut(x).and_then(Object::as_stream_mut) { s.dict.remove(b"SMask"); }
        true
    }

    /// Troca (ou tira, com `None`) o XObject `nome` nos recursos da página. Os recursos
    /// podem ser herdados ou divididos com outras páginas: a página ganha cópia própria.
    fn trocar_xobjeto(&mut self, pagina: ObjectId, nome: &[u8], novo: Option<ObjectId>) {
        let doc = &self.documento;
        let Ok((direto, herdados)) = crate::objetos::recursos_da_pagina(doc, pagina) else { return };
        let dicts: Vec<&Dictionary> = direto.into_iter().chain(herdados.iter().filter_map(|r| doc.get_dictionary(*r).ok())).collect();
        let xobj = |d: &Dictionary| match d.get(b"XObject") {
            Ok(Object::Reference(r)) => doc.get_dictionary(*r).ok().cloned(),
            Ok(Object::Dictionary(x)) => Some(x.clone()),
            _ => None,
        };
        let Some(mut lista) = dicts.iter().filter_map(|d| xobj(d)).find(|x| x.has(nome)) else { return };
        let mut recursos = dicts.first().map(|d| (*d).clone()).unwrap_or_default();
        match novo { Some(n) => lista.set(nome.to_vec(), Object::Reference(n)), None => { lista.remove(nome); } }
        recursos.set("XObject", lista);
        if let Ok(p) = self.documento.get_dictionary_mut(pagina) { p.set("Resources", recursos); }
    }

    /// Tira o texto alternativo das propriedades `nomes` dos recursos da página. Os recursos podem ser
    /// divididos com outras páginas (herdados do /Pages, ou a mesma propriedade por referência): a página
    /// tarjada ganha cópias próprias e só elas perdem o texto (as outras páginas ficam com o seu /Alt).
    fn tirar_texto_das_propriedades(&mut self, pagina: ObjectId, nomes: &[Vec<u8>]) {
        let doc = &self.documento;
        let resolver = |o: &Object| match o { Object::Reference(r) => doc.get_dictionary(*r).ok().cloned(), Object::Dictionary(d) => Some(d.clone()), _ => None };
        let Some(mut recursos) = self.herdado(pagina, b"Resources").and_then(resolver) else { return };
        let Some(mut props) = recursos.get(b"Properties").ok().and_then(resolver) else { return };
        let mut copias = Vec::new();
        for n in nomes {
            match props.get(n).ok().cloned() {
                Some(Object::Reference(r)) => if let Ok(mut d) = self.documento.get_dictionary(r).cloned() {
                    tirar_texto_alt(&mut d);
                    copias.push((n.clone(), d));
                },
                Some(Object::Dictionary(mut d)) => { tirar_texto_alt(&mut d); props.set(n.clone(), d); }
                _ => {}
            }
        }
        for (n, d) in copias { let novo = self.documento.add_object(d); props.set(n, novo); }
        recursos.set("Properties", props);
        if let Ok(p) = self.documento.get_dictionary_mut(pagina) { p.set("Resources", recursos); }
    }

    fn tirar_anotacoes(&mut self, pagina: ObjectId, caixas: &[[f32; 4]]) {
        let anotacoes = self.lista_anotacoes(pagina);
        if anotacoes.is_empty() { return; }
        let doc = &self.documento;
        fn dicionario<'a>(doc: &'a lopdf::Document, o: &'a Object) -> Option<&'a Dictionary> {
            match o { Object::Reference(r) => doc.get_dictionary(*r).ok(), o => o.as_dict().ok() }
        }
        let toca = |o: &Object| -> bool {
            let Some(r) = dicionario(doc, o).and_then(|d| retangulo(doc, d.get(b"Rect").ok())) else { return false };
            caixas.iter().any(|c| cruza(r, *c))
        };
        let (mut saem, mut ficam): (Vec<Object>, Vec<Object>) = anotacoes.into_iter().partition(|o| toca(o));
        // O popup (na margem) e as respostas guardam o texto do comentário tarjado: saem junto.
        loop {
            let ids: std::collections::HashSet<ObjectId> = saem.iter().filter_map(|o| o.as_reference().ok()).collect();
            let preso = |o: &Object| dicionario(doc, o).is_some_and(|d| [&b"Parent"[..], b"IRT"].iter()
                .any(|k| d.get(k).and_then(Object::as_reference).is_ok_and(|r| ids.contains(&r))));
            let (mais, resto): (Vec<Object>, Vec<Object>) = ficam.into_iter().partition(|o| preso(o));
            ficam = resto;
            if mais.is_empty() { break; }
            saem.extend(mais);
        }
        if let Ok(p) = self.documento.get_dictionary_mut(pagina) { p.set("Annots", ficam); }
        // O valor do campo mora no /AcroForm, não na página: o campo tarjado sai de lá também.
        let saem: std::collections::HashSet<ObjectId> = saem.iter().filter_map(|o| o.as_reference().ok()).collect();
        if !saem.is_empty() { self.tirar_campos(&saem); }
    }

    /// Tira título, autor, programa e datas (Info e XMP, também das imagens e páginas), o EXIF das fotos e os anexos.
    /// Tira os `textos` tarjados dos títulos dos marcadores e do título, assunto e palavras-chave do
    /// documento: sem isso "Contrato – CPF 123…" seguia no painel de marcadores de qualquer leitor.
    /// Devolve quantos títulos mudaram.
    pub fn tarjar_titulos(&mut self, textos: &[String]) -> usize {
        let textos: Vec<&String> = textos.iter().filter(|t| !t.trim().is_empty()).collect();
        if textos.is_empty() { return 0; }
        // O Info inteiro (Autor, Criador e chaves próprias) e, nos comentários, o autor e o texto: o nome tarjado seguia lá.
        let info = self.documento.trailer.get(b"Info").and_then(Object::as_reference).ok();
        let mut n = 0;
        for (id, o) in self.documento.objects.iter_mut() {
            let Ok(d) = o.as_dict_mut() else { continue };
            // O /T do widget é o nome do campo: vai em `tarjar_nomes_de_campo`, que não deixa dois iguais.
            let comentario = d.get(b"Subtype").is_ok_and(|s| s.as_name().is_ok_and(|s| s != b"Widget")) && d.has(b"Rect");
            let chaves: Vec<Vec<u8>> = if Some(*id) == info { d.iter().map(|(k, _)| k.clone()).collect() } else {
                let mut v: Vec<Vec<u8>> = [&b"Title"[..], b"Subject", b"Keywords", b"Author", b"Creator"].map(<[u8]>::to_vec).to_vec();
                if comentario { v.extend([b"T".to_vec(), b"Contents".to_vec()]); }
                v
            };
            for k in chaves {
                let Some(antes) = d.get(&k).ok().filter(|t| t.as_str().is_ok()).and_then(|t| lopdf::decode_text_string(t).ok()) else { continue };
                let depois = textos.iter().fold(antes.clone(), |t, x| riscar(&t, x));
                if depois != antes { d.set(k, lopdf::text_string(&depois)); n += 1; }
            }
        }
        n += self.tarjar_rotulos_e_destinos(&textos);
        n += self.tarjar_nomes_de_campo(&textos);
        // O XMP do catálogo repete o título (dc:title) e é o que o navegador mostra: sai junto, também
        // quando só ele tem o texto (PDF 2.0 sem Info).
        let xmp = self.xmp_do_catalogo();
        if xmp.is_some_and(|x| { let x = crate::sem_entidades(&x); textos.iter().any(|t| x.contains(t.as_str())) }) {
            if let Ok(c) = self.documento.catalog_mut() { c.remove(b"Metadata"); }
            n += 1;
        }
        if n > 0 {
            if let Ok(c) = self.documento.catalog_mut() { c.remove(b"Metadata"); }
            self.modificado = true;
        }
        n
    }

    /// O prefixo dos rótulos de página ("Anexo João Silva – 1") e o nome dos destinos nomeados (o leitor mostra
    /// os dois) também guardam texto. O destino renomeado leva junto os links, marcadores e ações que o usam.
    fn tarjar_rotulos_e_destinos(&mut self, textos: &[&String]) -> usize {
        let riscado = |t: &str| textos.iter().fold(t.to_string(), |t, x| riscar(&t, x));
        let mut trechos = self.trechos_rotulos();
        let mut n = 0;
        for t in &mut trechos {
            let novo = riscado(&t.prefixo);
            if novo != t.prefixo { t.prefixo = novo; n += 1; }
        }
        if n > 0 && self.gravar_trechos(trechos.iter()).is_err() { n = 0; }
        let mut trocas: std::collections::HashMap<Vec<u8>, Vec<u8>> = std::collections::HashMap::new();
        let _ = self.mudar_destinos(|pares| {
            let mut usados: std::collections::HashSet<Vec<u8>> = pares.iter().map(|(k, _)| k.clone()).collect();
            for (k, _) in pares.iter_mut() {
                let antes = crate::navegacao::nome_legivel(k);
                let depois = riscado(&antes);
                if depois == antes { continue; }
                // Dois nomes que viram o mesmo depois de riscados ganham um número.
                let novo = (1..).map(|i| if i == 1 { depois.clone() } else { format!("{depois} {i}") })
                    .map(|t| lopdf::text_string(&t).as_str().map(<[u8]>::to_vec).unwrap_or_default())
                    .find(|b| !usados.contains(b)).unwrap_or_default();
                usados.insert(novo.clone());
                trocas.insert(std::mem::replace(k, novo.clone()), novo);
            }
            if trocas.is_empty() { Err(String::new()) } else { Ok(()) }
        });
        if !trocas.is_empty() {
            for o in self.documento.objects.values_mut() { crate::navegacao::trocar_destino(o, &trocas); }
            n += trocas.len();
        }
        n
    }

    /// O nome do campo (/T, o leitor mostra) e a dica (/TU) também guardam texto. Nome que, riscado, ficaria igual
    /// ao de um irmão ganha um número: dois campos com o mesmo nome viram um só valor.
    fn tarjar_nomes_de_campo(&mut self, textos: &[&String]) -> usize {
        let riscado = |t: &str| textos.iter().fold(t.to_string(), |t, x| riscar(&t, x));
        let ler = |d: &Dictionary, k: &[u8]| d.get(k).ok().filter(|t| t.as_str().is_ok()).and_then(|t| lopdf::decode_text_string(t).ok());
        let pai = |d: &Dictionary| d.get(b"Parent").and_then(Object::as_reference).ok();
        // Campo: tem /T e (/FT, /Kids ou /Parent); comentário com /T é o autor, já tratado acima.
        let campos: Vec<ObjectId> = self.documento.objects.iter()
            .filter_map(|(id, o)| o.as_dict().ok().filter(|d| d.has(b"T") && (d.has(b"FT") || d.has(b"Kids") || d.has(b"Parent")) && !(d.has(b"Rect") && d.get(b"Subtype").is_ok_and(|s| s.as_name().is_ok_and(|s| s != b"Widget")))).map(|_| *id))
            .collect();
        let mut usados: std::collections::HashSet<(Option<ObjectId>, String)> = campos.iter()
            .filter_map(|id| self.documento.get_dictionary(*id).ok().and_then(|d| Some((pai(d), ler(d, b"T")?)))).collect();
        let mut n = 0;
        for id in campos {
            let Ok(d) = self.documento.get_dictionary_mut(id) else { continue };
            if let Some(dica) = ler(d, b"TU") {
                let nova = riscado(&dica);
                if nova != dica { d.set("TU", lopdf::text_string(&nova)); n += 1; }
            }
            let Some(nome) = ler(d, b"T") else { continue };
            let depois = riscado(&nome);
            if depois == nome { continue; }
            let p = pai(d);
            let novo = (1..).map(|i| if i == 1 { depois.clone() } else { format!("{depois} {i}") })
                .find(|t| !usados.contains(&(p, t.clone()))).unwrap_or_default();
            usados.insert((p, novo.clone()));
            d.set("T", lopdf::text_string(&novo));
            n += 1;
        }
        n
    }

    pub fn limpar_metadados(&mut self) {
        // O mesmo do Limpar e sanitizar: sem isso o XMP e o EXIF das fotos (autor, GPS) ficavam no PDF tarjado.
        self.tirar_metadados();
        tirar_anexos(&mut self.documento);
        self.modificado = true;
    }
}

/// `texto` com cada ocorrência de `x` (sem diferenciar maiúsculas) trocada por █, uma por letra.
fn riscar(texto: &str, x: &str) -> String {
    let (t, x): (Vec<char>, Vec<char>) = (texto.chars().collect(), x.chars().collect());
    let igual = |a: char, b: char| a.to_lowercase().eq(b.to_lowercase());
    let mut saida = String::with_capacity(texto.len());
    let mut i = 0;
    while i < t.len() {
        if i + x.len() <= t.len() && t[i..i + x.len()].iter().zip(&x).all(|(&a, &b)| igual(a, b)) {
            saida.extend(std::iter::repeat_n('█', x.len()));
            i += x.len();
        } else { saida.push(t[i]); i += 1; }
    }
    saida
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::objetos::testes::{no_arquivo, pdf_com};

    /// Põe o fluxo nos recursos da página 1 com o `nome`.
    fn com_xobjeto(pdf: &mut DocumentoPdf, nome: &str, fluxo: Stream) -> ObjectId {
        let x = pdf.documento.add_object(fluxo);
        let id = pdf.id_pagina(1).unwrap();
        let rec = pdf.documento.get_dictionary_mut(id).unwrap().get_mut(b"Resources").unwrap().as_dict_mut().unwrap();
        rec.get_mut(b"XObject").unwrap().as_dict_mut().unwrap().set(nome, x);
        x
    }

    const PAGINA: [f32; 4] = [0.0, 0.0, 595.0, 842.0];

    #[test]
    fn tarja_branca_com_rotulo_preto() {
        let mut pdf = pdf_com("BT /F1 12 Tf 100 700 Td (SEGREDO) Tj ET");
        pdf.tarjar_com_cor(&[(1, [90.0, 690.0, 200.0, 720.0])], "X", [1.0; 3], &|_, _| None).unwrap();
        let bytes = pdf.serializar().unwrap();
        assert!(!no_arquivo(&bytes, b"SEGREDO"));
        let pdf = crate::DocumentoPdf::de_bytes(&bytes, None).unwrap();
        let ops: Vec<String> = pdf.documento.get_pages().keys().flat_map(|&n| crate::objetos::conteudo_da_pagina(&pdf.documento, pdf.id_pagina(n).unwrap(), 1 << 20).unwrap().operations)
            .filter(|o| o.operator == "rg").map(|o| format!("{:?}", o.operands.iter().map(|x| x.as_float().unwrap()).collect::<Vec<_>>())).collect();
        assert!(ops.contains(&"[1.0, 1.0, 1.0]".to_string()), "fundo branco: {ops:?}");
        assert!(ops.contains(&"[0.0, 0.0, 0.0]".to_string()), "rótulo preto: {ops:?}");
    }

    #[test]
    fn tarja_tira_do_arquivo_imagem_grupo_e_embutida() {
        // Imagem que o adaptador não decodifica: vira um pixel preto, a original sai do arquivo.
        let mut pdf = pdf_com("q 100 0 0 100 100 100 cm /Im2 Do Q");
        com_xobjeto(&mut pdf, "Im2", Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 9, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 }, b"IMGSECRET".to_vec()));
        pdf.tarjar(&[(1, PAGINA)], "", &|_, _| None).unwrap();
        assert!(!no_arquivo(&pdf.serializar().unwrap(), b"IMGSECRET"));
        assert!(matches!(pdf.objetos(1).unwrap()[0].tipo, TipoObjeto::Imagem { largura: 1, altura: 1 }));
        // Form XObject com texto.
        let mut pdf = pdf_com("q /Fm1 Do Q");
        com_xobjeto(&mut pdf, "Fm1", Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 500.into(), 500.into()] }, b"BT /F1 12 Tf 10 10 Td (FORMSECRET) Tj ET".to_vec()));
        pdf.tarjar(&[(1, PAGINA)], "", &|_, _| None).unwrap();
        assert!(!no_arquivo(&pdf.serializar().unwrap(), b"FORMSECRET"));
        // Imagem embutida no conteúdo.
        let mut pdf = pdf_com("q 100 0 0 100 100 100 cm BI /W 9 /H 1 /BPC 8 /CS /DeviceGray ID INLSECRET EI Q");
        assert!(matches!(pdf.objetos(1).unwrap()[0].tipo, TipoObjeto::Imagem { largura: 9, altura: 1 }));
        pdf.tarjar(&[(1, [150.0, 150.0, 160.0, 160.0])], "", &|_, _| None).unwrap();
        assert!(!no_arquivo(&pdf.serializar().unwrap(), b"INLSECRET"));
    }

    #[test]
    fn tarja_tira_mascara_e_texto_alternativo() {
        let mut pdf = pdf_com("q 100 0 0 100 100 100 cm /Im2 Do Q");
        let m = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 9, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 }, b"MASKSECRE".to_vec()));
        com_xobjeto(&mut pdf, "Im2", Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 9, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8, "SMask" => m }, b"abcdefghi".to_vec()));
        pdf.tarjar(&[(1, PAGINA)], "", &|_, _| Some((b"\xff\xd8JPEGPRETO".to_vec(), 9, 1))).unwrap();
        assert!(!no_arquivo(&pdf.serializar().unwrap(), b"MASKSECRE"));

        let mut pdf = pdf_com("/Span <</ActualText (123.456.789-09) /Alt (123.456.789-09)>> BDC BT /F1 12 Tf 72 700 Td (123.456.789-09) Tj ET EMC");
        let achados = pdf.achar_para_tarja("", &[Padrao::Cpf]).0;
        pdf.tarjar(&[(1, achados[0].caixa)], "", &|_, _| None).unwrap();
        assert!(!no_arquivo(&pdf.serializar().unwrap(), b"123.456.789-09"));
    }

    #[test]
    fn tarja_em_imagem_repetida_nao_estraga_a_outra_pagina_e_tira_alt_da_estrutura() {
        // /Im2 e /Im3 apontam para a mesma imagem: as duas passam para a cópia tarjada.
        let mut pdf = pdf_com("q 100 0 0 100 100 100 cm /Im2 Do Q q 100 0 0 100 300 300 cm /Im3 Do Q");
        let x = com_xobjeto(&mut pdf, "Im2", Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 9, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 }, b"abcdefghi".to_vec()));
        let pg = pdf.id_pagina(1).unwrap();
        pdf.documento.get_dictionary_mut(pg).unwrap().get_mut(b"Resources").unwrap().as_dict_mut().unwrap()
            .get_mut(b"XObject").unwrap().as_dict_mut().unwrap().set("Im3", x);
        // A mesma imagem em "outra página" e um elemento de estrutura (PDF com tags) desta página.
        let id = pdf.id_pagina(1).unwrap();
        let elem = pdf.documento.add_object(dictionary! { "S" => "Figure", "Pg" => id, "Alt" => Object::string_literal("SEGREDO") });
        let c = pdf.documento.catalog_mut().unwrap();
        c.set("OutraPagina", x);
        c.set("Elem", elem);
        pdf.tarjar(&[(1, PAGINA)], "", &|_, _| Some((b"\xff\xd8JPEGPRETO".to_vec(), 9, 1))).unwrap();
        assert_eq!(pdf.documento.get_object(x).unwrap().as_stream().unwrap().content, b"abcdefghi");
        let rec = crate::objetos::recursos_da_pagina(&pdf.documento, id).unwrap().0.unwrap().clone();
        let agora = rec.get(b"XObject").unwrap().as_dict().unwrap().get(b"Im2").unwrap().as_reference().unwrap();
        assert_ne!(agora, x, "a página tarjada aponta para a cópia");
        let im3 = rec.get(b"XObject").unwrap().as_dict().unwrap().get(b"Im3").unwrap().as_reference().unwrap();
        assert_ne!(im3, x, "o outro nome da mesma imagem também sai do original");
        assert!(!pdf.documento.get_dictionary(elem).unwrap().has(b"Alt"));
    }

    #[test]
    fn padroes_brasileiros() {
        let t: Vec<char> = "CPF 123.456.789-09, CNPJ 12.345.678/0001-90, tel (11) 98765-4321, maria.silva@email.com. CEP 01310-100; 1234.567.890-123".chars().collect();
        let texto = |p| achar_padrao(&t, p).into_iter().map(|(i, f)| t[i..f].iter().collect::<String>()).collect::<Vec<_>>();
        assert_eq!(texto(Padrao::Cpf), ["123.456.789-09"]);
        assert_eq!(texto(Padrao::Cnpj), ["12.345.678/0001-90"]);
        assert_eq!(texto(Padrao::Telefone), ["(11) 98765-4321"]);
        assert_eq!(texto(Padrao::Email), ["maria.silva@email.com"]);
        assert_eq!(texto(Padrao::Cep), ["01310-100"]);
    }

    #[test]
    fn nomes_por_deixa_e_pela_forma() {
        let t: Vec<char> = "Nome: JOÃO PEDRO SOUZA, CPF 1. Paciente - Ana Lima. Assinado por Maria da Silva Santos na \
            Secretaria da Fazenda Estadual, Rua Augusta. Então Pedro".chars().collect();
        let achados: Vec<String> = achar_nomes(&t).into_iter().map(|(i, f)| t[i..f].iter().collect()).collect();
        assert_eq!(achados, ["JOÃO PEDRO SOUZA", "Ana Lima", "Maria da Silva Santos"]);
    }

    #[test]
    fn tarja_tira_o_campo_e_o_valor_do_arquivo() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (texto) Tj ET");
        pdf.criar_campo(1, [100.0, 400.0, 250.0, 420.0], &crate::CampoNovo::Texto, "Senha").unwrap();
        pdf.criar_campo(1, [100.0, 300.0, 250.0, 320.0], &crate::CampoNovo::Texto, "Fica").unwrap();
        let campo = pdf.campos().into_iter().find(|c| c.nome == "Senha").unwrap();
        pdf.preencher(&campo, "SEGREDO123").unwrap();
        // "Achar" vê o valor do campo (não está no conteúdo da página), com a caixa do campo.
        let achados = pdf.achar_para_tarja("segredo", &[]).0;
        assert_eq!(achados.len(), 1);
        assert_eq!((achados[0].pagina, achados[0].caixa), (1, [100.0, 400.0, 250.0, 420.0]));
        // O mesmo valor na cópia em XML (formulário XFA do LiveCycle).
        let af = match pdf.documento.catalog().unwrap().get(b"AcroForm").unwrap() { Object::Reference(r) => Some(*r), _ => None };
        let xfa = Object::string_literal("<senha>SEGREDO123</senha>");
        match af {
            Some(r) => pdf.documento.get_dictionary_mut(r).unwrap().set("XFA", xfa),
            None => pdf.documento.catalog_mut().unwrap().get_mut(b"AcroForm").unwrap().as_dict_mut().unwrap().set("XFA", xfa),
        }
        pdf.tarjar(&[(1, [90.0, 390.0, 260.0, 430.0])], "", &|_, _| None).unwrap();
        assert_eq!(pdf.campos().iter().map(|c| c.nome.as_str()).collect::<Vec<_>>(), ["Fica"]);
        assert!(!pdf.documento.objects.values().any(tem), "o valor tarjado ficou no arquivo");
    }

    /// "SEGREDO" em qualquer lugar do objeto (strings, dicionários, conteúdo de stream).
    fn tem(o: &Object) -> bool {
        let achar = |b: &[u8]| b.windows(7).any(|w| w == b"SEGREDO");
        match o {
            Object::String(b, _) => achar(b),
            Object::Array(v) => v.iter().any(tem),
            Object::Dictionary(d) => d.iter().any(|(_, v)| tem(v)),
            Object::Stream(st) => achar(&st.decompressed_content_with_limit(crate::TETO_FLUXO).unwrap_or_else(|_| st.content.clone())) || st.dict.iter().any(|(_, v)| tem(v)),
            _ => false,
        }
    }

    #[test]
    fn tarja_tira_actualtext_de_span_com_pg_so_no_pai() {
        let mut pdf = crate::objetos::testes::pdf_com("BT /F1 12 Tf 72 700 Td (Oi) Tj ET");
        let id = pdf.id_pagina(1).unwrap();
        let p = pdf.documento.add_object(dictionary! { "S" => "P", "Pg" => id });
        let span = pdf.documento.add_object(dictionary! { "S" => "Span", "P" => p, "ActualText" => Object::string_literal("ALTSECRET") });
        pdf.documento.get_dictionary_mut(p).unwrap().set("K", span);
        let raiz = pdf.documento.add_object(dictionary! { "Type" => "StructTreeRoot", "K" => p });
        pdf.documento.catalog_mut().unwrap().set("StructTreeRoot", raiz);
        pdf.tarjar(&[(1, [0.0, 0.0, 2000.0, 2000.0])], "", &|_, _| None).unwrap();
        assert!(!pdf.documento.get_dictionary(span).unwrap().has(b"ActualText"));
    }

    #[test]
    fn tarja_tira_o_alt_so_da_pagina_tarjada() {
        use lopdf::dictionary;
        let mut pdf = crate::objetos::testes::pdf_com("/Span /P1 BDC BT /F1 12 Tf 72 700 Td (Oi) Tj ET EMC");
        let id = pdf.id_pagina(1).unwrap();
        let alt = pdf.documento.add_object(dictionary! { "Alt" => Object::string_literal("Segredo") });
        let mut recursos = pdf.documento.get_dictionary(id).unwrap().get(b"Resources").ok().and_then(|r| match r {
            Object::Reference(r) => pdf.documento.get_dictionary(*r).ok().cloned(), Object::Dictionary(d) => Some(d.clone()), _ => None }).unwrap();
        recursos.set("Properties", dictionary! { "P1" => alt });
        let compartilhado = pdf.documento.add_object(recursos);
        pdf.documento.get_dictionary_mut(id).unwrap().set("Resources", compartilhado);
        // Segunda página igual, com os mesmos recursos por referência.
        let segunda = pdf.documento.add_object(pdf.documento.get_dictionary(id).unwrap().clone());
        let pai = pdf.documento.get_dictionary(id).unwrap().get(b"Parent").unwrap().as_reference().unwrap();
        let no = pdf.documento.get_dictionary_mut(pai).unwrap();
        if let Ok(Object::Array(k)) = no.get_mut(b"Kids") { k.push(segunda.into()); }
        no.set("Count", 2);
        pdf.tarjar(&[(1, [0.0, 0.0, 2000.0, 2000.0])], "", &|_, _| None).unwrap();
        let alt_de = |p: u32| {
            let pid = pdf.id_pagina(p).unwrap();
            let rec = match pdf.herdado(pid, b"Resources").unwrap() { Object::Reference(r) => pdf.documento.get_dictionary(*r).unwrap().clone(), o => o.as_dict().unwrap().clone() };
            let props = match rec.get(b"Properties").unwrap() { Object::Reference(r) => pdf.documento.get_dictionary(*r).unwrap().clone(), o => o.as_dict().unwrap().clone() };
            let d = match props.get(b"P1").unwrap() { Object::Reference(r) => pdf.documento.get_dictionary(*r).unwrap().clone(), o => o.as_dict().unwrap().clone() };
            d.has(b"Alt")
        };
        assert!(!alt_de(1), "a página tarjada perde o texto alternativo");
        assert!(alt_de(2), "a outra página fica com o dela");
    }

    #[test]
    fn recursos_herdados_escritos_no_pai_valem_para_objetos_e_tarja() {
        use lopdf::{dictionary, Stream};
        // Recursos direto no /Pages (sem referência), nada na página: o lopdf não os acha sozinho.
        let mut pdf = crate::objetos::testes::pdf_com("q 200 0 0 100 50 50 cm /Im1 Do Q BT /F1 12 Tf 72 700 Td (Segredo) Tj ET");
        let id = pdf.id_pagina(1).unwrap();
        let raiz = pdf.documento.get_dictionary(id).unwrap().get(b"Parent").unwrap().as_reference().unwrap();
        let recursos = pdf.documento.get_dictionary(id).unwrap().get(b"Resources").ok().and_then(|r| match r {
            Object::Reference(r) => pdf.documento.get_dictionary(*r).ok().cloned(), Object::Dictionary(d) => Some(d.clone()), _ => None }).unwrap();
        let img = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 }, vec![0, 255]));
        let mut recursos = recursos;
        recursos.set("XObject", dictionary! { "Im1" => img });
        pdf.documento.get_dictionary_mut(id).unwrap().remove(b"Resources");
        pdf.documento.get_dictionary_mut(raiz).unwrap().set("Resources", recursos);
        let objetos = pdf.objetos(1).unwrap();
        assert!(objetos.iter().any(|o| matches!(o.tipo, crate::TipoObjeto::Imagem { .. })), "{objetos:?}");
        // Gravado e aberto de novo: a abertura põe os recursos do /Pages por referência e o texto aparece.
        let aberto = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), Some("x.pdf".into())).unwrap();
        assert!(aberto.texto_pagina(1).unwrap().contains("Segredo"));
        assert!(!aberto.modificado, "abrir não deixa o arquivo como alterado");
        // A tarja na página inteira: a imagem não pode continuar desenhada.
        pdf.tarjar(&[(1, [0.0, 0.0, 2000.0, 2000.0])], "", &|_, _| None).unwrap();
        let relido = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert!(!relido.texto_pagina(1).unwrap().contains("Segredo"));
        // Sem conseguir apagar os pixels, a imagem inteira vira um pixel preto: /Im1 da página não é mais a original.
        let (direto, ids) = crate::objetos::recursos_da_pagina(&pdf.documento, id).unwrap();
        let im1 = direto.into_iter().chain(ids.iter().filter_map(|i| pdf.documento.get_dictionary(*i).ok()))
            .find_map(|r| r.get(b"XObject").ok().and_then(|x| match x { Object::Reference(i) => pdf.documento.get_dictionary(*i).ok(), Object::Dictionary(d) => Some(d), _ => None }))
            .and_then(|x| x.get(b"Im1").ok()).and_then(|o| o.as_reference().ok());
        assert!(im1.is_some() && im1 != Some(img), "a imagem sob a tarja ficou desenhada: {im1:?}");
    }

    #[test]
    fn tarja_nao_deixa_o_segredo_em_lugar_nenhum() {
        let mut pdf = pdf_com("/Span /MC0 BDC BT /F1 12 Tf 72 700 Td (texto) Tj ET EMC");
        let id = pdf.id_pagina(1).unwrap();
        let doc = &mut pdf.documento;
        // Nota sobre o texto, com o popup na margem apontando para ela, numa lista /Annots por referência.
        let nota = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Text", "Rect" => vec![70.into(), 695.into(), 90.into(), 715.into()],
            "Contents" => Object::string_literal("SEGREDO na nota") });
        let popup = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Popup", "Rect" => vec![500.into(), 700.into(), 590.into(), 800.into()],
            "Parent" => nota });
        doc.get_dictionary_mut(nota).unwrap().set("Popup", popup);
        let lista = doc.add_object(vec![Object::Reference(nota), Object::Reference(popup)]);
        let miniatura = doc.add_object(Stream::new(dictionary! { "Width" => 7, "Height" => 1, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 }, b"SEGREDO".to_vec()));
        let forma = doc.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form",
            "PieceInfo" => dictionary! { "Illustrator" => dictionary! { "Private" => Object::string_literal("SEGREDO da forma") } } }, b"".to_vec()));
        let pagina = doc.get_dictionary_mut(id).unwrap();
        pagina.set("Annots", lista);
        pagina.set("Thumb", miniatura);
        pagina.set("PieceInfo", dictionary! { "Illustrator" => dictionary! { "Private" => Object::string_literal("SEGREDO do editor") } });
        pagina.get_mut(b"Resources").unwrap().as_dict_mut().unwrap()
            .set("Properties", dictionary! { "MC0" => dictionary! { "ActualText" => Object::string_literal("SEGREDO alternativo") } });
        pdf.documento.get_dictionary_mut(id).unwrap().get_mut(b"Resources").unwrap().as_dict_mut().unwrap().set("XObject", dictionary! { "Fm9" => forma });
        pdf.tarjar(&[(1, [60.0, 690.0, 200.0, 720.0])], "", &|_, _| None).unwrap();
        assert!(!pdf.documento.objects.values().any(tem), "o segredo ficou no arquivo");
        assert!(pdf.lista_anotacoes(id).is_empty());
    }

    #[test]
    fn busca_acha_cpf_e_nome_dentro_de_grupo() {
        let mut pdf = pdf_com("q /Fx Do Q");
        let id = pdf.id_pagina(1).unwrap();
        let fonte = pdf.documento.get_dictionary(id).unwrap().get(b"Resources").unwrap().as_dict().unwrap().get(b"Font").unwrap().clone();
        let dentro = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 50.into(), 50.into()],
            "Resources" => dictionary! { "Font" => fonte.clone() } }, b"BT /F1 9 Tf 0 0 Td (Maria Souza) Tj ET".to_vec()));
        let grupo = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![60.into(), 690.into(), 200.into(), 720.into()],
            "Resources" => dictionary! { "Font" => fonte, "XObject" => dictionary! { "In" => dentro } } },
            b"BT /F1 9 Tf 60 700 Td (CPF 123.456) Tj (.789-09) Tj ET /In Do".to_vec()));
        pdf.documento.get_dictionary_mut(id).unwrap().get_mut(b"Resources").unwrap().as_dict_mut().unwrap().set("XObject", dictionary! { "Fx" => grupo });
        let (achados, ilegiveis) = pdf.achar_para_tarja("maria souza", &[Padrao::Cpf]);
        assert!(ilegiveis.is_empty());
        let textos: Vec<&str> = achados.iter().map(|a| a.texto.as_str()).collect();
        assert_eq!(textos, ["123.456.789-09", "Maria Souza"], "{achados:?}");
        assert_eq!(achados[0].caixa, [60.0, 690.0, 200.0, 720.0]);
    }

    #[test]
    fn tarja_tira_grupo_e_anotacao_com_caixa_por_referencia() {
        let mut pdf = pdf_com("q /Fx Do Q");
        let id = pdf.id_pagina(1).unwrap();
        let doc = &mut pdf.documento;
        // `/BBox 9 0 R` e `/Rect 20 0 R`: os leitores resolvem e desenham; a tarja tem de tirar também.
        let caixa = doc.add_object(vec![60.into(), 690.into(), 200.into(), 720.into()]);
        let grupo = doc.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => caixa }, b"% SEGREDO no grupo\n".to_vec()));
        let rect = doc.add_object(vec![70.into(), 695.into(), 90.into(), 715.into()]);
        let nota = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "FreeText", "Rect" => rect, "Contents" => Object::string_literal("SEGREDO na nota") });
        let pagina = doc.get_dictionary_mut(id).unwrap();
        pagina.set("Annots", vec![Object::Reference(nota)]);
        pagina.get_mut(b"Resources").unwrap().as_dict_mut().unwrap().set("XObject", dictionary! { "Fx" => grupo });
        pdf.tarjar(&[(1, [60.0, 690.0, 200.0, 720.0])], "", &|_, _| None).unwrap();
        assert!(!pdf.documento.objects.values().any(tem), "o segredo ficou no arquivo");
    }

    #[test]
    fn limpar_metadados_tira_tambem_o_xmp_das_imagens_e_paginas() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (oi) Tj ET");
        let xmp = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "Metadata", "Subtype" => "XML" }, b"<dc:creator>Ana</dc:creator>".to_vec()));
        let id = pdf.id_pagina(1).unwrap();
        pdf.documento.get_dictionary_mut(id).unwrap().set("Metadata", xmp);
        for o in pdf.documento.objects.values_mut() {
            if let Object::Stream(st) = o { if st.dict.get(b"Subtype").is_ok_and(|s| s.as_name().is_ok_and(|n| n == b"Image")) { st.dict.set("Metadata", xmp); } }
        }
        pdf.limpar_metadados();
        let sobrou = pdf.documento.objects.values().any(|o| match o {
            Object::Dictionary(d) => d.has(b"Metadata"),
            Object::Stream(st) => st.dict.has(b"Metadata"),
            _ => false,
        });
        assert!(!sobrou, "XMP de página ou imagem ficou");
    }

    #[test]
    fn tarja_acha_texto_fora_de_bt_e_recusa_pagina_que_nao_le() {
        let mut pdf = pdf_com("q 1 0 0 1 72 700 cm /F1 12 Tf (123.456.789-09) Tj Q");
        let achados = pdf.achar_para_tarja("", &[Padrao::Cpf]).0;
        assert_eq!(achados.len(), 1);
        pdf.tarjar(&[(1, achados[0].caixa)], "", &|_, _| None).unwrap();
        assert!(!crate::objetos::testes::no_arquivo(&pdf.serializar().unwrap(), b"456"));
        // Um "]" solto no meio: sem a leitura estrita o resto da página sumia ao regravar.
        let mut torto = pdf_com("BT /F1 12 Tf 72 700 Td (A) Tj ET ] BT /F1 12 Tf 72 680 Td (123.456.789-09) Tj ET");
        let (achados, ilegiveis) = torto.achar_para_tarja("", &[Padrao::Cpf]);
        assert!(achados.is_empty() && ilegiveis == [1]);
        assert!(torto.tarjar(&[(1, [0.0, 0.0, 600.0, 800.0])], "", &|_, _| None).is_err());
        assert!(torto.editar_texto(1, 0, "B").is_err());
    }

    #[test]
    fn tarjar_titulos_tira_o_texto_do_marcador() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (oi) Tj ET");
        let m = pdf.documento.add_object(dictionary! { "Title" => lopdf::text_string("Contrato – CPF 123.456.789-09") });
        assert_eq!(pdf.tarjar_titulos(&["123.456.789-09".into()]), 1);
        let t = lopdf::decode_text_string(pdf.documento.get_dictionary(m).unwrap().get(b"Title").unwrap()).unwrap();
        assert!(t.starts_with("Contrato – CPF █") && !t.contains("123"), "{t}");
        // Só no XMP (sem /Title no Info): o XMP sai.
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (oi) Tj ET");
        let xmp = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "Metadata" }, b"<dc:title>Contrato 123.456.789-09</dc:title>".to_vec()));
        pdf.documento.catalog_mut().unwrap().set("Metadata", xmp);
        assert_eq!(pdf.tarjar_titulos(&["123.456.789-09".into()]), 1);
        assert!(!pdf.documento.catalog().unwrap().has(b"Metadata"));
        // Info inteiro e o autor dos comentários, sem diferenciar maiúsculas.
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (oi) Tj ET");
        let info = pdf.documento.add_object(dictionary! { "Author" => lopdf::text_string("Joao Silva"), "Cliente" => lopdf::text_string("JOAO SILVA ltda") });
        pdf.documento.trailer.set("Info", info);
        let nota = pdf.documento.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Text", "Rect" => vec![0.into(); 4], "T" => lopdf::text_string("joão? não: joao silva") });
        assert_eq!(pdf.tarjar_titulos(&["Joao Silva".into()]), 3);
        let ler = |id, k: &[u8]| lopdf::decode_text_string(pdf.documento.get_dictionary(id).unwrap().get(k).unwrap()).unwrap();
        assert_eq!(ler(info, b"Author"), "██████████");
        assert_eq!(ler(info, b"Cliente"), "██████████ ltda");
        assert_eq!(ler(nota, b"T"), "joão? não: ██████████");
    }

    #[test]
    fn tarjar_titulos_tira_o_texto_do_nome_dos_campos() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (texto) Tj ET");
        for (y, nome) in [(400.0, "CPF de João"), (300.0, "CPF de ████"), (200.0, "Fica")] {
            pdf.criar_campo(1, [100.0, y, 250.0, y + 20.0], &crate::CampoNovo::Texto, nome).unwrap();
        }
        let id = pdf.documento.objects.iter().find(|(_, o)| o.as_dict().is_ok_and(|d| d.get(b"T").ok().and_then(|t| lopdf::decode_text_string(t).ok()).as_deref() == Some("Fica"))).map(|(id, _)| *id).unwrap();
        pdf.documento.get_dictionary_mut(id).unwrap().set("TU", lopdf::text_string("Assinatura de João"));
        assert!(pdf.tarjar_titulos(&["João".into()]) >= 2);
        let mut nomes: Vec<String> = pdf.campos().into_iter().map(|c| c.nome).collect();
        nomes.sort();
        assert_eq!(nomes, ["CPF de ████", "CPF de ████ 2", "Fica"]);
        let tu = pdf.documento.get_dictionary(id).unwrap().get(b"TU").ok().and_then(|t| lopdf::decode_text_string(t).ok()).unwrap();
        assert!(!tu.contains("João"), "{tu}");
    }

    #[test]
    fn tarjar_titulos_tira_o_texto_dos_rotulos_e_destinos() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (oi) Tj ET");
        let pg = pdf.id_pagina(1).unwrap();
        pdf.numerar_logico(1, 1, crate::EstiloRotulo::Decimal, "Joao Silva-", 1).unwrap();
        let destino = || Object::Array(vec![Object::Reference(pg), "Fit".into()]);
        pdf.documento.catalog_mut().unwrap().set("Dests", dictionary! { "Laudo de Joao Silva" => destino(), "outro" => destino() });
        let link = pdf.documento.add_object(dictionary! { "Subtype" => "Link", "Dest" => Object::Name(b"Laudo de Joao Silva".to_vec()) });
        let acao = pdf.documento.add_object(dictionary! { "A" => dictionary! { "S" => "GoTo", "D" => Object::string_literal("Laudo de Joao Silva") } });
        let fora = pdf.documento.add_object(dictionary! { "A" => dictionary! { "S" => "GoToR", "D" => Object::string_literal("Laudo de Joao Silva") } });
        let outro = pdf.documento.add_object(dictionary! { "Subtype" => "Link", "Dest" => Object::Name(b"outro".to_vec()) });
        assert_eq!(pdf.tarjar_titulos(&["joão silva".into(), "Joao Silva".into()]), 2);
        assert_eq!(pdf.rotulos_paginas(), ["██████████-1"]);
        let nomes: Vec<String> = pdf.destinos_nomeados().into_iter().map(|d| d.nome).collect();
        assert_eq!(nomes, ["outro", "Laudo de ██████████"]);
        let novo = |o: &Object| crate::navegacao::nome_legivel(o.as_str().unwrap());
        assert_eq!(novo(pdf.documento.get_dictionary(link).unwrap().get(b"Dest").unwrap()), "Laudo de ██████████");
        let d = |id| pdf.documento.get_dictionary(id).unwrap().get(b"A").unwrap().as_dict().unwrap().get(b"D").unwrap().clone();
        assert_eq!(novo(&d(acao)), "Laudo de ██████████");
        assert_eq!(novo(&d(fora)), "Laudo de Joao Silva", "o GoToR é de outro arquivo");
        // O /Dests do catálogo foi para a árvore (por texto): o link escrito com nome PDF vira texto e continua achando.
        assert_eq!(pdf.documento.get_dictionary(outro).unwrap().get(b"Dest").unwrap(), &Object::String(b"outro".to_vec(), lopdf::StringFormat::Hexadecimal));
        assert!(DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).is_ok());
    }

    #[test]
    fn tarja_acha_texto_com_fonte_do_gs_sem_tf() {
        let mut pdf = pdf_com("BT /GF gs 72 700 Td (CPF 123.456.789-09) Tj ET");
        let achados = pdf.achar_para_tarja("", &[Padrao::Cpf]).0;
        assert_eq!(achados.len(), 1);
        pdf.tarjar(&[(1, achados[0].caixa)], "", &|_, _| None).unwrap();
        assert!(!pdf.texto_pagina(1).unwrap().contains("123"));
    }

    #[test]
    fn tarja_apaga_so_as_letras_debaixo() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (CPF 123.456.789-09 fim) Tj ET");
        let achados = pdf.achar_para_tarja("", &[Padrao::Cpf]).0;
        assert_eq!(achados.len(), 1);
        assert_eq!(achados[0].texto, "123.456.789-09");
        pdf.tarjar(&[(1, achados[0].caixa)], "", &|_, _| None).unwrap();
        let texto = pdf.texto_pagina(1).unwrap();
        assert!(!texto.contains("123"), "{texto}");
        assert!(texto.contains("CPF") && texto.contains("fim"), "{texto}");
        // A posição de "fim" não muda: o recuo ocupa o lugar das letras.
        let fim = |p: &DocumentoPdf| p.objetos(1).unwrap()[0].caixa[2];
        assert!((fim(&pdf) - fim(&pdf_com("BT /F1 12 Tf 72 700 Td (CPF 123.456.789-09 fim) Tj ET"))).abs() < 0.5);
        // As 14 letras apagadas viram um avanço só (um número por letra contaria as letras).
        let id = pdf.id_pagina(1).unwrap();
        let ops = pdf.documento.get_and_decode_page_content(id).unwrap().operations;
        let tj = ops.iter().find(|o| o.operator == "TJ").unwrap();
        let numeros = tj.operands[0].as_array().unwrap().iter().filter(|o| o.as_float().is_ok()).count();
        assert_eq!(numeros, 1, "{:?}", tj.operands);
    }

    #[test]
    fn tarja_a_mao_acha_as_letras_da_helvetica_sem_widths() {
        // 20 "M" (833) + espaço (278) em Helvetica 12: SECRET desenhado de x≈275,3 a ≈323,9 (a 500/1000 ficaria em 198–234).
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (MMMMMMMMMMMMMMMMMMMM SECRET) Tj ET");
        pdf.tarjar(&[(1, [276.0, 690.0, 323.0, 712.0])], "", &|_, _| None).unwrap();
        let texto = pdf.texto_pagina(1).unwrap();
        assert!(!texto.contains("SECRET") && !texto.contains("ECRE"), "{texto}");
        assert!(texto.contains("MMMM"), "{texto}");
    }

    #[test]
    fn caixa_do_trecho_selecionado_segue_a_largura_das_letras() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (iiiiiiiiii MMMM) Tj ET");
        let linha = pdf.objetos(1).unwrap()[0].caixa;
        // A seleção dá largura igual às 15 letras: "MMMM" começaria em 11/15 da linha.
        let k = (linha[2] - linha[0]) / 15.0;
        let aproximada = [linha[0] + 11.0 * k, linha[1], linha[2], linha[3]];
        let certa = pdf.caixas_dos_trechos(1, &[(aproximada, "MMMM".into())])[0].unwrap();
        assert!(certa[0] < aproximada[0], "{certa:?} {aproximada:?}");
        pdf.tarjar(&[(1, certa)], "", &|_, _| None).unwrap();
        let texto = pdf.texto_pagina(1).unwrap();
        assert!(!texto.contains('M') && texto.contains("iiii"), "{texto}");
    }

    #[test]
    fn tarja_tira_letra_coberta_pela_metade() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (CPF 123.456.789-09) Tj ET");
        let nove = pdf.achar_para_tarja("09", &[]).0[0].caixa;
        // Cobre o "0" e só 45% do "9": o 9 fica meio escondido no preto, então sai do arquivo.
        let meio = nove[0] + (nove[2] - nove[0]) * (0.5 + 0.45 * 0.5);
        pdf.tarjar(&[(1, [nove[0], nove[1], meio, nove[3]])], "", &|_, _| None).unwrap();
        let texto = pdf.texto_pagina(1).unwrap();
        assert!(!texto.ends_with('9'), "o 9 meio coberto continuou copiável: {texto}");
        assert!(texto.contains("123.456.78"), "o resto fica: {texto}");
    }
}
