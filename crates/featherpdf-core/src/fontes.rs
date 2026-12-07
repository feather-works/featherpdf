//! Fontes: embutir a que ficou de fora (ou trocar por uma parecida, quando o computador não a
//! tem), para o documento abrir igual em qualquer lugar. Quem acha o arquivo da fonte no sistema
//! e lê as medidas dele é o `featherpdf-io`; aqui só se grava no PDF.

use lopdf::{dictionary, Dictionary, Object, ObjectId, Stream};

use crate::DocumentoPdf;

/// Programa TrueType pronto para entrar no PDF, com as medidas que o descritor pede.
#[derive(Debug, Clone)]
pub struct FonteNova {
    /// Nome PostScript da fonte que vai dentro ("LiberationSans-Bold").
    pub nome_ps: String,
    pub programa: Vec<u8>,
    /// Largura (milésimos do em) dos códigos 32..=255 em WinAnsi.
    pub larguras: Vec<f32>,
    pub ascent: f32,
    pub descent: f32,
    pub cap: f32,
    pub caixa: [f32; 4],
    pub italico: f32,
    pub fixa: bool,
    pub serifa: bool,
}

const SIMBOLICAS: [&str; 2] = ["Symbol", "ZapfDingbats"];

/// Programa CFF puro (a tabela `CFF ` de uma OpenType, versão 1), não TrueType (que começa com 0 ou "true").
fn e_cff(programa: &[u8]) -> bool { programa.first() == Some(&1) }

impl DocumentoPdf {
    /// Fontes simples (TrueType/Type1) sem o programa dentro do arquivo, que dá para embutir
    /// com a codificação WinAnsi: id e /BaseFont.
    /// shortcut: Type0 (CID), Type3, simbólica e /Encoding com /Differences ficam de fora; embutir essas pede mapear código a glifo.
    pub fn fontes_sem_embutir(&self) -> Vec<(ObjectId, String)> {
        let doc = &self.documento;
        let mut v: Vec<(ObjectId, String)> = doc.objects.iter().filter_map(|(id, o)| {
            let d = o.as_dict().ok()?;
            if d.get(b"Type").and_then(Object::as_name).ok()? != b"Font" { return None; }
            if !matches!(d.get(b"Subtype").and_then(Object::as_name).ok()?, b"TrueType" | b"Type1" | b"MMType1") { return None; }
            let nome = String::from_utf8_lossy(d.get(b"BaseFont").and_then(Object::as_name).ok()?).into_owned();
            if SIMBOLICAS.iter().any(|s| nome.contains(s)) { return None; }
            // Sem /Encoding: a padrão da fonte, que no texto comum bate com a WinAnsi.
            match d.get(b"Encoding") { Ok(e) => if e.as_name().ok()? != b"WinAnsiEncoding" { return None }, Err(_) => {} }
            let descritor = d.get(b"FontDescriptor").ok().and_then(|x| doc.dereference(x).ok()).and_then(|(_, x)| x.as_dict().ok());
            let embutida = descritor.is_some_and(|f| [&b"FontFile"[..], b"FontFile2", b"FontFile3"].iter().any(|k| f.has(k)));
            let simbolica = descritor.and_then(|f| f.get(b"Flags").and_then(Object::as_i64).ok()).is_some_and(|f| f & 4 != 0);
            (!embutida && !simbolica).then_some((*id, nome))
        }).collect();
        v.sort();
        v
    }

    /// Põe o programa `f` dentro da fonte `id`: vira TrueType WinAnsi com as larguras dele.
    /// Um Ctrl+Z (quem chama guarda o documento antes).
    pub fn embutir_fonte(&mut self, id: ObjectId, f: FonteNova) -> Result<(), String> {
        if f.larguras.len() != 224 { return Err("A fonte precisa da largura dos códigos 32 a 255.".into()); }
        let mut f = f;
        let doc = &mut self.documento;
        // Type1 sem /Encoding usa a StandardEncoding: 0x27 e 0x60 são ’ e ‘, não ' e `.
        // shortcut: só os dois apóstrofos; acima de 127 a Standard também difere da WinAnsi (raro em texto); mapear tudo se aparecer.
        let padrao_type1 = doc.get_dictionary(id).is_ok_and(|d| !d.has(b"Encoding")
            && d.get(b"Subtype").and_then(Object::as_name).is_ok_and(|s| s != b"TrueType"));
        if padrao_type1 {
            f.larguras[0x27 - 32] = f.larguras[0x92 - 32];
            f.larguras[0x60 - 32] = f.larguras[0x91 - 32];
        }
        let cff = e_cff(&f.programa);
        let tamanho = f.programa.len() as i64;
        let dict_programa = if cff { dictionary! { "Subtype" => "Type1C" } } else { dictionary! { "Length1" => tamanho } };
        let mut programa = Stream::new(dict_programa, f.programa);
        let _ = programa.compress();
        let programa = doc.add_object(programa);
        let flags = 32 | i64::from(f.fixa) | (i64::from(f.serifa) << 1) | (i64::from(f.italico != 0.0) << 6);
        let descritor = doc.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontName" => Object::Name(f.nome_ps.clone().into_bytes()), "Flags" => flags,
            "FontBBox" => f.caixa.iter().map(|&v| Object::Real(v)).collect::<Vec<_>>(),
            "ItalicAngle" => f.italico, "Ascent" => f.ascent, "Descent" => f.descent, "CapHeight" => f.cap,
            "StemV" => 80, if cff { "FontFile3" } else { "FontFile2" } => programa,
        });
        let d: &mut Dictionary = doc.get_object_mut(id).and_then(Object::as_dict_mut).map_err(|e| e.to_string())?;
        d.set("Subtype", if cff { "Type1" } else { "TrueType" });
        d.set("BaseFont", Object::Name(f.nome_ps.into_bytes()));
        if padrao_type1 {
            d.set("Encoding", dictionary! { "Type" => "Encoding", "BaseEncoding" => "WinAnsiEncoding",
                "Differences" => vec![Object::Integer(0x27), Object::Name(b"quoteright".to_vec()), Object::Integer(0x60), Object::Name(b"quoteleft".to_vec())] });
        } else {
            d.set("Encoding", "WinAnsiEncoding");
        }
        d.set("FirstChar", 32);
        d.set("LastChar", 255);
        d.set("Widths", f.larguras.iter().map(|&w| Object::Real(w.round())).collect::<Vec<_>>());
        d.set("FontDescriptor", descritor);
        Ok(())
    }
}

impl DocumentoPdf {
    /// Fonte TrueType ou CFF WinAnsi já embutida com o nome PostScript `nome_ps` (trocar a fonte de outra
    /// linha para a mesma não embute o programa de novo).
    fn fonte_embutida(&self, nome_ps: &str) -> Option<ObjectId> {
        let doc = &self.documento;
        doc.objects.iter().find_map(|(id, o)| {
            let d = o.as_dict().ok()?;
            // TrueType com FontFile2 ou, de uma OpenType CFF, Type1 com FontFile3.
            let tipo1 = d.get(b"Subtype").and_then(Object::as_name).ok()? == b"Type1";
            let ok = d.get(b"Type").and_then(Object::as_name).ok()? == b"Font"
                && (tipo1 || d.get(b"Subtype").and_then(Object::as_name).ok()? == b"TrueType")
                && d.get(b"BaseFont").and_then(Object::as_name).ok()? == nome_ps.as_bytes()
                // Só a que o próprio app embutiu inteira: uma do PDF com o mesmo nome pode ser subconjunto.
                && d.has(b"FeatherInteira")
                && d.get(b"Encoding").and_then(Object::as_name).ok()? == b"WinAnsiEncoding"
                && d.get(b"FontDescriptor").ok().and_then(|x| doc.dereference(x).ok()).and_then(|(_, x)| x.as_dict().ok())?.has(if tipo1 { &b"FontFile3"[..] } else { b"FontFile2" });
            ok.then_some(*id)
        })
    }

    /// Troca a fonte da linha de texto `objeto` da página por `f` (embutida): o mesmo texto, no
    /// mesmo tamanho e lugar. A linha pode ficar mais larga ou estreita (não refaz o parágrafo).
    pub fn trocar_fonte_texto(&mut self, pagina: u32, objeto: usize, f: FonteNova) -> Result<(), String> {
        let analise = self.analisar(pagina)?;
        let (texto, tamanho) = match analise.objetos.get(objeto).map(|o| &o.tipo) {
            Some(crate::TipoObjeto::Texto { texto, tamanho, .. }) => (texto.clone(), *tamanho),
            _ => return Err("Esse objeto não é texto.".into()),
        };
        let lugar = &analise.lugares[objeto];
        // Negrito ou expoente no meio da linha (/F2 12 Tf, 4 Ts) sumiria: a linha inteira vai numa fonte só.
        let (de, ate) = (lugar.escritas[0], *lugar.escritas.last().unwrap_or(&lugar.escritas[0]));
        let tamanho_tf = |o: &lopdf::content::Operation| o.operands.get(1).map(crate::objetos::numero);
        let antes = analise.ops[..de].iter().rev().find(|o| o.operator == "Tf").and_then(tamanho_tf);
        if analise.ops[de..=ate].iter().any(|o| o.operator == "Ts" || (o.operator == "Tf"
            && (o.operands.first().and_then(|n| n.as_name().ok()) != Some(lugar.fonte.as_slice()) || tamanho_tf(o) != antes))) {
            return Err("Esta linha mistura estilos (negrito, tamanho ou expoente no meio): escolha um trecho de um estilo só.".into());
        }
        // A fonte de antes volta depois da linha: precisa de nome nos recursos (não a do `gs`).
        if lugar.fonte.starts_with(b"#gs") { return Err("Esta linha usa a fonte do estado gráfico; não dá para trocar.".into()); }
        if let Some(c) = texto.chars().find(|&c| crate::inserir::win_ansi(c).is_none()) {
            return Err(format!("A fonte nova só leva letras do português e do inglês; “{c}” não entra."));
        }
        let id = match self.fonte_embutida(&f.nome_ps) {
            Some(id) => id,
            None => {
                let id = self.documento.add_object(dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "FP" });
                self.embutir_fonte(id, f)?;
                if let Ok(d) = self.documento.get_dictionary_mut(id) { d.set("FeatherInteira", true); }
                id
            }
        };
        let (mut ops, antiga, escritas) = (analise.ops, lugar.fonte.clone(), lugar.escritas.clone());
        let nome = format!("FPf{}", id.0);
        self.por_recurso(self.id_pagina(pagina)?, "Font", &nome, id)?;
        let bytes: Vec<u8> = texto.chars().filter_map(crate::inserir::win_ansi).collect();
        let primeira = escritas[0];
        for &i in escritas[1..].iter().rev() { ops.remove(i); }
        // Fonte nova só nesta escrita; a de antes volta logo depois para o resto do bloco.
        ops[primeira] = lopdf::content::Operation::new("Tf", vec![Object::Name(nome.into_bytes()), tamanho.into()]);
        ops.insert(primeira + 1, lopdf::content::Operation::new("Tj", vec![Object::String(bytes, lopdf::StringFormat::Literal)]));
        ops.insert(primeira + 2, lopdf::content::Operation::new("Tf", vec![Object::Name(antiga), tamanho.into()]));
        self.gravar_conteudo(pagina, &ops, analise.fora.as_ref())
    }
}

/// O caractere de um código WinAnsi (para medir a largura no programa da fonte).
pub fn caractere_win_ansi(codigo: u8) -> Option<char> { crate::inserir::de_win_ansi(codigo) }

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn fonte_de_fora_entra_no_arquivo() {
        let mut pdf = crate::testes::pdf_teste();
        let fonte = pdf.documento.add_object(dictionary! { "Type" => "Font", "Subtype" => "TrueType", "BaseFont" => "Arial,Bold", "Encoding" => "WinAnsiEncoding" });
        let simbolo = pdf.documento.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "ZapfDingbats" });
        let lista = pdf.fontes_sem_embutir();
        assert!(lista.contains(&(fonte, "Arial,Bold".into())) && !lista.iter().any(|(i, _)| *i == simbolo), "{lista:?}");
        let nova = FonteNova { nome_ps: "LiberationSans-Bold".into(), programa: vec![0, 1, 0, 0, 7, 7], larguras: vec![556.0; 224],
            ascent: 905.0, descent: -212.0, cap: 729.0, caixa: [-184.0, -303.0, 1062.0, 1033.0], italico: 0.0, fixa: false, serifa: false };
        pdf.embutir_fonte(fonte, nova).unwrap();
        assert!(!pdf.fontes_sem_embutir().iter().any(|(i, _)| *i == fonte));
        let relido = pdf;
        let f = relido.inspecionar().fontes.into_iter().find(|f| f.nome == "LiberationSans-Bold").expect("a fonte com o nome novo");
        assert!(f.embutida);
        let d = relido.documento.get_dictionary(fonte).unwrap();
        assert_eq!(d.get(b"Widths").unwrap().as_array().unwrap().len(), 224);
        assert_eq!(caractere_win_ansi(0x80), Some('€'));
    }

    #[test]
    fn trocar_fonte_da_linha_embute_uma_vez_e_mantem_o_texto() {
        let mut pdf = crate::objetos::testes::pdf_com("BT /F1 12 Tf 72 700 Td (Ola) Tj 0 -20 Td (mundo) Tj ET");
        let nova = || FonteNova { nome_ps: "LiberationSerif-Bold".into(), programa: vec![0, 1, 0, 0], larguras: vec![600.0; 224],
            ascent: 891.0, descent: -216.0, cap: 662.0, caixa: [0.0, -216.0, 1000.0, 891.0], italico: 0.0, fixa: false, serifa: true };
        pdf.trocar_fonte_texto(1, 0, nova()).unwrap();
        pdf.trocar_fonte_texto(1, 1, nova()).unwrap();
        let textos: Vec<_> = pdf.objetos(1).unwrap().into_iter().filter_map(|o| match o.tipo {
            crate::TipoObjeto::Texto { texto, fonte, .. } => Some((texto, fonte)), _ => None }).collect();
        assert_eq!(textos, [("Ola".into(), "LiberationSerif-Bold".into()), ("mundo".into(), "LiberationSerif-Bold".into())]);
        assert_eq!(pdf.documento.objects.values().filter(|o| o.as_dict().is_ok_and(|d| d.has(b"FontFile2"))).count(), 1);
    }

    #[test]
    fn fonte_cff_vai_no_fontfile3_uma_vez() {
        let mut pdf = crate::objetos::testes::pdf_com("BT /F1 12 Tf 72 700 Td (Ola) Tj 0 -20 Td (mundo) Tj ET");
        let nova = || FonteNova { nome_ps: "Inter-Regular".into(), programa: vec![1, 0, 4, 4], larguras: vec![600.0; 224],
            ascent: 900.0, descent: -200.0, cap: 700.0, caixa: [0.0, -200.0, 1000.0, 900.0], italico: 0.0, fixa: false, serifa: false };
        pdf.trocar_fonte_texto(1, 0, nova()).unwrap();
        pdf.trocar_fonte_texto(1, 1, nova()).unwrap();
        let programas: Vec<_> = pdf.documento.objects.values().filter_map(|o| o.as_stream().ok())
            .filter(|s| s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Type1C")).collect();
        assert_eq!(programas.len(), 1);
        assert_eq!(pdf.documento.objects.values().filter(|o| o.as_dict().is_ok_and(|d| d.has(b"FontFile3"))).count(), 1);
        assert!(!pdf.documento.objects.values().any(|o| o.as_dict().is_ok_and(|d| d.has(b"FontFile2"))));
    }

    #[test]
    fn linha_com_negrito_no_meio_recusa() {
        let mut pdf = crate::objetos::testes::pdf_com("BT /F1 12 Tf 72 700 Td (Nome: ) Tj /F1 7 Tf 4 Ts (1) Tj ET");
        let nova = FonteNova { nome_ps: "X".into(), programa: vec![0, 1, 0, 0], larguras: vec![600.0; 224],
            ascent: 891.0, descent: -216.0, cap: 662.0, caixa: [0.0, -216.0, 1000.0, 891.0], italico: 0.0, fixa: false, serifa: true };
        assert!(pdf.trocar_fonte_texto(1, 0, nova).unwrap_err().contains("mistura"));
    }

    #[test]
    fn type1_sem_encoding_mantem_o_apostrofo() {
        let mut pdf = crate::testes::pdf_teste();
        let fonte = pdf.documento.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Times-Roman" });
        let mut larguras = vec![500.0; 224];
        larguras[0x92 - 32] = 333.0;
        let nova = FonteNova { nome_ps: "LiberationSerif".into(), programa: vec![0, 1, 0, 0], larguras,
            ascent: 891.0, descent: -216.0, cap: 662.0, caixa: [0.0, -216.0, 1000.0, 891.0], italico: 0.0, fixa: false, serifa: true };
        pdf.embutir_fonte(fonte, nova).unwrap();
        let d = pdf.documento.get_dictionary(fonte).unwrap();
        let enc = d.get(b"Encoding").unwrap().as_dict().unwrap();
        assert_eq!(enc.get(b"Differences").unwrap().as_array().unwrap().len(), 4);
        assert_eq!(d.get(b"Widths").unwrap().as_array().unwrap()[0x27 - 32].as_float().unwrap(), 333.0);
    }
}
