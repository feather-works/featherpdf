//! Caixas da página além da CropBox: sangria (BleedBox), refile (TrimBox) e arte (ArtBox),
//! que a gráfica usa. Definidas por margens a partir da MediaBox, como o corte.

use lopdf::Object;

use crate::DocumentoPdf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaixaPagina { Midia, Corte, Sangria, Refile, Arte }

impl CaixaPagina {
    pub const TODAS: [CaixaPagina; 5] = [CaixaPagina::Midia, CaixaPagina::Corte, CaixaPagina::Sangria, CaixaPagina::Refile, CaixaPagina::Arte];
    pub fn chave(self) -> &'static str {
        match self { CaixaPagina::Midia => "MediaBox", CaixaPagina::Corte => "CropBox", CaixaPagina::Sangria => "BleedBox", CaixaPagina::Refile => "TrimBox", CaixaPagina::Arte => "ArtBox" }
    }
    pub fn nome(self) -> &'static str {
        match self { CaixaPagina::Midia => "Folha (MediaBox)", CaixaPagina::Corte => "Corte (CropBox)", CaixaPagina::Sangria => "Sangria (BleedBox)", CaixaPagina::Refile => "Refile (TrimBox)", CaixaPagina::Arte => "Arte (ArtBox)" }
    }
}

impl DocumentoPdf {
    fn retangulo(&self, id: lopdf::ObjectId, chave: &[u8]) -> Option<[f32; 4]> {
        let d = self.documento.get_dictionary(id).ok()?;
        let o = match d.get(chave).ok()? { Object::Reference(r) => self.documento.get_object(*r).ok()?, o => o };
        let n: Vec<f32> = o.as_array().ok()?.iter().filter_map(|x| x.as_float().ok()).collect();
        (n.len() == 4).then(|| [n[0].min(n[2]), n[1].min(n[3]), n[0].max(n[2]), n[1].max(n[3])])
    }

    /// A MediaBox da página, que pode vir herdada de um nó acima dela.
    fn midia(&self, id: lopdf::ObjectId) -> Result<[f32; 4], String> {
        let mut no = Some(id);
        for _ in 0..64 {
            let Some(n) = no else { break };
            if let Some(r) = self.retangulo(n, b"MediaBox") { return Ok(r); }
            no = self.documento.get_dictionary(n).ok().and_then(|d| d.get(b"Parent").and_then(Object::as_reference).ok());
        }
        Err("MediaBox inválida.".into())
    }

    /// Margens (esquerda, direita, topo, base, em pontos) de cada caixa que a página tem, a partir da MediaBox
    /// (a própria MediaBox fica de fora: é a referência).
    pub fn caixas_da_pagina(&self, pagina: u32) -> Result<Vec<(CaixaPagina, [f32; 4])>, String> {
        let id = self.id_pagina(pagina)?;
        let m = self.midia(id)?;
        Ok(CaixaPagina::TODAS.into_iter().filter(|c| *c != CaixaPagina::Midia).filter_map(|c| self.retangulo(id, c.chave().as_bytes())
            .map(|r| (c, [r[0] - m[0], m[2] - r[2], m[3] - r[3], r[1] - m[1]]))).collect())
    }

    /// Define a caixa nas páginas por margens a partir da MediaBox; tudo zero tira a caixa. Na própria
    /// MediaBox, margem positiva corta a folha e negativa acrescenta papel; tudo zero não muda nada.
    pub fn definir_caixa(&mut self, paginas: &[u32], caixa: CaixaPagina, [esq, dir, topo, base]: [f32; 4]) -> Result<u32, String> {
        let ids = self.achatar()?;
        let mut mudou = 0;
        for &p in paginas {
            let id = *ids.get((p as usize).wrapping_sub(1)).ok_or_else(|| format!("Página {p} inexistente."))?;
            let [x0, y0, x1, y1] = self.midia(id)?;
            let zero = [esq, dir, topo, base].iter().all(|v| *v == 0.0);
            if caixa == CaixaPagina::Midia && zero { continue; }
            let d = self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?;
            if zero || caixa != CaixaPagina::Midia && esq + dir + topo + base <= 0.0 {
                d.remove(caixa.chave().as_bytes());
            } else {
                let (nx0, ny0, nx1, ny1) = (x0 + esq, y0 + base, x1 - dir, y1 - topo);
                if nx1 - nx0 < 36.0 || ny1 - ny0 < 36.0 { return Err("Margens grandes demais: sobraria menos de 1,3 cm.".into()); }
                d.set(caixa.chave(), vec![nx0.into(), ny0.into(), nx1.into(), ny1.into()]);
                // Folha cortada: as outras caixas não passam dela (senão o painel mostra margem negativa).
                if caixa == CaixaPagina::Midia {
                    for c in CaixaPagina::TODAS.into_iter().filter(|c| *c != CaixaPagina::Midia) {
                        let Some([a, b, c2, e]) = self.retangulo(id, c.chave().as_bytes()) else { continue };
                        let r = [a.max(nx0), b.max(ny0), c2.min(nx1), e.min(ny1)];
                        let d = self.documento.get_dictionary_mut(id).map_err(|e| e.to_string())?;
                        if r[2] - r[0] < 1.0 || r[3] - r[1] < 1.0 { d.remove(c.chave().as_bytes()); }
                        else { d.set(c.chave(), r.iter().map(|&v| v.into()).collect::<Vec<Object>>()); }
                    }
                }
            }
            mudou += 1;
        }
        if mudou > 0 { self.modificado = true; }
        Ok(mudou)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::testes::pdf_teste;

    #[test]
    fn sangria_refile_e_arte() {
        let mut pdf = pdf_teste();
        assert!(pdf.caixas_da_pagina(1).unwrap().is_empty());
        pdf.definir_caixa(&[1], CaixaPagina::Refile, [10.0, 10.0, 20.0, 20.0]).unwrap();
        pdf.definir_caixa(&[1], CaixaPagina::Sangria, [5.0, 5.0, 5.0, 5.0]).unwrap();
        let mut pdf2 = DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert_eq!(pdf2.caixas_da_pagina(1).unwrap(), [(CaixaPagina::Sangria, [5.0; 4]), (CaixaPagina::Refile, [10.0, 10.0, 20.0, 20.0])]);
        pdf2.definir_caixa(&[1], CaixaPagina::Refile, [0.0; 4]).unwrap();
        // A folha: negativo acrescenta papel, positivo corta; as outras caixas seguem no mesmo lugar do papel.
        let antes = pdf2.geometria(1).unwrap().0;
        pdf2.definir_caixa(&[1], CaixaPagina::Midia, [-10.0, 0.0, 0.0, 20.0]).unwrap();
        let depois = pdf2.geometria(1).unwrap().0;
        assert_eq!([depois[0], depois[1], depois[2], depois[3]], [antes[0] - 10.0, antes[1] + 20.0, antes[2], antes[3]]);
        assert_eq!(pdf2.caixas_da_pagina(1).unwrap(), [(CaixaPagina::Sangria, [15.0, 5.0, 5.0, 0.0])], "a sangria não passa da folha cortada");
        assert_eq!(pdf2.definir_caixa(&[1], CaixaPagina::Midia, [0.0; 4]).unwrap(), 0, "zero não mexe na folha");
        // Folha cortada além da sangria: a sangria encolhe junto e fica sem margem negativa.
        pdf2.definir_caixa(&[1], CaixaPagina::Midia, [20.0, 0.0, 0.0, 0.0]).unwrap();
        assert_eq!(pdf2.caixas_da_pagina(1).unwrap(), [(CaixaPagina::Sangria, [0.0, 5.0, 5.0, 0.0])]);
        assert_eq!(pdf2.caixas_da_pagina(1).unwrap().len(), 1);
        assert!(pdf2.definir_caixa(&[1], CaixaPagina::Arte, [300.0, 300.0, 0.0, 0.0]).is_err());
        assert!(pdf2.definir_caixa(&[2], CaixaPagina::Arte, [1.0; 4]).is_err());
    }
}
