//! Revisão de comentários: respostas (/IRT, como o Acrobat grava a conversa), estado
//! de revisão (/State com /StateModel /Review), "substituir texto" (riscado + Caret
//! agrupados) e a lista de comentários em CSV para o FeatherSheet.

use lopdf::{dictionary, Object, ObjectId, Stream};

use crate::anotacoes::{retangulo, Anotacao, AnotacaoNova, Marcacao};
use crate::DocumentoPdf;

/// Estados de revisão do PDF e o nome em português.
pub const ESTADOS: [(&str, &str); 4] = [("Accepted", "Aceito"), ("Rejected", "Rejeitado"), ("Completed", "Concluído"), ("Cancelled", "Cancelado")];

/// "D:20261019143005Z" ou "D:20261019143005-03'00'" como "19/10/2026 14:30"; o resto fica como veio.
pub fn data_legivel(d: &str) -> String {
    let n: String = d.trim_start_matches("D:").chars().take(12).collect();
    if n.len() < 8 || !n.chars().all(|c| c.is_ascii_digit()) { return d.to_string(); }
    let data = format!("{}/{}/{}", &n[6..8], &n[4..6], &n[0..4]);
    if n.len() == 12 { format!("{data} {}:{}", &n[8..10], &n[10..12]) } else { data }
}

/// Nome em português do estado gravado (Accepted → Aceito).
pub fn nome_estado(estado: &str) -> &str {
    ESTADOS.iter().find(|(k, _)| *k == estado).map_or(estado, |(_, v)| *v)
}

fn retangulo_de(o: &Object) -> Option<[f32; 4]> {
    let v: Vec<f32> = o.as_array().ok()?.iter().filter_map(|x| x.as_float().ok()).collect();
    (v.len() == 4).then(|| [v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])])
}

fn agora_pdf() -> Object {
    Object::string_literal(crate::anotacoes::data_pdf())
}

impl DocumentoPdf {
    /// Referência e caixa da anotação `indice` da página.
    fn alvo_anotacao(&self, pagina: u32, indice: usize) -> Result<(ObjectId, ObjectId, Object), String> {
        let id = self.id_pagina(pagina)?;
        let alvo = self.lista_anotacoes(id).get(indice).and_then(|o| o.as_reference().ok())
            .ok_or("Esse comentário não existe mais (ou não pode ser respondido).")?;
        let rect = self.documento.get_dictionary(alvo).and_then(|d| d.get(b"Rect")).cloned().map_err(|e| e.to_string())?;
        Ok((id, alvo, rect))
    }

    /// Nota-resposta sem desenho próprio, ligada ao comentário pelo /IRT.
    fn nota_ligada(&mut self, pagina: u32, indice: usize, extra: lopdf::Dictionary, autor: &str) -> Result<(), String> {
        let (id, alvo, rect) = self.alvo_anotacao(pagina, indice)?;
        // Aparência vazia: a resposta só aparece na lista, não por cima da página.
        let vazia = self.documento.add_object(Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 0.into(), 0.into()],
        }, Vec::new()));
        let mut d = dictionary! {
            "Type" => "Annot", "Subtype" => "Text", "Rect" => rect, "P" => Object::Reference(id),
            "IRT" => Object::Reference(alvo), "M" => agora_pdf(), "F" => 4 | 2 | 32, "Name" => "Comment",
            "AP" => dictionary! { "N" => Object::Reference(vazia) },
        };
        if !autor.is_empty() { d.set("T", lopdf::text_string(autor)); }
        for (k, v) in extra.into_iter() { d.set(k, v); }
        let nova = self.documento.add_object(d);
        self.por_anotacao(id, nova)
    }

    /// Responde ao comentário: entra na conversa dele em qualquer leitor que mostre respostas.
    pub fn responder(&mut self, pagina: u32, indice: usize, texto: &str, autor: &str) -> Result<(), String> {
        if texto.trim().is_empty() { return Err("Escreva a resposta.".into()); }
        self.nota_ligada(pagina, indice, dictionary! { "Contents" => lopdf::text_string(texto.trim()) }, autor)
    }

    /// Troca o texto do comentário (nota, marcação, caixa de texto…), como "Editar" no Acrobat.
    /// A caixa de texto mostra o texto na página: a aparência é refeita pelo mesmo desenho do criar.
    pub fn editar_comentario(&mut self, pagina: u32, indice: usize, texto: &str) -> Result<(), String> {
        let (id, alvo, rect) = self.alvo_anotacao(pagina, indice)?;
        let texto = texto.trim();
        let d = self.documento.get_dictionary(alvo).map_err(|e| e.to_string())?;
        let caixa_texto = d.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"FreeText");
        if caixa_texto && texto.is_empty() { return Err("A caixa de texto não pode ficar vazia; apague o comentário.".into()); }
        let mut refeito = None;
        if caixa_texto {
            // Desenha uma caixa nova igual, guarda a aparência e tira a nova da página.
            let r = retangulo_de(&rect).ok_or("A caixa de texto não tem posição.")?;
            self.anotar(pagina, &AnotacaoNova::CaixaTexto { caixa: r, texto: texto.to_string() }, "")?;
            let mut lista = self.lista_anotacoes(id);
            let nova = lista.pop().and_then(|o| o.as_reference().ok()).ok_or("Falha ao refazer a caixa.")?;
            self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Annots", lista);
            let n = self.documento.objects.remove(&nova).and_then(|o| o.as_dict().ok().cloned()).ok_or("Falha ao refazer a caixa.")?;
            refeito = Some((n.get(b"AP").cloned().ok(), n.get(b"DA").cloned().ok(), n.get(b"Rect").cloned().ok()));
        }
        let d = self.documento.get_dictionary_mut(alvo).map_err(|e| e.to_string())?;
        if texto.is_empty() { d.remove(b"Contents"); } else { d.set("Contents", lopdf::text_string(texto)); }
        // O texto formatado (/RC, do Acrobat) é o que ele mostra: ficava o antigo e a edição parecia perdida.
        d.remove(b"RC");
        d.set("M", agora_pdf());
        if let Some((ap, da, rect)) = refeito {
            if let Some(ap) = ap { d.set("AP", ap); }
            if let Some(da) = da { d.set("DA", da); }
            // Texto mais longo: a caixa refeita cresceu para baixo.
            if let Some(rect) = rect { d.set("Rect", rect); }
        }
        Ok(())
    }

    /// Opacidade do comentário `indice` (0,1 a 1): o leitor aplica o /CA à aparência dele.
    pub fn definir_opacidade(&mut self, pagina: u32, indice: usize, opacidade: f32) -> Result<(), String> {
        if !opacidade.is_finite() { return Err("Opacidade inválida.".into()); }
        let (_, alvo, _) = self.alvo_anotacao(pagina, indice)?;
        let d = self.documento.get_dictionary_mut(alvo).map_err(|e| e.to_string())?;
        let v = opacidade.clamp(0.1, 1.0);
        if v >= 1.0 { d.remove(b"CA"); } else { d.set("CA", v); }
        self.modificado = true;
        Ok(())
    }

    /// Cor (RGB 0–1) e, em traço à mão e linhas, espessura do comentário `indice`: troca o /C e as
    /// cores da aparência numa cópia dela. Nota: só o preenchimento do ícone; caixa de texto: só a borda.
    pub fn definir_cor(&mut self, pagina: u32, indice: usize, cor: [f32; 3], espessura: Option<f32>) -> Result<(), String> {
        use lopdf::content::{Content, Operation};
        if cor.iter().any(|v| !v.is_finite()) || espessura.is_some_and(|e| !e.is_finite()) { return Err("Cor inválida.".into()); }
        let cor = cor.map(|v| v.clamp(0.0, 1.0));
        let (_, alvo, _) = self.alvo_anotacao(pagina, indice)?;
        let d = self.documento.get_dictionary(alvo).map_err(|e| e.to_string())?;
        let sub = d.get(b"Subtype").and_then(Object::as_name).map(<[u8]>::to_vec).unwrap_or_default();
        let traco = matches!(sub.as_slice(), b"Ink" | b"Line" | b"Square" | b"Circle" | b"Polygon" | b"PolyLine");
        let espessura = espessura.filter(|_| traco).map(|e| e.clamp(0.25, 20.0));
        // Forma (retângulo, círculo…): o fundo é o /IC, não a cor do contorno; trocar pintaria um bloco por cima do texto.
        let (troca_traco, troca_fundo) = match sub.as_slice() { b"Text" => (false, true), b"FreeText" => (true, false), _ if traco => (true, false), _ => (true, true) };
        let ap = d.get(b"AP").ok().and_then(|a| a.as_dict().ok()).and_then(|a| a.get(b"N").ok()).and_then(|n| n.as_reference().ok());
        let mut nova_ap = None;
        if let Some(Ok(s)) = ap.map(|r| self.documento.get_object(r).and_then(Object::as_stream)) {
            let bytes = s.decompressed_content_with_limit(crate::TETO_FLUXO).unwrap_or_else(|_| s.content.clone());
            let ops = crate::objetos::decodificar(&bytes).map_err(|e| format!("A aparência do comentário não dá para ler: {e}"))?.operations;
            let real = |v: f32| Object::Real(v);
            let mut dentro_do_texto = false;
            let ops: Vec<Operation> = ops.into_iter().map(|op| {
                match op.operator.as_str() { "BT" => dentro_do_texto = true, "ET" => dentro_do_texto = false, _ => {} }
                // O texto da caixa de texto fica como está.
                if dentro_do_texto && sub == b"FreeText" { return op; }
                match op.operator.as_str() {
                    // sc/scn: cor de outro espaço (ICC, padrão); rg/RG também trocam o espaço para RGB.
                    "RG" | "G" | "K" | "SC" | "SCN" if troca_traco => Operation::new("RG", cor.map(real).to_vec()),
                    "rg" | "g" | "k" | "sc" | "scn" if troca_fundo => Operation::new("rg", cor.map(real).to_vec()),
                    "w" if espessura.is_some() => Operation::new("w", vec![real(espessura.unwrap_or(1.0))]),
                    _ => op,
                }
            }).collect();
            let mut novo = Stream::new(s.dict.clone(), Content { operations: ops }.encode().map_err(|e| e.to_string())?);
            novo.dict.remove(b"Filter");
            novo.dict.remove(b"DecodeParms");
            let _ = novo.compress();
            // Cópia: a aparência pode ser dividida com outro comentário.
            nova_ap = Some(self.documento.add_object(novo));
        }
        let d = self.documento.get_dictionary_mut(alvo).map_err(|e| e.to_string())?;
        d.set("C", cor.map(Object::Real).to_vec());
        if let Some(e) = espessura { d.set("BS", dictionary! { "W" => e }); }
        if let Some(n) = nova_ap { d.set("AP", dictionary! { "N" => n }); }
        d.set("M", agora_pdf());
        self.modificado = true;
        Ok(())
    }

    /// Marca o estado de revisão (Accepted, Rejected, Completed, Cancelled ou None para limpar).
    pub fn marcar_estado(&mut self, pagina: u32, indice: usize, estado: &str, autor: &str) -> Result<(), String> {
        if estado != "None" && !ESTADOS.iter().any(|(k, _)| *k == estado) { return Err(format!("Estado desconhecido: {estado}.")); }
        let texto = if estado == "None" { "Estado removido".to_string() } else { format!("Marcado como {}", nome_estado(estado)) };
        self.nota_ligada(pagina, indice, dictionary! {
            "State" => lopdf::text_string(estado), "StateModel" => lopdf::text_string("Review"), "Contents" => lopdf::text_string(&texto),
        }, autor)?;
        if estado == "Accepted" { self.aplicar_substituicao(pagina, indice)?; }
        Ok(())
    }

    /// "Substituir texto" aceito: troca o trecho riscado pelo texto do Caret na página (com refluxo)
    /// e tira o riscado; o Caret fica, marcado como aceito. Outro comentário: não faz nada.
    fn aplicar_substituicao(&mut self, pagina: u32, indice: usize) -> Result<(), String> {
        let (id, caret, _) = self.alvo_anotacao(pagina, indice)?;
        let d = self.documento.get_dictionary(caret).map_err(|e| e.to_string())?;
        if d.get(b"Subtype").and_then(Object::as_name).ok() != Some(b"Caret") { return Ok(()); }
        let texto_de = |d: &lopdf::Dictionary| d.get(b"Contents").ok().and_then(|o| lopdf::decode_text_string(o).ok()).unwrap_or_default();
        let novo = texto_de(d);
        let lista = self.lista_anotacoes(id);
        let Some((k, risco)) = lista.iter().enumerate().find_map(|(k, o)| {
            let r = self.documento.get_dictionary(o.as_reference().ok()?).ok()?;
            (r.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"StrikeOut") && r.get(b"IRT").and_then(Object::as_reference).ok() == Some(caret)).then_some((k, r))
        }) else { return Ok(()) };
        let busca = texto_de(risco);
        let q: Vec<f32> = risco.get(b"QuadPoints").and_then(Object::as_array).map(|v| v.iter().filter_map(|x| x.as_float().ok()).collect()).unwrap_or_default();
        if q.len() < 8 { return Err("O trecho riscado não tem caixa.".into()); }
        let (cx, cy) = ((q[0] + q[2]) / 2.0, (q[1] + q[5]) / 2.0);
        let objeto = self.objetos(pagina)?.iter().position(|o| matches!(o.tipo, crate::TipoObjeto::Texto { .. })
            && o.caixa[0] <= cx && cx <= o.caixa[2] && o.caixa[1] <= cy && cy <= o.caixa[3])
            .ok_or("Não achei a linha do trecho riscado.")?;
        // Só o trecho riscado, como está: "Pagina" ao lado de "Página" na mesma linha fica.
        self.substituir_com_refluxo_com(pagina, objeto, busca.trim(), novo.trim(), crate::OpcoesBusca { maiusculas: true, acentos: true, ..Default::default() })?;
        self.apagar_anotacao(pagina, k)
    }

    /// "Substituir texto": risca o trecho e põe um sinal de inserção (Caret) com o texto novo,
    /// os dois agrupados (/IRT + /RT /Group), como o Acrobat faz.
    pub fn substituir_texto(&mut self, pagina: u32, caixas: Vec<[f32; 4]>, texto: String, novo: &str, autor: &str) -> Result<(), String> {
        if novo.trim().is_empty() { return Err("Escreva o texto que entra no lugar.".into()); }
        let ultima = *caixas.last().ok_or("Nenhum texto debaixo da marca.")?;
        self.anotar(pagina, &AnotacaoNova::Marcacao { tipo: Marcacao::Riscar, caixas, texto }, autor)?;
        let id = self.id_pagina(pagina)?;
        let risco = self.lista_anotacoes(id).last().and_then(|o| o.as_reference().ok()).ok_or("Falha ao riscar.")?;
        let caret = self.por_caret(pagina, (ultima[2], ultima[1]), ultima[3] - ultima[1], novo, autor)?;
        let r = self.documento.get_dictionary_mut(risco).map_err(|e| e.to_string())?;
        r.set("IRT", Object::Reference(caret));
        r.set("RT", "Group");
        Ok(())
    }

    /// "Inserir texto": só o sinal de inserção (Caret) com o texto sugerido, em `x` na linha
    /// que tem a base em `base` e `alto` de altura. Nada é riscado.
    /// `(x, y)` é o ponto na base da linha (no espaço do PDF) e `alto` a altura da letra.
    pub fn sugerir_insercao(&mut self, pagina: u32, x: f32, y: f32, alto: f32, novo: &str, autor: &str) -> Result<(), String> {
        if novo.trim().is_empty() { return Err("Escreva o texto que entra aqui.".into()); }
        if ![x, y, alto].iter().all(|v| v.is_finite()) { return Err("Lugar inválido.".into()); }
        self.por_caret(pagina, (x, y), alto.clamp(4.0, 72.0), novo, autor).map(|_| ())
    }

    /// Sinal ^ com a ponta em `(x, y)` (logo abaixo da linha), do tamanho da letra, com o texto `novo`.
    // shortcut: o triângulo é desenhado no eixo do PDF; em página com /Rotate ele aparece deitado (no lugar certo).
    fn por_caret(&mut self, pagina: u32, (x, y): (f32, f32), alto: f32, novo: &str, autor: &str) -> Result<ObjectId, String> {
        let id = self.id_pagina(pagina)?;
        let alto = alto.max(6.0);
        let c = [x - alto * 0.3, y - alto * 0.35, x + alto * 0.3, y + alto * 0.25];
        let ap = self.documento.add_object(Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Form", "BBox" => retangulo(c),
        }, format!("0.1 0.35 0.85 rg {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l f", c[0], c[1], (c[0] + c[2]) / 2.0, c[3], c[2], c[1]).into_bytes()));
        let mut d = dictionary! {
            "Type" => "Annot", "Subtype" => "Caret", "Rect" => retangulo(c), "P" => Object::Reference(id),
            "Contents" => lopdf::text_string(novo.trim()), "M" => agora_pdf(), "F" => 4,
            "C" => vec![0.1.into(), 0.35.into(), 0.85.into()], "Sy" => "None",
            "AP" => dictionary! { "N" => Object::Reference(ap) },
        };
        if !autor.is_empty() { d.set("T", lopdf::text_string(autor)); }
        let caret = self.documento.add_object(d);
        self.por_anotacao(id, caret)?;
        Ok(caret)
    }
}

/// Estado atual de cada comentário principal: a última marca de revisão dirigida a ele.
pub fn estado_atual<'a>(lista: &'a [Anotacao], principal: &Anotacao) -> Option<&'a str> {
    lista.iter().filter(|a| a.pagina == principal.pagina && a.responde_a == Some(principal.indice))
        .filter_map(|a| a.estado.as_deref()).last().filter(|e| *e != "None")
}

/// Lista de comentários em CSV (separador `;`, como o Excel e o FeatherSheet em pt-BR abrem).
pub fn comentarios_csv(lista: &[Anotacao]) -> String {
    let campo = |t: &str| if t.contains([';', '"', '\n']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t.to_string() };
    let mut s = String::from("Página;Tipo;Autor;Data;Estado;Texto;Resposta a\n");
    for a in lista.iter().filter(|a| a.estado.is_none()) {
        let (estado, pai) = match a.responde_a {
            Some(i) => (String::new(), lista.iter().find(|p| p.pagina == a.pagina && p.indice == i)
                .map(|p| format!("{} ({})", p.tipo, p.autor)).unwrap_or_default()),
            None => (estado_atual(lista, a).map(nome_estado).unwrap_or("").to_string(), String::new()),
        };
        s += &[a.pagina.to_string(), a.tipo.to_string(), a.autor.clone(), a.data.clone(), estado, a.texto.clone(), pai]
            .iter().map(|t| campo(t)).collect::<Vec<_>>().join(";");
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::objetos::testes::pdf_com;

    #[test]
    fn cor_de_forma_preenchida_so_muda_o_contorno() {
        // Retângulo do Acrobat com fundo branco (/IC): o fundo não vira bloco por cima do texto.
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Texto) Tj ET");
        let ap = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 50.into(), 50.into()] },
            b"1 1 1 rg 1 0 0 RG 0 0 50 50 re B".to_vec()));
        let q = pdf.documento.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Square", "Rect" => vec![0.into(), 0.into(), 50.into(), 50.into()],
            "C" => vec![1.into(), 0.into(), 0.into()], "IC" => vec![1.into(), 1.into(), 1.into()], "AP" => dictionary! { "N" => ap } });
        let id = pdf.id_pagina(1).unwrap();
        pdf.por_anotacao(id, q).unwrap();
        pdf.definir_cor(1, 0, [0.0, 0.5, 0.0], None).unwrap();
        let a = pdf.documento.get_dictionary(q).unwrap();
        let n = a.get(b"AP").unwrap().as_dict().unwrap().get(b"N").unwrap().as_reference().unwrap();
        let st = pdf.documento.get_object(n).unwrap().as_stream().unwrap();
        let ops = crate::objetos::decodificar(&st.decompressed_content().unwrap_or(st.content.clone())).unwrap().operations;
        let cor = |op: &str| ops.iter().find(|o| o.operator == op).map(|o| o.operands.iter().map(|x| x.as_float().unwrap()).collect::<Vec<_>>());
        assert_eq!((cor("rg"), cor("RG")), (Some(vec![1.0, 1.0, 1.0]), Some(vec![0.0, 0.5, 0.0])));
    }

    #[test]
    fn cor_e_espessura_do_comentario() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Texto) Tj ET");
        pdf.anotar(1, &AnotacaoNova::Tinta { tracos: vec![vec![(10.0, 10.0), (50.0, 60.0)]] }, "Ana").unwrap();
        pdf.anotar(1, &AnotacaoNova::Nota { ponto: (300.0, 700.0), texto: "x".into() }, "Ana").unwrap();
        pdf.definir_cor(1, 0, [0.0, 0.5, 0.0], Some(4.0)).unwrap();
        pdf.definir_cor(1, 1, [0.0, 0.5, 0.0], Some(4.0)).unwrap();
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let ap = |i: usize| {
            let id = pdf.id_pagina(1).unwrap();
            let a = pdf.documento.get_dictionary(pdf.lista_anotacoes(id)[i].as_reference().unwrap()).unwrap();
            let n = a.get(b"AP").unwrap().as_dict().unwrap().get(b"N").unwrap().as_reference().unwrap();
            let s = pdf.documento.get_object(n).unwrap().as_stream().unwrap();
            let ops = crate::objetos::decodificar(&s.decompressed_content().unwrap_or(s.content.clone())).unwrap().operations;
            (a.get(b"BS").is_ok(), ops.iter().map(|o| format!("{} {:?}", o.operator, o.operands.iter().map(|x| x.as_float().unwrap_or(-1.0)).collect::<Vec<_>>())).collect::<Vec<_>>())
        };
        let (bs, tinta) = ap(0);
        assert!(bs && tinta.contains(&"RG [0.0, 0.5, 0.0]".to_string()) && tinta.contains(&"w [4.0]".to_string()), "{tinta:?}");
        let (bs, nota) = ap(1);
        assert!(!bs, "nota não ganha espessura");
        assert!(nota.contains(&"rg [0.0, 0.5, 0.0]".to_string()) && !nota.contains(&"RG [0.0, 0.5, 0.0]".to_string()), "nota: só o fundo muda: {nota:?}");
        let mut pdf = pdf;
        assert!(pdf.definir_cor(1, 9, [0.0; 3], None).is_err());
        assert!(pdf.definir_cor(1, 0, [f32::NAN, 0.0, 0.0], None).is_err());
    }

    #[test]
    fn opacidade_do_comentario() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Texto) Tj ET");
        pdf.anotar(1, &AnotacaoNova::Nota { ponto: (300.0, 700.0), texto: "x".into() }, "Ana").unwrap();
        assert_eq!(pdf.anotacoes()[0].opacidade, 1.0);
        pdf.definir_opacidade(1, 0, 0.4).unwrap();
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert!((pdf.anotacoes()[0].opacidade - 0.4).abs() < 1e-4);
        let mut pdf = pdf;
        pdf.definir_opacidade(1, 0, 0.0).unwrap();
        assert!((pdf.anotacoes()[0].opacidade - 0.1).abs() < 1e-4, "nunca some de vez");
        pdf.definir_opacidade(1, 0, 1.0).unwrap();
        assert_eq!(pdf.anotacoes()[0].opacidade, 1.0);
        assert!(pdf.definir_opacidade(1, 0, f32::NAN).is_err());
        assert!(pdf.definir_opacidade(1, 9, 0.5).is_err());
    }

    #[test]
    fn sugestao_de_insercao_so_poe_o_sinal() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Texto aqui) Tj ET");
        assert!(pdf.sugerir_insercao(1, 100.0, 700.0, 12.0, "  ", "Ana").is_err());
        assert!(pdf.sugerir_insercao(1, f32::NAN, 700.0, 12.0, "novo", "Ana").is_err());
        pdf.sugerir_insercao(1, 100.0, 700.0, 12.0, "novo", "Ana").unwrap();
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let lista = pdf.anotacoes();
        assert_eq!(lista.iter().map(|a| (a.tipo, a.texto.as_str())).collect::<Vec<_>>(), [("Inserção", "novo")], "nada riscado");
        assert!((lista[0].caixa[0] + lista[0].caixa[2]) / 2.0 - 100.0 < 0.5, "o ^ fica no ponto: {:?}", lista[0].caixa);
    }

    #[test]
    fn respostas_estado_e_csv() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Texto antigo aqui) Tj ET");
        pdf.anotar(1, &AnotacaoNova::Nota { ponto: (300.0, 700.0), texto: "Revisar; ok?".into() }, "Ana").unwrap();
        pdf.responder(1, 0, "Feito", "Bia").unwrap();
        pdf.marcar_estado(1, 0, "Accepted", "Bia").unwrap();
        assert!(pdf.marcar_estado(1, 0, "Talvez", "Bia").is_err());
        let (caixas, texto) = pdf.caixas_de_texto(1, [60.0, 690.0, 300.0, 720.0]).unwrap();
        pdf.substituir_texto(1, caixas, texto, "Texto novo", "Ana").unwrap();
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let lista = pdf.anotacoes();
        assert_eq!(lista.iter().map(|a| a.tipo).collect::<Vec<_>>(), ["Nota", "Nota", "Nota", "Riscado", "Inserção"]);
        assert_eq!((lista[1].responde_a, lista[1].texto.as_str()), (Some(0), "Feito"));
        assert_eq!(estado_atual(&lista, &lista[0]), Some("Accepted"));
        assert!(lista[0].data.contains('/'));
        let csv = comentarios_csv(&lista);
        assert!(csv.contains("1;Nota;Ana;") && csv.contains("Aceito;\"Revisar; ok?\";"), "{csv}");
        assert!(csv.contains("Feito;Nota (Ana)") && csv.contains("Inserção;Ana;") && csv.lines().count() == 5, "{csv}");
        assert_eq!(data_legivel("D:20261019143005-03'00'"), "19/10/2026 14:30");
        // Apagar o comentário leva as respostas; apagar a inserção leva o riscado do grupo.
        let mut pdf = pdf;
        pdf.apagar_anotacao(1, 4).unwrap();
        pdf.apagar_anotacao(1, 0).unwrap();
        assert!(pdf.anotacoes().is_empty());
    }

    #[test]
    fn caixa_de_texto_cresce_para_caber_e_recusa_letra_que_nao_desenha() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Texto) Tj ET");
        let longo = "linha comprida de comentario ".repeat(12);
        pdf.anotar(1, &AnotacaoNova::CaixaTexto { caixa: [72.0, 500.0, 252.0, 550.0], texto: longo.clone() }, "Ana").unwrap();
        let pg = pdf.id_pagina(1).unwrap();
        let caixa = pdf.lista_anotacoes(pg)[0].as_reference().unwrap();
        let rect: Vec<f32> = pdf.documento.get_dictionary(caixa).unwrap().get(b"Rect").unwrap().as_array().unwrap().iter().map(|o| o.as_float().unwrap()).collect();
        assert!(rect[1] < 500.0 && rect[3] == 550.0, "cresceu para baixo: {rect:?}");
        let err = pdf.anotar(1, &AnotacaoNova::CaixaTexto { caixa: [72.0, 300.0, 252.0, 350.0], texto: "seta →".into() }, "Ana").unwrap_err();
        assert!(err.contains("“→”"), "{err}");
    }

    #[test]
    fn apagar_comentario_leva_respostas_em_cadeia_e_os_baloes() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Texto) Tj ET");
        pdf.anotar(1, &AnotacaoNova::Nota { ponto: (300.0, 700.0), texto: "Pergunta".into() }, "Ana").unwrap();
        pdf.anotar(1, &AnotacaoNova::Nota { ponto: (300.0, 600.0), texto: "Outra".into() }, "Ana").unwrap();
        pdf.responder(1, 0, "Resposta", "Bia").unwrap();
        let pg = pdf.id_pagina(1).unwrap();
        let resposta = pdf.lista_anotacoes(pg).pop().unwrap();
        // Resposta da resposta e o balão da resposta (o Acrobat faz um por resposta).
        let r2 = pdf.documento.add_object(lopdf::dictionary! { "Type" => "Annot", "Subtype" => "Text", "IRT" => resposta.clone(), "Rect" => vec![0.into(); 4] });
        let balao = pdf.documento.add_object(lopdf::dictionary! { "Type" => "Annot", "Subtype" => "Popup", "Parent" => resposta, "Rect" => vec![0.into(); 4] });
        let mut lista = pdf.lista_anotacoes(pg);
        lista.extend([r2.into(), balao.into()]);
        pdf.documento.get_dictionary_mut(pg).unwrap().set("Annots", lista);
        pdf.apagar_anotacao(1, 0).unwrap();
        let textos: Vec<String> = pdf.anotacoes().into_iter().map(|a| a.texto).collect();
        assert_eq!(textos, ["Outra"]);
        assert_eq!(pdf.lista_anotacoes(pg).len(), 1, "nada solto na página");
    }

    #[test]
    fn editar_comentario_troca_o_texto_e_refaz_a_caixa() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Texto) Tj ET");
        pdf.anotar(1, &AnotacaoNova::Nota { ponto: (300.0, 700.0), texto: "Antes".into() }, "Ana").unwrap();
        pdf.anotar(1, &AnotacaoNova::CaixaTexto { caixa: [72.0, 500.0, 300.0, 560.0], texto: "Velho".into() }, "Ana").unwrap();
        pdf.responder(1, 0, "Resposta", "Bia").unwrap();
        // Nota vinda do Acrobat: o texto formatado (/RC) repete o texto e é o que ele mostra.
        let pg = pdf.id_pagina(1).unwrap();
        let nota = pdf.lista_anotacoes(pg)[0].as_reference().unwrap();
        pdf.documento.get_dictionary_mut(nota).unwrap().set("RC", Object::string_literal("<body><p>Antes</p></body>"));
        pdf.editar_comentario(1, 0, "Depois").unwrap();
        assert!(!pdf.documento.get_dictionary(nota).unwrap().has(b"RC"), "o /RC antigo sai");
        pdf.editar_comentario(1, 1, "Caixa nova").unwrap();
        assert!(pdf.editar_comentario(1, 1, "  ").is_err(), "caixa de texto vazia");
        assert!(pdf.editar_comentario(1, 9, "x").is_err());
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        let lista = pdf.anotacoes();
        assert_eq!(lista.len(), 3, "a caixa refeita não fica sobrando na página: {lista:?}");
        assert_eq!((lista[0].texto.as_str(), lista[0].autor.as_str()), ("Depois", "Ana"));
        assert_eq!(lista[1].texto, "Caixa nova");
        assert_eq!((lista[2].responde_a, lista[2].texto.as_str()), (Some(0), "Resposta"), "a resposta continua ligada");
        // A aparência da caixa desenha o texto novo (hexadecimal na fonte Helvetica).
        let id = pdf.id_pagina(1).unwrap();
        let caixa = pdf.lista_anotacoes(id)[1].as_reference().unwrap();
        let ap = pdf.documento.get_dictionary(caixa).unwrap().get(b"AP").unwrap().as_dict().unwrap().get(b"N").unwrap().as_reference().unwrap();
        let fluxo = String::from_utf8_lossy(&pdf.documento.get_object(ap).unwrap().as_stream().unwrap().content).to_string();
        let hexa_novo: String = "Caixa".bytes().map(|b| format!("{b:02X}")).collect();
        assert!(fluxo.to_uppercase().contains(&hexa_novo), "{fluxo}");
    }

    #[test]
    fn substituicao_aceita_troca_o_texto() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Valor 1742 total) Tj ET");
        let (caixas, texto) = pdf.caixas_de_texto(1, [100.0, 695.0, 130.0, 712.0]).unwrap();
        assert_eq!(texto.trim(), "1742");
        pdf.substituir_texto(1, caixas, texto, "123", "Ana").unwrap();
        pdf.marcar_estado(1, 1, "Accepted", "Bia").unwrap();
        let linha = pdf.objetos(1).unwrap().into_iter().find_map(|o| match o.tipo { crate::TipoObjeto::Texto { texto, .. } => Some(texto), _ => None }).unwrap();
        assert_eq!(linha, "Valor 123 total");
        // O riscado sai; a inserção fica, aceita.
        let lista = pdf.anotacoes();
        assert!(!lista.iter().any(|a| a.tipo == "Riscado"), "{lista:?}");
        let ins = lista.iter().find(|a| a.tipo == "Inserção").unwrap();
        assert_eq!(estado_atual(&lista, ins), Some("Accepted"));
    }

    #[test]
    fn sublinhado_ondulado_vira_squiggly() {
        let mut pdf = pdf_com("BT /F1 12 Tf 72 700 Td (Ondas) Tj ET");
        let (caixas, texto) = pdf.caixas_de_texto(1, [60.0, 690.0, 300.0, 720.0]).unwrap();
        pdf.anotar(1, &AnotacaoNova::Marcacao { tipo: Marcacao::Ondulado, caixas, texto }, "").unwrap();
        let pdf = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(pdf.anotacoes()[0].tipo, "Ondulado");
    }
}
