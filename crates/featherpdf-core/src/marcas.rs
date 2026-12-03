//! Marca d'água de texto e cabeçalho/rodapé com campos ({pagina}, {total},
//! {data}, {arquivo}). Tudo vira conteúdo da página (como a numeração), em
//! Helvetica, num fluxo no fim do conteúdo com o que existia embrulhado em q…Q.

use lopdf::{dictionary, Object, ObjectId};

use crate::anotacoes::hexa;
use crate::inserir::cor;
use crate::DocumentoPdf;
use feather_draw::{largura_texto, FontePdf};

#[derive(Debug, Clone, PartialEq)]
pub struct MarcaDagua {
    pub texto: String,
    pub tamanho: f32,
    pub cor: [f32; 3],
    /// 0 (invisível) a 1 (opaca).
    pub opacidade: f32,
    /// Graus no sentido anti-horário; 45 é a diagonal clássica.
    pub angulo: f32,
    /// Páginas que recebem a marca; vazio = todas.
    pub paginas: Vec<u32>,
    /// Numa camada própria ("Marca d'água"), que o leitor pode esconder.
    pub em_camada: bool,
    /// Por baixo do conteúdo (o texto fica por cima); numa página escaneada inteira o scan a cobre.
    pub atras: bool,
}

/// Cabeçalho e rodapé: esquerda, centro e direita de cada um. Os campos são
/// trocados página a página (`{pagina}`, `{total}`, `{data}`, `{arquivo}`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CabecalhoRodape {
    pub cabecalho: [String; 3],
    pub rodape: [String; 3],
    pub tamanho: f32,
    /// Distância da borda, em pontos.
    pub margem: f32,
    pub cor: [f32; 3],
    /// Páginas que recebem; vazio = todas.
    pub paginas: Vec<u32>,
    /// Nome do arquivo e data já prontos (o core não lê o relógio da pessoa).
    pub arquivo: String,
    pub data: String,
}

/// Troca os campos do texto pelos valores da página.
pub fn expandir_campos(texto: &str, pagina: u32, total: u32, data: &str, arquivo: &str) -> String {
    texto.replace("{pagina}", &pagina.to_string()).replace("{total}", &total.to_string())
        .replace("{data}", data).replace("{arquivo}", arquivo)
}

impl DocumentoPdf {
    /// Ids das páginas pedidas (vazio = todas), recusando número fora do documento.
    fn escolhidas(&mut self, paginas: &[u32]) -> Result<Vec<(u32, lopdf::ObjectId)>, String> {
        let ids = self.achatar()?;
        let total = ids.len() as u32;
        if let Some(p) = paginas.iter().find(|&&p| p == 0 || p > total) { return Err(format!("Página {p} inexistente.")); }
        Ok(ids.into_iter().enumerate().map(|(i, id)| (i as u32 + 1, id))
            .filter(|(n, _)| paginas.is_empty() || paginas.contains(n)).collect())
    }

    /// Escreve a marca d'água centrada em cada página, girada e translúcida, por cima do conteúdo.
    /// shortcut: o ângulo é na página sem giro; numa página com /Rotate a marca sai girada junto.
    pub fn marca_dagua(&mut self, m: &MarcaDagua) -> Result<u32, String> {
        let texto = m.texto.trim();
        if texto.is_empty() { return Err("Escreva o texto da marca d'água.".into()); }
        if !(4.0..=400.0).contains(&m.tamanho) { return Err("Tamanho da letra entre 4 e 400 pt.".into()); }
        let paginas = self.escolhidas(&m.paginas)?;
        // Aplicar de novo atualiza: a marca de texto anterior dessas páginas sai (a de imagem fica).
        self.tirar_nossos(&m.paginas, marca_de_texto)?;
        self.soltar_recursos_nossos(&m.paginas)?;
        let fonte = self.documento.add_object(Self::fonte_helvetica(true));
        let estado = self.documento.add_object(dictionary! {
            "Type" => "ExtGState", "ca" => m.opacidade.clamp(0.0, 1.0), "CA" => m.opacidade.clamp(0.0, 1.0),
        });
        // Nome único por aplicação: duas marcas na mesma página não ficam com a mesma opacidade.
        let ng = format!("FPmdG{}", estado.0);
        let largura = largura_texto(texto, FontePdf::Negrito, m.tamanho);
        let (s, c) = m.angulo.to_radians().sin_cos();
        // Aplicar de novo usa a mesma camada: uma segunda ficaria órfã na lista quando a marca saísse.
        let existente = self.camadas().into_iter().find(|c| c.nome == "Marca d'água").map(|c| c.id);
        let camada = match (m.em_camada, existente) { (false, _) => None, (true, Some(id)) => Some(id), (true, None) => Some(self.criar_camada("Marca d'água")?) };
        let (bdc, emc) = if camada.is_some() { ("/OC /FPmdC BDC ", " EMC") } else { ("", "") };
        let abre = self.fluxo("q\n".into());
        for &(_, id) in &paginas {
            let (x0, y0, x1, y1) = self.caixa(id);
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let desenho = format!(
                "{bdc}q /{ng} gs BT /FPmdF {t} Tf {} rg {c:.4} {s:.4} {:.4} {c:.4} {cx:.2} {cy:.2} Tm {:.2} {:.2} Td {} Tj ET Q{emc}\n",
                cor(m.cor), -s, -largura / 2.0, -m.tamanho * 0.35, hexa(texto), t = m.tamanho);
            if m.atras {
                let f = self.fluxo(format!("%FPmdAtras\n{desenho}"));
                self.por_recurso(id, "ExtGState", &ng, estado)?;
                self.antepor(id, f)?;
            } else {
                let fecha = self.fluxo(format!("Q\n%FPmdTxt\n{desenho}"));
                self.envolver(id, abre, fecha)?;
                self.por_recurso(id, "ExtGState", &ng, estado)?;
            }
            self.por_recurso(id, "Font", "FPmdF", fonte)?;
            if let Some(c) = camada { self.por_recurso(id, "Properties", "FPmdC", c)?; }
        }
        self.modificado = true;
        Ok(paginas.len() as u32)
    }

    /// Marca d'água de imagem (um logotipo): centrada e em pé como a página aparece, com `largura` como fração
    /// da largura da página (0,1 a 1), translúcida, por cima ou `atras` do conteúdo. Devolve quantas páginas.
    pub fn marca_imagem(&mut self, imagem: &crate::ImagemNova, l: u32, a: u32, largura: f32, opacidade: f32, atras: bool, paginas: &[u32]) -> Result<u32, String> {
        if l == 0 || a == 0 { return Err("Imagem vazia.".into()); }
        if !(0.05..=1.0).contains(&largura) { return Err("Largura da imagem entre 5% e 100% da página.".into()); }
        let escolhidas = self.escolhidas(paginas)?;
        let img = self.objeto_imagem(imagem.clone())?;
        // Aplicar de novo atualiza: a marca de imagem anterior dessas páginas sai (a de texto fica).
        self.tirar_nossos(paginas, marca_de_imagem)?;
        self.soltar_recursos_nossos(paginas)?;
        let estado = self.documento.add_object(dictionary! {
            "Type" => "ExtGState", "ca" => opacidade.clamp(0.0, 1.0), "CA" => opacidade.clamp(0.0, 1.0),
        });
        let abre = self.fluxo("q\n".into());
        for &(n, id) in &escolhidas {
            let (pagina, giro) = self.geometria(n)?;
            // Na página em pé (u para a direita, v para cima), levada à do PDF pela matriz do giro.
            let (m, lp, ap) = crate::inserir::em_pe(pagina, giro);
            let (w, h) = { let w = lp * largura; let h = w * a as f32 / l as f32; if h > ap { (ap * l as f32 / a as f32, ap) } else { (w, h) } };
            let (u0, v0) = ((lp - w) / 2.0, (ap - h) / 2.0);
            let ponto = |u: f32, v: f32| (m[0] * u + m[2] * v + m[4], m[1] * u + m[3] * v + m[5]);
            let ((ax, ay), (bx, by)) = (ponto(u0, v0), ponto(u0 + w, v0 + h));
            let (mi, li, ai) = crate::inserir::em_pe([ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)], giro);
            // Nomes únicos por aplicação: duas marcas de imagem na página não trocam de imagem nem de opacidade.
            let (ni, ng) = (format!("FPmiI{}", img.0), format!("FPmiG{}", estado.0));
            let desenho = format!("q /{ng} gs {} {li:.3} 0 0 {ai:.3} 0 0 cm /{ni} Do Q\n", crate::inserir::cm(mi));
            if atras {
                let f = self.fluxo(format!("%FPmdImg\n{desenho}"));
                self.antepor(id, f)?;
            } else {
                let fecha = self.fluxo(format!("Q\n%FPmdImg\n{desenho}"));
                self.envolver(id, abre, fecha)?;
            }
            self.por_recurso(id, "XObject", &ni, img)?;
            self.por_recurso(id, "ExtGState", &ng, estado)?;
        }
        self.modificado = true;
        Ok(escolhidas.len() as u32)
    }

    /// Escreve cabeçalho e rodapé nas páginas escolhidas; devolve quantas receberam.
    /// shortcut: posição na página sem giro, como a numeração.
    pub fn cabecalho_rodape(&mut self, op: &CabecalhoRodape) -> Result<u32, String> {
        if op.cabecalho.iter().chain(&op.rodape).all(|t| t.trim().is_empty()) {
            return Err("Escreva o texto de pelo menos um lugar do cabeçalho ou do rodapé.".into());
        }
        if !(4.0..=72.0).contains(&op.tamanho) { return Err("Tamanho da letra entre 4 e 72 pt.".into()); }
        let total = self.total_paginas();
        let paginas = self.escolhidas(&op.paginas)?;
        // Aplicar de novo troca o anterior em vez de escrever por cima.
        self.tirar_cabecalho_rodape(&op.paginas)?;
        let fonte = self.documento.add_object(Self::fonte_helvetica(false));
        let abre = self.fluxo("q\n".into());
        for &(n, id) in &paginas {
            let (x0, y0, x1, y1) = self.caixa(id);
            let mut conteudo = format!("Q\nq BT /FPcrF {} Tf {} rg\n", op.tamanho, cor(op.cor));
            for (textos, y) in [(&op.cabecalho, y1 - op.margem - op.tamanho * 0.75), (&op.rodape, y0 + op.margem)] {
                for (lado, t) in textos.iter().enumerate() {
                    let t = expandir_campos(t.trim(), n, total, &op.data, &op.arquivo);
                    if t.is_empty() { continue; }
                    let l = largura_texto(&t, FontePdf::Helvetica, op.tamanho);
                    let x = match lado { 0 => x0 + op.margem, 1 => (x0 + x1 - l) / 2.0, _ => x1 - op.margem - l };
                    conteudo += &format!("1 0 0 1 {x:.2} {y:.2} Tm {} Tj\n", hexa(&t));
                }
            }
            conteudo += "ET Q\n";
            let fecha = self.fluxo(conteudo);
            // O modelo (com os campos, antes de trocar) fica no fluxo: reabrir o painel mostra o texto de volta.
            let textos = |t: &[String; 3]| t.iter().map(|x| lopdf::text_string(x)).collect::<Vec<_>>();
            if let Ok(f) = self.documento.get_object_mut(fecha).and_then(lopdf::Object::as_stream_mut) {
                f.dict.set("FPModelo", dictionary! {
                    "Cabecalho" => textos(&op.cabecalho), "Rodape" => textos(&op.rodape),
                    "Tamanho" => op.tamanho, "Cor" => op.cor.iter().map(|&c| lopdf::Object::Real(c)).collect::<Vec<_>>(),
                });
            }
            self.envolver(id, abre, fecha)?;
            self.por_recurso(id, "Font", "FPcrF", fonte)?;
        }
        self.modificado = true;
        Ok(paginas.len() as u32)
    }
}

impl DocumentoPdf {
    /// O cabeçalho e rodapé que o FeatherPDF escreveu, com os campos ({pagina}…) como foram
    /// digitados, e as páginas que o têm (vazio = todas). `None` quando não há.
    pub fn cabecalho_rodape_atual(&self) -> Option<CabecalhoRodape> {
        let doc = &self.documento;
        let mut modelo: Option<CabecalhoRodape> = None;
        let mut paginas = Vec::new();
        let total = self.total_paginas();
        for (id, n) in self.ids_paginas().into_iter().zip(1u32..) {
            let partes = match doc.get_dictionary(id).ok().and_then(|d| d.get(b"Contents").ok()) {
                Some(lopdf::Object::Array(v)) => v.clone(),
                Some(lopdf::Object::Reference(r)) => match doc.get_object(*r) { Ok(lopdf::Object::Array(v)) => v.clone(), _ => continue },
                _ => continue,
            };
            let achado = partes.iter().rev().filter_map(|o| o.as_reference().ok()).filter_map(|r| doc.get_object(r).ok()?.as_stream().ok())
                .find_map(|s| s.dict.get(b"FPModelo").ok()?.as_dict().ok().cloned());
            let Some(m) = achado else { continue };
            paginas.push(n);
            if modelo.is_some() { continue; }
            let textos = |k: &[u8]| -> [String; 3] {
                let v: Vec<String> = m.get(k).and_then(lopdf::Object::as_array).map(|a| a.iter().map(|t| lopdf::decode_text_string(t).unwrap_or_default()).collect()).unwrap_or_default();
                [0usize, 1, 2].map(|i| v.get(i).cloned().unwrap_or_default())
            };
            let cor: Vec<f32> = m.get(b"Cor").and_then(lopdf::Object::as_array).map(|a| a.iter().filter_map(|c| c.as_float().ok()).collect()).unwrap_or_default();
            modelo = Some(CabecalhoRodape {
                cabecalho: textos(b"Cabecalho"), rodape: textos(b"Rodape"),
                tamanho: m.get(b"Tamanho").and_then(lopdf::Object::as_float).unwrap_or(9.0),
                cor: if let [r, g, b] = cor[..] { [r, g, b] } else { [0.0; 3] },
                ..Default::default()
            });
        }
        let mut m = modelo?;
        if paginas.len() as u32 != total { m.paginas = paginas; }
        Some(m)
    }

    /// Tira o cabeçalho e rodapé que o FeatherPDF escreveu (o fluxo com /FPcrF e um "q" de
    /// abertura) das páginas pedidas (vazio = todas); devolve quantas tinham.
    pub fn tirar_cabecalho_rodape(&mut self, paginas: &[u32]) -> Result<u32, String> {
        self.tirar_nossos(paginas, |t| t.starts_with(b"Q\nq BT /FPcrF ").then_some(true))
    }

    /// Pinta o fundo das páginas pedidas (vazio = todas) com `cor`, por baixo de todo o conteúdo; aplicar
    /// de novo troca a cor. Um scan de página inteira cobre o fundo (ele fica atrás). Devolve quantas.
    pub fn fundo(&mut self, cor: [f32; 3], paginas: &[u32]) -> Result<u32, String> {
        self.tirar_fundo(paginas)?;
        let escolhidas = self.escolhidas(paginas)?;
        for &(_, id) in &escolhidas {
            let (x0, y0, x1, y1) = self.caixa(id);
            let f = self.fluxo(format!("%FPfundo\nq {} rg {x0:.2} {y0:.2} {:.2} {:.2} re f Q\n", self::cor(cor), x1 - x0, y1 - y0));
            self.antepor(id, f)?;
        }
        self.modificado = true;
        Ok(escolhidas.len() as u32)
    }

    /// Põe o fluxo `f` antes do conteúdo da página, mas depois do fundo do FeatherPDF (senão o fundo o cobria).
    fn antepor(&mut self, id: ObjectId, f: ObjectId) -> Result<(), String> {
        let atual = self.documento.get_dictionary(id).map_err(|e| e.to_string())?.get(b"Contents").ok().cloned();
        let mut partes = match atual {
            Some(Object::Array(v)) => v,
            Some(Object::Reference(r)) => match self.documento.get_object(r) {
                Ok(Object::Array(v)) => v.clone(),
                _ => vec![Object::Reference(r)],
            },
            _ => Vec::new(),
        };
        let doc = &self.documento;
        // Depois do último fundo, esteja onde estiver (um "q" de abertura de outra marca pode vir antes).
        let lugar = partes.iter().rposition(|o| crate::objetos::texto_do_fluxo(doc, o).starts_with(b"%FPfundo\n")).map_or(0, |i| i + 1);
        partes.insert(lugar, Object::Reference(f));
        self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Contents", partes);
        Ok(())
    }

    /// Tira o fundo que o FeatherPDF pintou (o fluxo que começa com `%FPfundo`); devolve quantas páginas tinham.
    pub fn tirar_fundo(&mut self, paginas: &[u32]) -> Result<u32, String> {
        self.tirar_nossos(paginas, |t| t.starts_with(b"%FPfundo\n").then_some(false))
    }

    /// Tira a marca d'água que o FeatherPDF escreveu (o fluxo com /FPmdF e o "q" de abertura) das
    /// páginas pedidas (vazio = todas) e a camada "Marca d'água" dela; devolve quantas páginas tinham.
    pub fn tirar_marca_dagua(&mut self, paginas: &[u32]) -> Result<u32, String> {
        let camadas: Vec<ObjectId> = self.escolhidas(paginas)?.into_iter().filter_map(|(_, id)| {
            let (direto, _) = crate::objetos::recursos_da_pagina(&self.documento, id).ok()?;
            let props = direto?.get(b"Properties").ok().and_then(|p| self.documento.dereference(p).ok()).and_then(|(_, p)| p.as_dict().ok())?;
            props.get(b"FPmdC").ok()?.as_reference().ok()
        }).collect();
        // Uma passada só: a página com marca de texto e de imagem conta uma vez.
        let n = self.tirar_nossos(paginas, |t| marca_de_texto(t).or_else(|| marca_de_imagem(t)))?;
        self.soltar_recursos_nossos(paginas)?;
        // A camada sai da lista só quando a marca sai de todas as páginas (senão as outras ainda a usam).
        let soltas: std::collections::HashSet<ObjectId> = camadas.into_iter().collect();
        if n > 0 && paginas.is_empty() && !soltas.is_empty() {
            let fora = |v: &mut Vec<Object>| v.retain(|o| o.as_reference().map_or(true, |r| !soltas.contains(&r)));
            self.mudar_camadas(|props, d| {
                if let Ok(Object::Array(v)) = props.get_mut(b"OCGs") { fora(v); }
                for k in [&b"Order"[..], b"ON", b"OFF"] { if let Ok(Object::Array(v)) = d.get_mut(k) { fora(v); } }
            })?;
        }
        Ok(n)
    }

    /// Tira das páginas os fluxos que `nosso` reconhece (`Some(true)`: com um "q\n" de abertura a tirar
    /// junto; `Some(false)`: sem); devolve quantas páginas tinham algum.
    pub(crate) fn tirar_nossos(&mut self, paginas: &[u32], nosso: impl Fn(&[u8]) -> Option<bool>) -> Result<u32, String> {
        let texto = crate::objetos::texto_do_fluxo;
        let mut n = 0;
        for (_, id) in self.escolhidas(paginas)? {
            let doc = &self.documento;
            let partes = match doc.get_dictionary(id).ok().and_then(|d| d.get(b"Contents").ok()) {
                Some(lopdf::Object::Array(v)) => v.clone(),
                Some(lopdf::Object::Reference(r)) => match doc.get_object(*r) { Ok(lopdf::Object::Array(v)) => v.clone(), _ => continue },
                _ => continue,
            };
            let achados: Vec<Option<bool>> = partes.iter().map(|o| nosso(&texto(doc, o))).collect();
            if achados.iter().all(Option::is_none) { continue; }
            // Os "q" de abertura são todos iguais: tirar tantos quantos fechos saem mantém o q/Q par.
            let mut aberturas = achados.iter().filter(|a| **a == Some(true)).count();
            let novas: Vec<lopdf::Object> = partes.into_iter().filter(|o| {
                let t = texto(doc, o);
                if nosso(&t).is_some() { return false; }
                if aberturas > 0 && t == b"q\n" { aberturas -= 1; return false; }
                true
            }).collect();
            self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Contents", novas);
            n += 1;
        }
        if n > 0 { self.modificado = true; }
        Ok(n)
    }
}

/// Lê "1-3, 5" como a lista de páginas; vazio = todas (lista vazia).
pub fn paginas_do_texto(texto: &str, total: u32) -> Result<Vec<u32>, String> {
    if texto.trim().is_empty() { return Ok(Vec::new()); }
    Ok(crate::ler_intervalos(texto, total)?.into_iter().flat_map(|(a, b)| a..=b).collect())
}

impl DocumentoPdf {
    /// Tira dos recursos próprios das páginas (os que `por_recurso` grava direto na página) os nomes das
    /// nossas marcas que o conteúdo não usa mais: sem isto, a imagem de uma marca trocada ou tirada
    /// continuava no arquivo (extraível) e ele crescia a cada aplicação.
    fn soltar_recursos_nossos(&mut self, paginas: &[u32]) -> Result<(), String> {
        for (_, id) in self.escolhidas(paginas)? {
            let conteudo: Vec<u8> = self.documento.get_page_contents(id).iter()
                .flat_map(|r| crate::objetos::texto_do_fluxo(&self.documento, &Object::Reference(*r))).collect();
            let usado = |nome: &[u8]| conteudo.windows(nome.len() + 1).enumerate().any(|(i, w)| w[0] == b'/' && &w[1..] == nome
                && conteudo.get(i + nome.len() + 1).is_none_or(|c| !c.is_ascii_alphanumeric()));
            let Ok(pagina) = self.documento.get_dictionary_mut(id) else { continue };
            let Ok(Object::Dictionary(recursos)) = pagina.get_mut(b"Resources") else { continue };
            for categoria in [&b"XObject"[..], b"ExtGState"] {
                let Ok(Object::Dictionary(lista)) = recursos.get_mut(categoria) else { continue };
                let soltos: Vec<Vec<u8>> = lista.iter().map(|(k, _)| k.clone())
                    .filter(|k| [&b"FPmiI"[..], b"FPmiG", b"FPmdG"].iter().any(|p| k.starts_with(p)) && !usado(k)).collect();
                for k in soltos { lista.remove(&k); }
            }
        }
        Ok(())
    }
}

/// Fluxo de marca d'água de texto do FeatherPDF (`Some(true)`: por cima, com "q" de abertura; `Some(false)`: atrás).
fn marca_de_texto(t: &[u8]) -> Option<bool> {
    if t.starts_with(b"%FPmdAtras\n") { return Some(false); }
    (t.starts_with(b"Q\n%FPmdTxt\n") || (t.starts_with(b"Q\n") && t.windows(20).any(|w| w == b"/FPmdG gs BT /FPmdF "))).then_some(true)
}

/// Fluxo de marca d'água de imagem do FeatherPDF (como `marca_de_texto`).
fn marca_de_imagem(t: &[u8]) -> Option<bool> {
    if t.starts_with(b"%FPmdImg\n") { Some(false) } else { t.starts_with(b"Q\n%FPmdImg\n").then_some(true) }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::pdf_teste;

    #[test]
    fn campos_sao_trocados() {
        assert_eq!(expandir_campos("{arquivo} · {pagina}/{total} · {data}", 2, 9, "19/10/2026", "a.pdf"), "a.pdf · 2/9 · 19/10/2026");
        assert_eq!(paginas_do_texto("1-2, 4", 5).unwrap(), [1, 2, 4]);
        assert!(paginas_do_texto("", 5).unwrap().is_empty());
        assert!(paginas_do_texto("7", 5).is_err());
    }

    #[test]
    fn fundo_entra_por_baixo_troca_de_cor_e_sai_sem_levar_a_marca() {
        let mut pdf = pdf_teste();
        pdf.inserir_em_branco(2).unwrap();
        let m = MarcaDagua { texto: "COPIA".into(), tamanho: 60.0, cor: [0.5; 3], opacidade: 0.3, angulo: 45.0, paginas: vec![], em_camada: false, atras: false };
        pdf.marca_dagua(&m).unwrap();
        let partes = |pdf: &DocumentoPdf, n: u32| pdf.documento.get_dictionary(pdf.id_pagina(n).unwrap()).unwrap().get(b"Contents").unwrap().as_array().unwrap().clone();
        let antes = partes(&pdf, 1);
        assert_eq!(pdf.fundo([1.0, 0.97, 0.88], &[1]).unwrap(), 1);
        assert_eq!(pdf.fundo([0.9, 0.9, 0.9], &[1]).unwrap(), 1, "aplicar de novo troca a cor");
        let agora = partes(&pdf, 1);
        assert_eq!(agora.len(), antes.len() + 1, "um fundo só");
        let primeiro = pdf.documento.get_object(agora[0].as_reference().unwrap()).unwrap().as_stream().unwrap().content.clone();
        assert!(primeiro.starts_with(b"%FPfundo\nq 0.9") && primeiro.windows(4).any(|w| w == b"re f"), "{}", String::from_utf8_lossy(&primeiro));
        assert!(partes(&pdf, 2).len() == antes.len(), "a página 2 não pediu fundo");
        let pdf2 = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert!(pdf2.texto_pagina(1).unwrap().contains("COPIA"));
        assert_eq!(pdf.tirar_fundo(&[]).unwrap(), 1);
        assert_eq!(partes(&pdf, 1), antes, "a marca d'água e o q de abertura dela ficam");
        assert_eq!(pdf.tirar_fundo(&[]).unwrap(), 0);
        // Marca atrás: vai depois do fundo (por cima dele) e antes do conteúdo; Remover tira as duas formas.
        pdf.fundo([0.9; 3], &[1]).unwrap();
        pdf.marca_dagua(&MarcaDagua { texto: "ATRAS".into(), atras: true, paginas: vec![1], ..m.clone() }).unwrap();
        let p = partes(&pdf, 1);
        let conteudo = |o: &Object| pdf.documento.get_object(o.as_reference().unwrap()).unwrap().as_stream().unwrap().content.clone();
        assert!(conteudo(&p[0]).starts_with(b"%FPfundo") && conteudo(&p[1]).starts_with(b"%FPmdAtras"));
        let relido = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert!(relido.texto_pagina(1).unwrap().contains("ATRAS"));
        assert!(pdf.tirar_marca_dagua(&[]).unwrap() >= 1);
        assert_eq!(partes(&pdf, 1).len(), 2, "só ficam o fundo e o conteúdo original");
        // Imagem: por cima numa página, atrás noutra; Remover tira as duas.
        let logo = crate::ImagemNova::Pixels { largura: 2, altura: 1, rgb: vec![255, 0, 0, 0, 0, 255], alfa: None };
        assert_eq!(pdf.marca_imagem(&logo, 2, 1, 0.5, 0.3, false, &[1]).unwrap(), 1);
        assert_eq!(pdf.marca_imagem(&logo, 2, 1, 0.5, 0.3, true, &[2]).unwrap(), 1);
        assert!(pdf.marca_imagem(&logo, 2, 1, 2.0, 0.3, true, &[2]).is_err());
        let relido = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(relido.total_paginas(), 2);
        assert_eq!(pdf.tirar_marca_dagua(&[]).unwrap(), 2);
        assert_eq!(partes(&pdf, 1).len(), 2);
        // Aplicar de novo atualiza a do mesmo tipo: um texto por vez, e a imagem não sai por causa do texto.
        pdf.marca_dagua(&MarcaDagua { texto: "UM".into(), atras: false, paginas: vec![1], ..m.clone() }).unwrap();
        pdf.marca_imagem(&logo, 2, 1, 0.5, 0.3, false, &[1]).unwrap();
        pdf.marca_dagua(&MarcaDagua { texto: "DOIS".into(), atras: true, paginas: vec![1], ..m.clone() }).unwrap();
        let t = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap().texto_pagina(1).unwrap();
        assert!(t.contains("DOIS") && !t.contains("UM"), "{t}");
        assert_eq!(partes(&pdf, 1).len(), 2 + 2 + 1, "fundo e conteúdo, imagem por cima (q e fecho), texto atrás");
    }

    #[test]
    fn nossos_trechos_sobrevivem_a_editar_objetos_e_a_tarja_os_alcanca() {
        use crate::{Numeracao, PosicaoNumero, FormatoNumero};
        let partes = |pdf: &DocumentoPdf| pdf.documento.get_dictionary(pdf.id_pagina(1).unwrap()).unwrap().get(b"Contents").unwrap().as_array().unwrap().clone();
        let texto = |pdf: &DocumentoPdf, o: &Object| crate::objetos::texto_do_fluxo(&pdf.documento, o);
        // Fundo, depois número de página (abre um "q" na frente), depois marca atrás: a marca fica por cima do fundo.
        let mut pdf = crate::objetos::testes::pdf_com("BT /F1 12 Tf 72 700 Td (Texto do autor) Tj ET");
        pdf.fundo([0.9; 3], &[]).unwrap();
        pdf.numerar(Numeracao { a_partir_de: 1, primeiro: 1, posicao: PosicaoNumero::RodapeCentro, tamanho: 10.0, formato: FormatoNumero::Simples }).unwrap();
        let m = MarcaDagua { texto: "SEGREDO".into(), tamanho: 40.0, cor: [0.5; 3], opacidade: 0.3, angulo: 0.0, paginas: vec![], em_camada: false, atras: true };
        pdf.marca_dagua(&m).unwrap();
        let p = partes(&pdf);
        let fundo = p.iter().position(|o| texto(&pdf, o).starts_with(b"%FPfundo")).unwrap();
        let marca = p.iter().position(|o| texto(&pdf, o).starts_with(b"%FPmdAtras")).unwrap();
        assert!(marca > fundo, "a marca atrás vai depois do fundo");
        let logo = crate::ImagemNova::Pixels { largura: 1, altura: 1, rgb: vec![9, 9, 9], alfa: None };
        pdf.marca_imagem(&logo, 1, 1, 0.3, 0.4, false, &[]).unwrap();
        pdf.numerar_bates("B-", "", 1, 4, PosicaoNumero::RodapeDireita, 9.0).unwrap();
        // Editar um objeto da página: os nossos não aparecem como objetos e continuam separados.
        let objetos = pdf.objetos(1).unwrap();
        assert!(objetos.iter().all(|o| !matches!(&o.tipo, crate::TipoObjeto::Texto { texto, .. } if texto.contains("SEGREDO") || texto.contains("B-0001"))));
        assert!(!objetos.iter().any(|o| matches!(o.tipo, crate::TipoObjeto::Imagem { .. })), "a marca de imagem não é objeto");
        assert!(!objetos.iter().any(|o| matches!(o.tipo, crate::TipoObjeto::Desenho)), "o retângulo do fundo não é objeto");
        let antes = objetos.len();
        pdf.mover_objetos(1, &[0], 5.0, 5.0).unwrap();
        assert_eq!(pdf.objetos(1).unwrap().len(), antes);
        let relido = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let t = relido.texto_pagina(1).unwrap();
        assert!(t.contains("SEGREDO") && t.contains("B-0001"), "{t}");
        let mut tarjado = pdf.clone();
        assert_eq!(pdf.tirar_bates().unwrap(), 1);
        assert_eq!(pdf.tirar_marca_dagua(&[]).unwrap(), 1, "uma página, mesmo com duas marcas");
        assert_eq!(pdf.tirar_fundo(&[]).unwrap(), 1);
        let ops = crate::objetos::conteudo_da_pagina(&pdf.documento, pdf.id_pagina(1).unwrap(), 1 << 20).unwrap().operations;
        assert_eq!(ops.iter().filter(|o| o.operator == "q").count(), ops.iter().filter(|o| o.operator == "Q").count());
        // A tarja vê a página inteira: o texto da marca sob a caixa sai.
        tarjado.tarjar(&[(1, [0.0, 0.0, 2000.0, 2000.0])], "", &|_, _| None).unwrap();
        let t = DocumentoPdf::de_bytes(&tarjado.serializar().unwrap(), None).unwrap().texto_pagina(1).unwrap();
        assert!(!t.contains("SEGREDO"), "{t}");
        // Duas marcas de imagem seguidas: a segunda substitui a primeira.
        let mut pdf = pdf_teste();
        let a = crate::ImagemNova::Pixels { largura: 1, altura: 1, rgb: vec![255, 0, 0], alfa: None };
        let b = crate::ImagemNova::Pixels { largura: 2, altura: 1, rgb: vec![0, 0, 255, 0, 0, 255], alfa: None };
        pdf.marca_imagem(&a, 1, 1, 0.3, 0.5, true, &[]).unwrap();
        pdf.marca_imagem(&b, 2, 1, 0.3, 0.9, false, &[]).unwrap();
        let nomes: Vec<Vec<u8>> = partes(&pdf).iter().map(|o| texto(&pdf, o)).filter(|t| t.windows(5).any(|w| w == b"FPmiI")).collect();
        assert_eq!(nomes.len(), 1, "a segunda imagem atualiza a primeira");
        // A imagem trocada sai dos recursos da página (não fica no arquivo).
        let recursos = pdf.documento.get_dictionary(pdf.id_pagina(1).unwrap()).unwrap().get(b"Resources").unwrap().as_dict().unwrap().clone();
        let xobj = recursos.get(b"XObject").unwrap().as_dict().unwrap();
        assert_eq!(xobj.iter().filter(|(k, _)| k.starts_with(b"FPmiI")).count(), 1);
        pdf.tirar_marca_dagua(&[]).unwrap();
        let recursos = pdf.documento.get_dictionary(pdf.id_pagina(1).unwrap()).unwrap().get(b"Resources").unwrap().as_dict().unwrap().clone();
        assert!(recursos.get(b"XObject").unwrap().as_dict().unwrap().iter().all(|(k, _)| !k.starts_with(b"FPmiI")));
    }

    #[test]
    fn marca_e_cabecalho_viram_texto_da_pagina() {
        let mut pdf = pdf_teste();
        pdf.inserir_em_branco(2).unwrap();
        let m = MarcaDagua { texto: "CONFIDENCIAL".into(), tamanho: 60.0, cor: [0.8, 0.1, 0.1], opacidade: 0.3, angulo: 45.0, paginas: vec![2], em_camada: true, atras: false };
        assert_eq!(pdf.marca_dagua(&m).unwrap(), 1);
        let op = CabecalhoRodape { cabecalho: ["{arquivo}".into(), String::new(), String::new()],
            rodape: [String::new(), "Página {pagina} de {total}".into(), String::new()],
            tamanho: 9.0, margem: 28.0, cor: [0.0; 3], paginas: vec![], arquivo: "relatorio.pdf".into(), data: String::new() };
        assert_eq!(pdf.cabecalho_rodape(&op).unwrap(), 2);
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert!(pdf.texto_pagina(1).unwrap().contains("Página 1 de 2"));
        let t2 = pdf.texto_pagina(2).unwrap();
        assert!(t2.contains("CONFIDENCIAL") && t2.contains("relatorio.pdf"), "{t2}");
        assert!(!pdf.texto_pagina(1).unwrap().contains("CONFIDENCIAL"));
        assert_eq!(pdf.camadas()[0].nome, "Marca d'água");
        assert!(pdf.clone().marca_dagua(&MarcaDagua { texto: " ".into(), ..m.clone() }).is_err());
        // Aplicar de novo não cria outra camada.
        let mut pdf = pdf;
        pdf.marca_dagua(&MarcaDagua { paginas: vec![1], ..m.clone() }).unwrap();
        assert_eq!(pdf.camadas().len(), 1);
        // Tirar: a marca e a camada saem; o cabeçalho fica.
        assert_eq!(pdf.tirar_marca_dagua(&[]).unwrap(), 2, "páginas 1 e 2");
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let t2 = pdf.texto_pagina(2).unwrap();
        assert!(!t2.contains("CONFIDENCIAL") && t2.contains("relatorio.pdf"), "{t2}");
        assert!(pdf.camadas().is_empty(), "{:?}", pdf.camadas());
        assert_eq!(pdf.clone().tirar_marca_dagua(&[]).unwrap(), 0);
    }

    #[test]
    fn cabecalho_aplicado_de_novo_troca_e_sai() {
        let mut pdf = pdf_teste();
        let mut op = CabecalhoRodape { rodape: [String::new(), "Primeiro".into(), String::new()], tamanho: 9.0, margem: 28.0, ..Default::default() };
        pdf.cabecalho_rodape(&op).unwrap();
        op.rodape[1] = "Segundo".into();
        pdf.cabecalho_rodape(&op).unwrap();
        let mut pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let t = pdf.texto_pagina(1).unwrap();
        assert!(t.contains("Segundo") && !t.contains("Primeiro"), "{t}");
        let atual = pdf.cabecalho_rodape_atual().expect("o modelo volta do arquivo");
        assert_eq!((atual.rodape[1].as_str(), atual.tamanho, atual.paginas.len()), ("Segundo", 9.0, 0));
        assert_eq!(pdf.tirar_cabecalho_rodape(&[]).unwrap(), 1);
        assert!(pdf.cabecalho_rodape_atual().is_none());
        assert!(!pdf.texto_pagina(1).unwrap().contains("Segundo"));
        assert_eq!(pdf.tirar_cabecalho_rodape(&[]).unwrap(), 0);
    }
}
