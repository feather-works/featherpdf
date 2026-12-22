//! A pilha do Ctrl+Z (e a do Ctrl+Y). Só o estado de cima fica inteiro; de cada um abaixo ficam os objetos em que ele
//! difere do estado logo acima. A diferença é sempre entre dois estados já guardados: o que mudar no documento aberto
//! sem passo próprio (digitar num campo, salvar) não a estraga.

use crate::DocumentoPdf;
use lopdf::ObjectId;

/// Um estado, em relação ao de cima.
struct Diferenca {
    /// O documento sem os objetos iguais aos do de cima.
    doc: DocumentoPdf,
    /// Os objetos que só o de cima tem.
    a_mais: Vec<ObjectId>,
}

impl Diferenca {
    fn nova(mut doc: DocumentoPdf, acima: &DocumentoPdf) -> Self {
        let (de, para) = (&mut doc.documento.objects, &acima.documento.objects);
        let a_mais = para.keys().filter(|id| !de.contains_key(id)).copied().collect();
        *de = std::mem::take(de).into_iter().filter(|(id, o)| para.get(id) != Some(o)).collect();
        Self { doc, a_mais }
    }

    fn inteiro(mut self, acima: &DocumentoPdf) -> DocumentoPdf {
        let mut objetos = acima.documento.objects.clone();
        for id in &self.a_mais { objetos.remove(id); }
        objetos.append(&mut self.doc.documento.objects);
        self.doc.documento.objects = objetos;
        self.doc
    }
}

#[derive(Default)]
pub struct Historico {
    topo: Option<DocumentoPdf>,
    /// Do mais antigo ao mais novo, sem o topo.
    abaixo: Vec<Diferenca>,
}

impl Historico {
    pub fn len(&self) -> usize { self.abaixo.len() + usize::from(self.topo.is_some()) }
    pub fn is_empty(&self) -> bool { self.topo.is_none() }
    pub fn clear(&mut self) { *self = Self::default(); }

    pub fn push(&mut self, estado: DocumentoPdf) {
        if let Some(antigo) = self.topo.take() { self.abaixo.push(Diferenca::nova(antigo, &estado)); }
        self.topo = Some(estado);
    }

    pub fn pop(&mut self) -> Option<DocumentoPdf> {
        let estado = self.topo.take()?;
        self.topo = self.abaixo.pop().map(|d| d.inteiro(&estado));
        Some(estado)
    }

    /// Bytes na memória, mais ou menos ([`DocumentoPdf::peso_na_memoria`]).
    pub fn peso(&self) -> usize {
        self.abaixo.iter().map(|d| &d.doc).chain(&self.topo).map(DocumentoPdf::peso_na_memoria).sum()
    }

    /// Tira os passos mais antigos até caber em `passos` e em `teto` bytes (fica ao menos um).
    pub fn aparar(&mut self, passos: usize, teto: usize) {
        let mut peso = self.peso();
        let mut fora = 0;
        while self.len() - fora > passos.max(1) || (peso > teto && fora < self.abaixo.len()) {
            peso -= self.abaixo[fora].doc.peso_na_memoria();
            fora += 1;
        }
        self.abaixo.drain(..fora);
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use lopdf::{Dictionary, Object, Stream};

    fn igual(a: &DocumentoPdf, b: &DocumentoPdf) -> bool {
        a.documento.objects == b.documento.objects && a.documento.trailer == b.documento.trailer && a.documento.max_id == b.documento.max_id
    }

    /// Estados em que se cria, muda, apaga e recria objeto, com um fluxo grande que não muda.
    fn estados() -> Vec<DocumentoPdf> {
        let mut d = crate::testes::pdf_teste();
        let grande = d.documento.add_object(Stream::new(Dictionary::new(), vec![7; 1 << 20]));
        let mut v = vec![d.clone()];
        let a = d.documento.add_object(Object::Integer(1));
        v.push(d.clone());
        d.documento.objects.insert(a, Object::Integer(2));
        v.push(d.clone());
        d.documento.objects.remove(&a);
        d.documento.trailer.set("X", 1);
        v.push(d.clone());
        d.documento.objects.insert(a, Object::Integer(3));
        d.documento.objects.remove(&grande);
        v.push(d);
        v
    }

    #[test]
    fn cada_estado_volta_exato_e_so_o_topo_pesa() {
        let v = estados();
        let mut h = Historico::default();
        for e in &v[..4] { h.push(e.clone()); }
        assert_eq!(h.len(), 4);
        assert!(h.peso() < v[3].peso_na_memoria() + (64 << 10), "o fluxo de 1 MB fica uma vez só: {}", h.peso());
        h.push(v[4].clone());
        for e in v.iter().rev() { assert!(igual(&h.pop().unwrap(), e)); }
        assert!(h.pop().is_none() && h.is_empty());
    }

    #[test]
    fn ir_e_voltar_pelas_duas_pilhas_nao_perde_nada() {
        let v = estados();
        let (mut antes, mut depois) = (Historico::default(), Historico::default());
        for e in &v[..4] { antes.push(e.clone()); }
        let mut agora = v[4].clone();
        for _ in 0..3 {
            for e in v[..4].iter().rev() {
                depois.push(std::mem::replace(&mut agora, antes.pop().unwrap()));
                assert!(igual(&agora, e));
            }
            for e in &v[1..] {
                antes.push(std::mem::replace(&mut agora, depois.pop().unwrap()));
                assert!(igual(&agora, e));
            }
        }
        assert_eq!((antes.len(), depois.len()), (4, 0));
    }

    #[test]
    fn aparar_tira_os_antigos_e_deixa_ao_menos_um() {
        let v = estados();
        let mut h = Historico::default();
        for e in &v { h.push(e.clone()); }
        h.aparar(3, usize::MAX);
        assert_eq!(h.len(), 3);
        for e in v[2..].iter().rev() { assert!(igual(&h.pop().unwrap(), e)); }
        for e in &v { h.push(e.clone()); }
        h.aparar(20, 0);
        assert!(h.len() == 1 && igual(&h.pop().unwrap(), &v[4]));
        h.aparar(20, 0);
    }
}
