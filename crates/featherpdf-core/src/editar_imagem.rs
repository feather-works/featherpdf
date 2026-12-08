//! Editar uma imagem da página: redimensionar (caixa nova), cortar, trocar por outra e
//! ajustar brilho e contraste. Tudo sem recomprimir os pixels: o tamanho e o corte entram
//! como `cm` e recorte em volta do `Do`, e o brilho/contraste pelo /Decode da imagem.

use lopdf::content::Operation;
use lopdf::Object;

use crate::inserir::ImagemNova;
use crate::objetos::{bloco_do_recorte, ctm_em, inversa, mult, Analise};
use crate::{DocumentoPdf, TipoObjeto};

impl DocumentoPdf {
    fn imagem_da_pagina(&self, pagina: u32, objeto: usize) -> Result<Analise, String> {
        let analise = self.analisar_com(pagina, false)?;
        match analise.objetos.get(objeto).map(|o| &o.tipo) {
            Some(TipoObjeto::Imagem { .. }) => Ok(analise),
            Some(_) => Err("O objeto escolhido não é uma imagem.".into()),
            None => Err(format!("O objeto {objeto} não existe mais nesta página.")),
        }
    }

    /// Leva a imagem para a caixa `nova` (pontos da página). Com o recorte em volta, ele vai junto.
    pub fn redimensionar_imagem(&mut self, pagina: u32, objeto: usize, nova: [f32; 4]) -> Result<(), String> {
        let mut analise = self.imagem_da_pagina(pagina, objeto)?;
        let velha = analise.objetos[objeto].caixa;
        let (lv, av) = (velha[2] - velha[0], velha[3] - velha[1]);
        let (ln, an) = (nova[2] - nova[0], nova[3] - nova[1]);
        if lv <= 0.0 || av <= 0.0 || ln < 1.0 || an < 1.0 { return Err("Tamanho pequeno demais.".into()); }
        let (sx, sy) = (ln / lv, an / av);
        // Afim da página: escala a partir do canto da caixa velha e leva ao canto da nova.
        let afim = [sx, 0.0, 0.0, sy, nova[0] - velha[0] * sx, nova[1] - velha[1] * sy];
        self.aplicar_afim(pagina, objeto, &mut analise, afim)
    }

    /// Os pixels originais da imagem `objeto` (o JPEG como está), para copiar sem a escala da tela.
    pub fn foto_do_objeto(&self, pagina: u32, objeto: usize) -> Result<crate::ImagemExtraida, String> {
        self.foto_do_objeto_para_ler(pagina, objeto)?()
    }

    /// Como `foto_do_objeto`, mas a leitura (descomprimir o fluxo) fica para quem chamar, fora da janela:
    /// só a imagem e o que ela aponta (espaço de cor, paleta, perfil ICC) vão junto, não o documento.
    pub fn foto_do_objeto_para_ler(&self, pagina: u32, objeto: usize)
        -> Result<impl FnOnce() -> Result<crate::ImagemExtraida, String> + Send + 'static, String> {
        let analise = self.imagem_da_pagina(pagina, objeto)?;
        let xid = self.id_da_imagem(pagina, &analise, objeto)?;
        let mut so_ela = lopdf::Document::new();
        let mut pendentes = vec![xid];
        while let Some(id) = pendentes.pop() {
            if so_ela.objects.contains_key(&id) { continue; }
            let Ok(o) = self.documento.get_object(id).cloned() else { continue };
            // Da imagem, só o espaço de cor (paleta, ICC) é lido: /SMask, /Alternates, /AF e chaves estranhas
            // podiam arrastar fluxos grandes (ou o documento inteiro) para a thread da janela.
            match (&o, id == xid) {
                (Object::Stream(s), true) => if let Ok(cs) = s.dict.get(b"ColorSpace") { juntar_referencias(cs, &mut pendentes) },
                _ => juntar_referencias(&o, &mut pendentes),
            }
            so_ela.objects.insert(id, o);
        }
        Ok(move || crate::otimizar::extrair_foto_de(&so_ela, pagina, xid)
            .ok_or_else(|| "Esta imagem está num formato que ainda não sai (1 bit, CMYK, JPEG 2000 ou fax): use Copiar área.".into()))
    }

    /// Gira a imagem 90° em volta do centro dela (`horario`: no sentido do relógio).
    pub fn girar_imagem(&mut self, pagina: u32, objeto: usize, horario: bool) -> Result<(), String> {
        let mut analise = self.imagem_da_pagina(pagina, objeto)?;
        let c = analise.objetos[objeto].caixa;
        let (cx, cy) = ((c[0] + c[2]) / 2.0, (c[1] + c[3]) / 2.0);
        let afim = if horario { [0.0, -1.0, 1.0, 0.0, cx - cy, cy + cx] } else { [0.0, 1.0, -1.0, 0.0, cx + cy, cy - cx] };
        self.aplicar_afim(pagina, objeto, &mut analise, afim)
    }

    /// Põe `afim` (no espaço da página) em volta do desenho da imagem, com o recorte junto.
    fn aplicar_afim(&mut self, pagina: u32, objeto: usize, analise: &mut Analise, afim: crate::objetos::Matriz) -> Result<(), String> {
        let lugar = &analise.lugares[objeto];
        let (inicio, fim, ctm) = match bloco_do_recorte(&analise.ops, lugar.insercao, lugar.fim) {
            Some((i, f)) => (i, f, ctm_em(&analise.ops, i)),
            None => (lugar.insercao, lugar.fim, lugar.matriz),
        };
        // Mesma conta do mover_objetos, com a afim no lugar do deslocamento.
        let m = mult(mult(ctm, afim), inversa(ctm).ok_or("A imagem tem tamanho zero.")?);
        analise.ops.insert(fim, Operation::new("Q", vec![]));
        analise.ops.splice(inicio..inicio, [Operation::new("q", vec![]), Operation::new("cm", m.iter().map(|&v| Object::Real(v)).collect())]);
        self.gravar_conteudo(pagina, &analise.ops, analise.fora.as_ref())
    }

    /// Corta a imagem: `corte` = quanto sai de cada lado (esquerda, direita, topo, base),
    /// em fração da imagem (0 a 1). O que sai fica escondido, não apagado.
    pub fn cortar_imagem(&mut self, pagina: u32, objeto: usize, corte: [f32; 4]) -> Result<(), String> {
        let [e, d, t, b] = corte.map(|v| v.clamp(0.0, 1.0));
        if e + d >= 0.98 || t + b >= 0.98 { return Err("O corte não deixa sobrar imagem.".into()); }
        let mut analise = self.imagem_da_pagina(pagina, objeto)?;
        let lugar = &analise.lugares[objeto];
        let (i, f) = (lugar.insercao, lugar.fim);
        let r = |v: f32| Object::Real(v);
        // No ponto do `Do` o espaço é o da imagem (0..1), então o retângulo é a fração que fica.
        analise.ops.insert(f, Operation::new("Q", vec![]));
        analise.ops.splice(i..i, [
            Operation::new("q", vec![]),
            Operation::new("re", vec![r(e), r(b), r(1.0 - e - d), r(1.0 - t - b)]),
            Operation::new("W", vec![]), Operation::new("n", vec![]),
        ]);
        self.gravar_conteudo(pagina, &analise.ops, analise.fora.as_ref())
    }

    fn id_da_imagem(&self, pagina: u32, analise: &Analise, objeto: usize) -> Result<lopdf::ObjectId, String> {
        let op = &analise.ops[analise.lugares[objeto].insercao];
        let nome = op.operands.first().and_then(|o| o.as_name().ok()).ok_or("Imagem sem nome no conteúdo.")?;
        let (_, xobjetos) = self.recursos(self.id_pagina(pagina)?);
        xobjetos.get(nome).copied().ok_or_else(|| "A imagem não está nos recursos da página.".into())
    }

    /// Troca a imagem por outra de `l × a` pixels, centrada na mesma caixa sem distorcer.
    /// Se a mesma imagem aparece em outras páginas, troca lá também.
    pub fn trocar_imagem(&mut self, pagina: u32, objeto: usize, imagem: ImagemNova, l: u32, a: u32) -> Result<(), String> {
        let analise = self.imagem_da_pagina(pagina, objeto)?;
        let xid = self.id_da_imagem(pagina, &analise, objeto)?;
        let c = analise.objetos[objeto].caixa;
        let novo = self.objeto_imagem(imagem)?;
        let fluxo = self.documento.objects.remove(&novo).ok_or("Imagem nova não gravada.")?;
        self.documento.objects.insert(xid, fluxo);
        let (cl, ca) = (c[2] - c[0], c[3] - c[1]);
        let s = (cl / l.max(1) as f32).min(ca / a.max(1) as f32);
        let (w, h) = (l as f32 * s, a as f32 * s);
        let (x, y) = (c[0] + (cl - w) / 2.0, c[1] + (ca - h) / 2.0);
        if (w - cl).abs() < 0.5 && (h - ca).abs() < 0.5 { self.modificado = true; return Ok(()); }
        self.redimensionar_imagem(pagina, objeto, [x, y, x + w, y + h])
    }

    /// Brilho (-1 a 1, 0 = como está) e contraste (0 a 3, 1 = como está) pelo /Decode da
    /// imagem: o leitor aplica na hora de desenhar, os pixels não mudam e (0, 1) volta ao original.
    pub fn ajustar_imagem(&mut self, pagina: u32, objeto: usize, brilho: f32, contraste: f32) -> Result<(), String> {
        let analise = self.imagem_da_pagina(pagina, objeto)?;
        let xid = self.id_da_imagem(pagina, &analise, objeto)?;
        let dict = &mut self.documento.get_object_mut(xid).and_then(Object::as_stream_mut).map_err(|e| e.to_string())?.dict;
        let espaco = dict.get(b"ColorSpace").ok().and_then(|o| o.as_name().ok()).unwrap_or(b"");
        let canais = match espaco { b"DeviceGray" | b"CalGray" => 1, b"DeviceRGB" | b"CalRGB" => 3,
            _ => return Err("Brilho e contraste valem para imagens em cinza ou RGB.".into()) };
        if dict.get(b"ImageMask").and_then(Object::as_bool).unwrap_or(false) { return Err("Máscara não tem brilho nem contraste.".into()); }
        // Escaneado guardado invertido (/Decode [1 0], comum em 1 bit): a inversão fica, senão a página vira negativo.
        let invertida = dict.get(b"Decode").and_then(Object::as_array).ok()
            .and_then(|v| Some(v.first()?.as_float().ok()? > v.get(1)?.as_float().ok()?)).unwrap_or(false);
        if brilho.abs() < 1e-3 && (contraste - 1.0).abs() < 1e-3 && !invertida { dict.remove(b"Decode"); } else {
            let (d0, d1) = (0.5 - 0.5 * contraste + brilho, 0.5 + 0.5 * contraste + brilho);
            let (d0, d1) = if invertida { (d1, d0) } else { (d0, d1) };
            dict.set("Decode", (0..canais).flat_map(|_| [Object::Real(d0), Object::Real(d1)]).collect::<Vec<_>>());
        }
        self.modificado = true;
        Ok(())
    }

    /// Brilho e contraste atuais (lidos do /Decode), para o painel começar deles.
    pub fn ajuste_da_imagem(&self, pagina: u32, objeto: usize) -> (f32, f32) {
        let Ok(analise) = self.imagem_da_pagina(pagina, objeto) else { return (0.0, 1.0) };
        let Ok(xid) = self.id_da_imagem(pagina, &analise, objeto) else { return (0.0, 1.0) };
        let d: Vec<f32> = self.documento.get_object(xid).and_then(Object::as_stream).ok()
            .and_then(|s| s.dict.get(b"Decode").ok()?.as_array().ok().cloned())
            .map(|v| v.iter().filter_map(|o| o.as_float().ok()).collect()).unwrap_or_default();
        if d.len() < 2 { return (0.0, 1.0); }
        // Sem o sinal: o invertido guardado no arquivo não é contraste negativo (o painel vai de 0,2 a 2,5).
        let contraste = (d[1] - d[0]).abs();
        ((d[0] + d[1]) / 2.0 - 0.5, contraste)
    }
}

fn juntar_referencias(o: &Object, ids: &mut Vec<lopdf::ObjectId>) {
    match o {
        Object::Reference(id) => ids.push(*id),
        Object::Array(a) => a.iter().for_each(|x| juntar_referencias(x, ids)),
        Object::Dictionary(d) => d.iter().for_each(|(_, x)| juntar_referencias(x, ids)),
        Object::Stream(s) => s.dict.iter().for_each(|(_, x)| juntar_referencias(x, ids)),
        _ => {}
    }
}

#[cfg(test)]
mod testes {
    use crate::objetos::testes::pdf_com;
    use crate::inserir::ImagemNova;

    fn caixa(pdf: &crate::DocumentoPdf) -> [f32; 4] { pdf.objetos(1).unwrap()[0].caixa }
    fn perto(a: [f32; 4], b: [f32; 4]) -> bool { a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.05) }

    #[test]
    fn redimensiona_corta_troca_e_ajusta() {
        let mut pdf = pdf_com("q 50 0 0 40 300 500 cm /Im1 Do Q");
        assert!(perto(caixa(&pdf), [300.0, 500.0, 350.0, 540.0]));
        pdf.redimensionar_imagem(1, 0, [100.0, 100.0, 200.0, 180.0]).unwrap();
        assert!(perto(caixa(&pdf), [100.0, 100.0, 200.0, 180.0]), "{:?}", caixa(&pdf));
        // Cortar e depois mover: o recorte anda junto.
        pdf.cortar_imagem(1, 0, [0.5, 0.0, 0.0, 0.0]).unwrap();
        pdf.mover_objetos(1, &[0], 10.0, 0.0).unwrap();
        pdf.redimensionar_imagem(1, 0, [0.0, 0.0, 50.0, 40.0]).unwrap();
        assert!(perto(caixa(&pdf), [0.0, 0.0, 50.0, 40.0]), "{:?}", caixa(&pdf));
        // Brilho/contraste vão e voltam.
        pdf.ajustar_imagem(1, 0, 0.2, 1.5).unwrap();
        let (b, c) = pdf.ajuste_da_imagem(1, 0);
        assert!((b - 0.2).abs() < 1e-4 && (c - 1.5).abs() < 1e-4);
        pdf.ajustar_imagem(1, 0, 0.0, 1.0).unwrap();
        assert_eq!(pdf.ajuste_da_imagem(1, 0), (0.0, 1.0));
        // Imagem 4×1 numa caixa 50×40: fica 50×12,5 centrada.
        pdf.trocar_imagem(1, 0, ImagemNova::Pixels { largura: 4, altura: 1, rgb: vec![9; 12], alfa: None }, 4, 1).unwrap();
        let pdf = crate::DocumentoPdf::de_bytes(&pdf.serializar().unwrap(), None).unwrap();
        assert!(perto(caixa(&pdf), [0.0, 13.75, 50.0, 26.25]), "{:?}", caixa(&pdf));
        assert!(matches!(pdf.objetos(1).unwrap()[0].tipo, crate::TipoObjeto::Imagem { largura: 4, altura: 1 }));
    }

    #[test]
    fn escaneado_invertido_continua_invertido_ao_ajustar() {
        let mut pdf = pdf_com("q 50 0 0 40 300 500 cm /Im1 Do Q");
        let im = pdf.documento.objects.iter().find(|(_, o)| o.as_stream().is_ok_and(|s| s.dict.get(b"Subtype").and_then(lopdf::Object::as_name).ok() == Some(b"Image"))).map(|(k, _)| *k).unwrap();
        let decode = |p: &crate::DocumentoPdf| -> Vec<f32> { p.documento.get_object(im).unwrap().as_stream().unwrap().dict.get(b"Decode").unwrap().as_array().unwrap().iter().map(|o| o.as_float().unwrap()).collect() };
        pdf.documento.get_object_mut(im).unwrap().as_stream_mut().unwrap().dict.set("Decode", vec![1.into(), 0.into()]);
        assert_eq!(pdf.ajuste_da_imagem(1, 0), (0.0, 1.0), "o painel começa do normal, não de contraste −1");
        pdf.ajustar_imagem(1, 0, 0.1, 1.2).unwrap();
        let d = decode(&pdf);
        assert!(d[0] > d[1], "continua invertido: {d:?}");
        pdf.ajustar_imagem(1, 0, 0.0, 1.0).unwrap();
        assert_eq!(decode(&pdf), [1.0, 0.0], "\"Original\" volta ao invertido do arquivo");
    }

    #[test]
    fn foto_do_objeto_traz_os_pixels_originais() {
        let mut pdf = pdf_com("BT ET");
        pdf.inserir_imagem(1, [10.0, 10.0, 210.0, 110.0], ImagemNova::Pixels { largura: 2, altura: 1, rgb: vec![255, 0, 0, 0, 0, 255], alfa: None }).unwrap();
        let k = pdf.objetos(1).unwrap().iter().position(|o| matches!(o.tipo, crate::TipoObjeto::Imagem { .. })).unwrap();
        let f = pdf.foto_do_objeto(1, k).unwrap();
        assert_eq!((f.largura, f.altura, f.componentes, f.jpeg, f.dados), (2, 1, 3, false, vec![255, 0, 0, 0, 0, 255]), "sem a escala da página");
        assert!(pdf.foto_do_objeto(1, k + 9).is_err());
        // Com transparência (/SMask por referência): sai a foto, opaca, só com o que ela aponta.
        pdf.inserir_imagem(1, [10.0, 200.0, 210.0, 300.0], ImagemNova::Pixels { largura: 1, altura: 1, rgb: vec![0, 255, 0], alfa: Some(vec![128]) }).unwrap();
        let k = pdf.objetos(1).unwrap().iter().rposition(|o| matches!(o.tipo, crate::TipoObjeto::Imagem { .. })).unwrap();
        assert_eq!(pdf.foto_do_objeto_para_ler(1, k).unwrap()().unwrap().dados, vec![0, 255, 0]);
    }

    #[test]
    fn gira_a_imagem_no_centro_e_volta() {
        let mut pdf = pdf_com("q 50 0 0 40 300 500 cm /Im1 Do Q");
        pdf.girar_imagem(1, 0, true).unwrap();
        // 50×40 com centro (325, 520) vira 40×50 no mesmo centro.
        assert!(perto(caixa(&pdf), [305.0, 495.0, 345.0, 545.0]), "{:?}", caixa(&pdf));
        pdf.girar_imagem(1, 0, false).unwrap();
        assert!(perto(caixa(&pdf), [300.0, 500.0, 350.0, 540.0]), "{:?}", caixa(&pdf));
    }
}
