//! Painel Comparar: o documento aberto (versão nova) contra outro PDF (a antiga).
//! "Texto" lista o que saiu e o que entrou, com a página de cada lado; "Sobrepor" mostra a
//! página atual das duas por cima uma da outra (vermelho só na antiga, azul só na nova).
//! O motor está em `featherpdf_core::comparar_texto`/`sobrepor`.

use std::path::PathBuf;

use feather_ui::{dialogo as dlg, tema};
use featherpdf_core::{Mudanca, Trecho};
use featherpdf_io::Visualizador;

use pelicano::*;
use pelicano::column;
use crate::compat::*;
use crate::{App, Msg, Painel};

#[derive(Debug, Clone)]
pub enum Cmp {
    Abrir,
    Escolher,
    Escolhido(Option<PathBuf>),
    /// Caminho, bytes da antiga (o desenhador nasce na thread da janela) e as diferenças.
    /// O primeiro número é o documento do pedido: chegando depois de trocar de aba, é jogado fora.
    Lido(u64, Result<(PathBuf, Vec<u8>, Vec<Trecho>), String>),
    Modo(bool),
    Sobrepor,
    Sobreposta(u64, u32, Result<(u32, u32, Vec<u8>, (i32, i32)), String>),
    /// Pede onde gravar o relatório da comparação em PDF.
    Relatorio,
    RelatorioPara(Option<PathBuf>),
}

/// O relatório da comparação em texto: cada mudança com a página da versão nova; texto trocado (saiu
/// seguido de entrou) vira um item com o antes e o depois, como no painel.
pub(crate) fn relatorio(nova: &str, antiga: &str, trechos: &[Trecho]) -> String {
    let mut s = trf!("Comparação: {nova} (nova) contra {antiga} (antiga)");
    s.push_str("\n\n");
    let mut n = 0;
    let mut i = 0;
    while i < trechos.len() {
        let t = &trechos[i];
        i += 1;
        if t.mudanca == Mudanca::Igual { continue; }
        // Página da nova; sem ela (texto que saiu), a da antiga, dita como tal.
        let pagina = |x: &Trecho| match (x.pagina_nova, x.pagina_antiga) {
            (Some(p), _) => format!(" (p. {p})"),
            (None, Some(p)) => trf!(" (p. {p} da antiga)"),
            _ => String::new(),
        };
        n += 1;
        match trechos.get(i).filter(|x| t.mudanca == Mudanca::Saiu && x.mudanca == Mudanca::Entrou && !x.texto.trim().is_empty()) {
            Some(novo) => {
                i += 1;
                s.push_str(&format!("{n}. {}{}\n   {}: {}\n   {}: {}\n\n", tr("Trocado"), pagina(novo), tr("antes"), t.texto.trim(), tr("depois"), novo.texto.trim()));
            }
            // Mudança só de espaços: não vira item.
            None if t.texto.trim().is_empty() => { n -= 1; }
            None => {
                let rotulo = if t.mudanca == Mudanca::Saiu { tr("Saiu") } else { tr("Entrou") };
                s.push_str(&format!("{n}. {rotulo}{}\n   {}\n\n", pagina(t), t.texto.trim()));
            }
        }
    }
    if n == 0 { s.push_str(tr("O texto é o mesmo nas duas versões.")); s.push('\n'); }
    s
}

#[cfg(test)]
mod testes {
    use featherpdf_core::{Mudanca, Trecho};
    #[test]
    fn relatorio_junta_trocado_e_conta_as_mudancas() {
        let t = |m, x: &str, p| Trecho { mudanca: m, texto: x.into(), pagina_antiga: Some(p), pagina_nova: Some(p) };
        let r = super::relatorio("nova.pdf", "velha.pdf", &[t(Mudanca::Igual, "O prazo é de", 1), t(Mudanca::Saiu, "30 dias", 1),
            t(Mudanca::Entrou, "60 dias", 1), t(Mudanca::Igual, "corridos.", 1), t(Mudanca::Entrou, "Nova cláusula.", 2)]);
        assert!(r.contains("1. Trocado (p. 1)") && r.contains("antes: 30 dias") && r.contains("depois: 60 dias"), "{r}");
        assert!(r.contains("2. Entrou (p. 2)") && !r.contains("3."), "{r}");
        assert!(super::relatorio("a", "b", &[t(Mudanca::Igual, "x", 1)]).contains("mesmo"));
        let saiu = Trecho { mudanca: Mudanca::Saiu, texto: "Multa.".into(), pagina_antiga: Some(4), pagina_nova: None };
        let r = super::relatorio("a", "b", &[saiu, t(Mudanca::Entrou, "  ", 1)]);
        assert!(r.contains("(p. 4 da antiga)") && !r.contains("2."), "{r}");
    }
}

#[derive(Default)]
pub struct Comparacao {
    pub outro: Option<(PathBuf, Visualizador)>,
    pub trechos: Vec<Trecho>,
    /// `true`: sobrepor; `false`: texto.
    pub sobrepor: bool,
    pub imagem: Option<(u32, Image, (i32, i32))>,
    pub lendo: bool,
}

impl App {
    /// Compara o documento aberto com a versão antiga que `abrir` lê (fora da thread da janela); `rotulo`
    /// é o nome mostrado. Usado pelo Escolher e pelo painel Versões.
    pub fn comparar_com(&mut self, rotulo: PathBuf, abrir: impl FnOnce() -> Result<featherpdf_core::DocumentoPdf, String> + Send + 'static) -> Task<Msg> {
        let Some(a) = &self.aberto else { return Task::none() };
        let (nova, id) = (a.pdf.clone(), a.id);
        self.comparar.lendo = true;
        self.status = tr("Comparando…").into();
        Task::perform(async move {
            tokio::task::spawn_blocking(move || {
                let antiga = abrir()?;
                let trechos = featherpdf_core::comparar_texto(&antiga, &nova);
                Ok((rotulo, antiga.serializar()?, trechos))
            }).await.unwrap_or_else(|e| Err(e.to_string()))
        }, move |r| Msg::Comparar(Cmp::Lido(id, r)))
    }

    pub fn update_comparar(&mut self, m: Cmp) -> Task<Msg> {
        match m {
            Cmp::Abrir => {
                self.painel = if self.painel == Some(Painel::Comparar) { None } else { Some(Painel::Comparar) };
                if self.painel.is_some() && self.comparar.outro.is_none() { return self.update_comparar(Cmp::Escolher); }
            }
            Cmp::Escolher => return Task::perform(async {
                rfd::AsyncFileDialog::new().set_title(tr("Versão antiga para comparar")).add_filter("PDF", &["pdf", "PDF"]).pick_file().await.map(|h| h.path().to_path_buf())
            }, |p| Msg::Comparar(Cmp::Escolhido(p))),
            Cmp::Escolhido(None) => {}
            Cmp::Escolhido(Some(p)) => return self.comparar_com(p.clone(), move || featherpdf_io::abrir(&p)),
            Cmp::Lido(id, _) if Some(id) != self.id_aberto() => self.comparar.lendo = false,
            Cmp::Sobreposta(id, _, _) if Some(id) != self.id_aberto() => {}
            Cmp::Lido(_, r) => {
                self.comparar.lendo = false;
                match r {
                    Ok((p, bytes, trechos)) => {
                        let vis = match Visualizador::novo(bytes) { Ok(v) => v, Err(e) => { self.status = e; return Task::none() } };
                        let (saiu, entrou) = (trechos.iter().filter(|t| t.mudanca == Mudanca::Saiu).count(), trechos.iter().filter(|t| t.mudanca == Mudanca::Entrou).count());
                        self.status = trf!("{saiu} trecho(s) saíram e {entrou} entraram em relação a {}.", p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()));
                        self.comparar.outro = Some((p, vis));
                        self.comparar.trechos = trechos;
                        self.comparar.imagem = None;
                        if self.comparar.sobrepor { return self.update_comparar(Cmp::Sobrepor); }
                    }
                    Err(e) => self.status = e,
                }
            }
            Cmp::Relatorio => {
                let nome = self.nome_documento().unwrap_or_else(|| "documento.pdf".into());
                let sugestao = format!("{} - comparação.pdf", nome.strip_suffix(".pdf").unwrap_or(&nome));
                return Task::perform(async move {
                    rfd::AsyncFileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(sugestao).save_file().await.map(|h| h.path().to_path_buf())
                }, |d| Msg::Comparar(Cmp::RelatorioPara(d)));
            }
            Cmp::RelatorioPara(None) => {}
            Cmp::RelatorioPara(Some(destino)) => {
                let (Some(a), Some((caminho, _))) = (self.aberto.as_ref(), self.comparar.outro.as_ref()) else { return Task::none() };
                // Destino igual a um dos dois arquivos apagaria o documento: recusa (caminhos canônicos: link e "./").
                let real = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
                let alvo = real(&destino);
                if a.pdf.origem().is_some_and(|o| real(o) == alvo) || real(caminho) == alvo {
                    self.status = tr("Escolha outro nome: o relatório não pode ficar por cima de um dos documentos comparados.").into();
                    return Task::none();
                }
                let antiga = caminho.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                let texto = relatorio(&self.nome_documento().unwrap_or_default(), &antiga, &self.comparar.trechos);
                let feito = featherpdf_io::criar_a4().and_then(|mut pdf| { pdf.escrever_texto_corrido(&texto)?; pdf.serializar() })
                    .and_then(|b| featherpdf_io::gravar_atomico(&destino, &b));
                match feito {
                    Ok(()) => self.avisar_salvo(trf!("Relatório da comparação salvo em {}", destino.display()), destino),
                    Err(e) => self.status = trf!("Não consegui gravar o relatório: {e}"),
                }
            }
            Cmp::Modo(s) => { self.comparar.sobrepor = s; if s { return self.update_comparar(Cmp::Sobrepor); } }
            Cmp::Sobrepor => {
                let (Some(a), Some((_, outro))) = (&self.aberto, &self.comparar.outro) else { return Task::none() };
                let (nova, antiga, pagina, id) = (a.vis.clone(), outro.clone(), self.pagina, a.id);
                if pagina > antiga.total_paginas() { self.comparar.imagem = None; self.status = trf!("A versão antiga não tem a página {pagina}."); return Task::none(); }
                return Task::perform(async move {
                    tokio::task::spawn_blocking(move || {
                        // A mesma escala para as duas: a largura da nova em 900 px.
                        let (l, _) = *nova.tamanhos().get(pagina as usize - 1).ok_or(tr("Página fora do documento."))?;
                        let escala = 900.0 / l.max(1.0);
                        let b = nova.desenhar(pagina, escala)?;
                        let a = antiga.desenhar(pagina, escala)?;
                        // Recorta a antiga no tamanho da nova (páginas de tamanho diferente ficam alinhadas no canto).
                        let mut a2 = vec![255u8; (b.largura * b.altura * 4) as usize];
                        for y in 0..b.altura.min(a.altura) {
                            let n = (b.largura.min(a.largura) * 4) as usize;
                            let (o, d) = ((y * a.largura * 4) as usize, (y * b.largura * 4) as usize);
                            a2[d..d + n].copy_from_slice(&a.rgba[o..o + n]);
                        }
                        let (img, desl) = featherpdf_core::sobrepor(&a2, &b.rgba, b.largura, b.altura);
                        Ok((b.largura, b.altura, img, desl))
                    }).await.unwrap_or_else(|e| Err(e.to_string()))
                }, move |r| Msg::Comparar(Cmp::Sobreposta(id, pagina, r)));
            }
            Cmp::Sobreposta(_, p, Ok((l, h, img, d))) => self.comparar.imagem = Some((p, imagem_rgba(l, h, img), d)),
            Cmp::Sobreposta(_, _, Err(e)) => self.status = e,
        }
        Task::none()
    }

    pub fn painel_comparar(&self) -> Element<'_, Msg> {
        let muted = tema::COR_TEXTO_MUTED();
        let c = &self.comparar;
        let Some((caminho, _)) = &c.outro else {
            return column![
                text(if c.lendo { tr("Comparando…") } else { tr("Escolha a versão antiga do mesmo documento. O aberto é tratado como a nova.") }).size(13).color(muted),
                button(text(tr("Escolher a versão antiga…")).size(13)).padding([6, 12]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Comparar(Cmp::Escolher)),
            ].spacing(10).into();
        };
        let modo = |rotulo: &'static str, s: bool| button(text(rotulo).size(12).center()).width(Length::FILL).padding([5, 4])
            .style(tema::estilo_botao_pequeno(c.sobrepor == s)).on_press(Msg::Comparar(Cmp::Modo(s)));
        let nome = caminho.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let mut corpo = column![
            row![text(trf!("Contra: {nome}")).size(12).color(muted).width(Length::FILL),
                button(text(tr("Trocar")).size(12)).padding([2, 8]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Comparar(Cmp::Escolher))].align_y(Align::Center),
            row![modo(tr("Texto"), false), modo(tr("Sobrepor"), true)].spacing(4),
        ].spacing(10);
        if c.sobrepor {
            let legenda = |cor: Color, t: &'static str| row![container(Space::new(10, 10)).style(move |_| Style { background: Some(Background::Color(cor)), ..Default::default() }), text(t).size(11.5)].spacing(4).align_y(Align::Center);
            corpo = corpo.push(row![legenda(Color::rgb8(0xd0, 0x30, 0x30), tr("só na antiga")), legenda(Color::rgb8(0x30, 0x50, 0xd0), tr("só na nova")), legenda(Color::rgb8(0x60, 0x60, 0x60), tr("igual"))].spacing(10));
            match &c.imagem {
                Some((p, h, d)) if *p == self.pagina => {
                    corpo = corpo.push(image(h.clone()).width(Length::FILL));
                    if *d != (0, 0) { corpo = corpo.push(text(trf!("A nova foi alinhada {} px na horizontal e {} px na vertical.", d.0, d.1)).size(11.5).color(muted)); }
                }
                _ => corpo = corpo.push(button(text(trf!("Sobrepor a página {}", self.pagina)).size(12)).padding([5, 10]).width(Length::FILL)
                    .style(tema::estilo_botao_pequeno(false)).on_press(Msg::Comparar(Cmp::Sobrepor))),
            }
        } else {
            let mudancas: Vec<(usize, &Trecho)> = c.trechos.iter().enumerate().filter(|(_, t)| t.mudanca != Mudanca::Igual).collect();
            if mudancas.is_empty() { corpo = corpo.push(dlg::aviso("circle-check", tr("O texto é o mesmo nas duas versões."))); }
            else {
                corpo = corpo.push(row![Space::with_width(Length::FILL), button(text(tr("Relatório PDF…")).size(12)).padding([3, 8])
                    .style(tema::estilo_botao_pequeno(false)).on_press(Msg::Comparar(Cmp::Relatorio))]);
            }
            let corte = |t: &str| { let mut s: String = t.chars().take(240).collect(); if t.chars().count() > 240 { s.push('…'); } s };
            let (vermelho, verde) = (crate::inicio::texto_escuro(Color::rgb8(0x8f, 0x22, 0x19)), crate::inicio::texto_escuro(Color::rgb8(0x1e, 0x5c, 0x35)));
            let mut pular = None;
            for (i, t) in mudancas.into_iter().take(300) {
                if pular == Some(i) { continue; }
                // Saiu logo seguido de Entrou no mesmo lugar: é texto trocado, um cartão com o antes e o depois.
                let trocado = (t.mudanca == Mudanca::Saiu).then(|| c.trechos.get(i + 1)).flatten().filter(|n| n.mudanca == Mudanca::Entrou);
                let (cor, fundo, rotulo) = match (t.mudanca, trocado.is_some()) {
                    (_, true) => (Color::rgb8(0x8a, 0x5a, 0x00), Color::rgb8(0xfb, 0xf3, 0xdc), tr("Trocado")),
                    (Mudanca::Saiu, _) => (Color::rgb8(0x8f, 0x22, 0x19), Color::rgb8(0xfd, 0xec, 0xeb), tr("Saiu")),
                    _ => (Color::rgb8(0x1e, 0x5c, 0x35), Color::rgb8(0xe6, 0xf1, 0xea), tr("Entrou")),
                };
                let (cor, fundo) = (crate::inicio::texto_escuro(cor), crate::inicio::fundo_claro(fundo));
                // Um pouco do texto igual em volta, para achar o lugar.
                let antes = c.trechos[..i].iter().rev().find(|x| x.mudanca == Mudanca::Igual).map(|x| x.texto.split(' ').rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ")).unwrap_or_default();
                let pagina = trocado.and_then(|n| n.pagina_nova).or(t.pagina_nova).or_else(|| c.trechos[..i].iter().rev().find_map(|x| x.pagina_nova)).unwrap_or(1);
                let mut cartao = column![
                    row![text(rotulo).size(11).color(cor), Space::with_width(Length::FILL), text(trf!("p. {pagina}")).size(11).color(muted)],
                    text(format!("…{antes}")).size(11.5).color(muted),
                ].spacing(2);
                cartao = match trocado {
                    Some(n) => {
                        pular = Some(i + 1);
                        cartao.push(text(trf!("antes: {}", corte(&t.texto))).size(12.5).color(vermelho))
                            .push(text(trf!("depois: {}", corte(&n.texto))).size(12.5).color(verde))
                    }
                    None => cartao.push(text(corte(&t.texto)).size(12.5).color(cor)),
                };
                corpo = corpo.push(button(cartao).width(Length::FILL).padding([6, 8]).style(move |_, _| Style {
                    background: Some(Background::Color(fundo)), border: Border { radius: [6.0; 4], ..Border::default() }, ..Default::default()
                }).on_press(Msg::IrPagina(pagina)));
            }
        }
        scrollable(corpo.padding([0, 4])).height(Length::FILL).into()
    }
}
