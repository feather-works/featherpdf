//! Painel Comentários: a lista em conversas (comentário e respostas, com autor e data),
//! responder, marcar estado de revisão (aceito, rejeitado, concluído), filtrar e levar a
//! lista para o FeatherSheet (CSV). O motor está em `featherpdf_core::revisao`.

use std::path::PathBuf;

use feather_ui::{icones as ic, tema};
use featherpdf_core::{comentarios_csv, estado_atual, nome_estado, Anotacao, ESTADOS};

use pelicano::*;
use pelicano::column;
use crate::compat::*;
use crate::{App, Msg};

/// Cores para trocar a de um comentário: amarelo, vermelho, azul, verde, preto.
const CORES_COMENTARIO: [[f32; 3]; 5] = [[1.0, 0.85, 0.2], [0.85, 0.15, 0.13], [0.1, 0.35, 0.85], [0.13, 0.55, 0.27], [0.0, 0.0, 0.0]];

/// Quantos comentários o painel monta de cada vez (a altura de cada cartão varia: `virtual_list` não serve).
pub(crate) const LOTE: usize = 100;

/// Filtro por estado: todos, só os sem estado (abertos) ou um estado do PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FiltroEstado { #[default] Todos, Abertos, Estado(&'static str) }

#[derive(Debug, Clone, Default)]
pub struct Revisao {
    pub filtro: String,
    pub estado: FiltroEstado,
    /// Comentário (página, índice) com a caixa de resposta aberta, e o texto.
    pub respondendo: Option<((u32, usize), String)>,
    /// A caixa aberta edita o texto do próprio comentário em vez de responder.
    pub editando: bool,
    /// Quantos comentários aparecem além do primeiro lote ("Mostrar mais").
    pub a_mais: usize,
}

#[derive(Debug, Clone)]
pub enum Rv {
    Filtro(String),
    Estado(FiltroEstado),
    /// Mostra o próximo lote da lista.
    MostrarMais,
    Responder(u32, usize),
    /// Editar o texto do comentário (página, índice, texto atual).
    Editar(u32, usize, String),
    Texto(String),
    Enviar,
    Cancelar,
    Marcar(u32, usize, &'static str),
    /// Opacidade do comentário (página, índice, 0,1 a 1).
    Opacidade(u32, usize, f32),
    /// Cor (RGB 0–1) e espessura (só traço à mão) do comentário.
    Cor(u32, usize, [f32; 3], Option<f32>),
    Exportar,
    ExportarPara(Option<PathBuf>),
    /// Resumo dos comentários num PDF novo, para imprimir ou mandar (Acrobat: "Imprimir resumo").
    Resumo,
    ResumoPara(Option<PathBuf>),
    ParaSheet,
    /// Alt+↓ / Alt+↑: a próxima (`true`) ou a anterior página com comentário.
    Vizinho(bool),
    /// O texto do comentário (no realce, o trecho marcado) vai para a área de transferência.
    CopiarTexto(String),
}

pub fn id_resposta() -> &'static str { "comentario-resposta" }

fn autor() -> String {
    std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default()
}

/// O comentário (ou alguma resposta dele) contém o texto do filtro.
fn combina(lista: &[Anotacao], a: &Anotacao, filtro: &str) -> bool {
    let tem = |x: &Anotacao| [x.tipo, tr(x.tipo), &x.autor, &x.texto].iter().any(|t| feather_ui::ajuda::normalizar(t).contains(filtro));
    filtro.is_empty() || tem(a) || lista.iter().any(|r| r.pagina == a.pagina && r.responde_a == Some(a.indice) && tem(r))
}

fn nome_do_doc(n: &Option<String>) -> String { n.clone().unwrap_or_else(|| "documento.pdf".into()) }

/// O texto do resumo: cada comentário com página, tipo, autor, data, estado e respostas.
pub fn resumo(nome: &str, lista: &[Anotacao]) -> String {
    let mut t = format!("Resumo dos comentários\n{nome}\n\n");
    let principais: Vec<&Anotacao> = lista.iter().filter(|a| a.responde_a.is_none()).collect();
    if principais.is_empty() { t.push_str("O documento não tem comentários.\n"); return t; }
    for a in &principais {
        let mut cab = format!("Página {} · {}", a.pagina, a.tipo);
        for x in [a.autor.as_str(), a.data.as_str()] { if !x.is_empty() { cab.push_str(" · "); cab.push_str(x); } }
        if let Some(e) = estado_atual(lista, a) { cab.push_str(&format!(" · {}", nome_estado(e))); }
        t.push_str(&cab); t.push('\n');
        if !a.texto.is_empty() { t.push_str(&format!("    {}\n", a.texto.replace('\n', "\n    "))); }
        for r in lista.iter().filter(|x| x.pagina == a.pagina && x.responde_a == Some(a.indice) && x.estado.is_none()) {
            let quem = if r.autor.is_empty() { "Resposta".to_string() } else { r.autor.clone() };
            t.push_str(&format!("    ↳ {quem}: {}\n", r.texto.replace('\n', " ")));
        }
        t.push('\n');
    }
    t
}

impl App {
    pub fn update_revisao(&mut self, m: Rv) -> Task<Msg> {
        let r = &mut self.revisao;
        match m {
            Rv::Filtro(t) => { r.filtro = t; r.a_mais = 0; }
            Rv::MostrarMais => r.a_mais += LOTE,
            Rv::CopiarTexto(t) => { self.status = tr("Texto do comentário copiado.").into(); return Task::write_clipboard(t); }
            Rv::Vizinho(frente) => return match self.pagina_com_comentario(frente) {
                Some(p) => self.update_interno(Msg::IrPagina(p)),
                None => { self.status = tr(if frente { "Nenhum comentário depois desta página." } else { "Nenhum comentário antes desta página." }).into(); Task::none() }
            },
            Rv::Estado(e) => { r.estado = e; r.a_mais = 0; }
            Rv::Responder(p, i) => { r.respondendo = Some(((p, i), String::new())); r.editando = false; return crate::focar(id_resposta()); }
            Rv::Editar(p, i, atual) => { r.respondendo = Some(((p, i), atual)); r.editando = true; return crate::focar(id_resposta()); }
            Rv::Texto(t) => if let Some((_, v)) = &mut r.respondendo { *v = t },
            Rv::Cancelar => { r.respondendo = None; r.editando = false; }
            Rv::Enviar => {
                let Some(((p, i), texto)) = r.respondendo.take() else { return Task::none() };
                if std::mem::take(&mut r.editando) {
                    return self.editar(move |pdf| pdf.editar_comentario(p, i, &texto).map(|_| tr("Comentário alterado. Ctrl+Z desfaz.").into()));
                }
                let quem = autor();
                return self.editar(move |pdf| pdf.responder(p, i, &texto, &quem).map(|_| tr("Resposta gravada no comentário. Ctrl+Z desfaz.").into()));
            }
            Rv::Marcar(p, i, estado) => {
                let quem = autor();
                return self.editar(move |pdf| pdf.marcar_estado(p, i, estado, &quem)
                    .map(|_| if estado == "None" { tr("Estado removido.").into() } else { trf!("Marcado como {}.", tr(nome_estado(estado)).to_lowercase()) }));
            }
            Rv::Opacidade(p, i, v) => return self.editar(move |pdf| pdf.definir_opacidade(p, i, v)
                .map(|_| trf!("Comentário com {:.0}% de opacidade. Ctrl+Z desfaz.", v * 100.0))),
            Rv::Cor(p, i, cor, espessura) => return self.editar(move |pdf| pdf.definir_cor(p, i, cor, espessura)
                .map(|_| tr("Cor do comentário trocada. Ctrl+Z desfaz.").into())),
            Rv::Exportar => {
                let nome = self.nome_documento().unwrap_or_else(|| "documento.pdf".into());
                let sugestao = format!("{} - comentários.csv", nome.strip_suffix(".pdf").unwrap_or(&nome));
                return Task::perform(async move {
                    rfd::AsyncFileDialog::new().add_filter("CSV", &["csv"]).set_file_name(sugestao).save_file().await.map(|h| h.path().to_path_buf())
                }, |d| Msg::Rev(Rv::ExportarPara(d)));
            }
            Rv::ExportarPara(None) => {}
            Rv::ExportarPara(Some(destino)) => {
                let csv = self.aberto.as_ref().map(|a| comentarios_csv(&a.pdf.anotacoes())).unwrap_or_default();
                match featherpdf_io::gravar_atomico(&destino, csv.as_bytes()) {
                    Ok(()) => self.avisar_salvo(trf!("Comentários salvos em {}", destino.display()), destino),
                    Err(e) => self.status = trf!("Não consegui gravar a lista: {e}"),
                }
            }
            Rv::Resumo => {
                let nome = self.nome_documento().unwrap_or_else(|| "documento.pdf".into());
                let sugestao = format!("{} - resumo dos comentários.pdf", nome.strip_suffix(".pdf").unwrap_or(&nome));
                return Task::perform(async move {
                    rfd::AsyncFileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(sugestao).save_file().await.map(|h| h.path().to_path_buf())
                }, |d| Msg::Rev(Rv::ResumoPara(d)));
            }
            Rv::ResumoPara(None) => {}
            Rv::ResumoPara(Some(destino)) if self.recusar_aberto(&destino) => {}
            Rv::ResumoPara(Some(destino)) => {
                let Some(a) = self.aberto.as_ref() else { return Task::none() };
                let texto = resumo(&nome_do_doc(&self.nome_documento()), &a.pdf.anotacoes());
                let feito = featherpdf_io::criar_a4().and_then(|mut pdf| {
                    pdf.escrever_texto_corrido(&texto)?;
                    pdf.serializar()
                }).and_then(|b| featherpdf_io::gravar_atomico(&destino, &b));
                match feito {
                    Ok(()) => self.avisar_salvo(trf!("Resumo dos comentários salvo em {}", destino.display()), destino),
                    Err(e) => self.status = trf!("Não consegui gravar o resumo: {e}"),
                }
            }
            Rv::ParaSheet => {
                let csv = self.aberto.as_ref().map(|a| comentarios_csv(&a.pdf.anotacoes())).unwrap_or_default();
                let destino = crate::recentes::pasta_temporaria().map(|p| p.join("comentarios.csv"));
                self.status = destino.and_then(|destino| std::fs::write(&destino, csv).map(|_| destino)).map_err(|e| trf!("Não consegui gravar a lista: {e}"))
                    .and_then(|destino| crate::abrir_no("feathersheet", "FeatherSheet", &destino))
                    .map_or_else(|e| e, |_| tr("Lista de comentários aberta no FeatherSheet.").into());
            }
        }
        Task::none()
    }

    /// A página com comentário depois (ou antes) da atual; respostas e estados contam pela página do comentário.
    fn pagina_com_comentario(&self, frente: bool) -> Option<u32> {
        let paginas: std::collections::BTreeSet<u32> = self.aberto.as_ref()?.pdf.anotacoes().into_iter().map(|a| a.pagina).collect();
        if frente { paginas.range(self.pagina + 1..).next().copied() } else { paginas.range(..self.pagina).next_back().copied() }
    }

    pub fn painel_comentarios(&self) -> Element<'_, Msg> {
        let muted = tema::COR_TEXTO_MUTED();
        let r = &self.revisao;
        // shortcut: relê as anotações a cada desenho do painel (7 ms com 3000); guardar a lista se pesar.
        let lista = self.aberto.as_ref().map(|a| a.pdf.anotacoes()).unwrap_or_default();
        let filtro = feather_ui::ajuda::normalizar(&r.filtro);
        let principais: Vec<&Anotacao> = lista.iter().filter(|a| a.responde_a.is_none()).filter(|a| combina(&lista, a, &filtro))
            .filter(|a| match r.estado {
                FiltroEstado::Todos => true,
                FiltroEstado::Abertos => estado_atual(&lista, a).is_none(),
                FiltroEstado::Estado(e) => estado_atual(&lista, a) == Some(e),
            }).collect();

        let chip = |rotulo: &'static str, f: FiltroEstado| button(text(tr(rotulo)).size(11.5)).padding([3, 8])
            .style(tema::estilo_botao_pequeno(r.estado == f)).on_press(Msg::Rev(Rv::Estado(f)));
        let mut chips = row![chip("Todos", FiltroEstado::Todos), chip("Abertos", FiltroEstado::Abertos)].spacing(4);
        for (k, v) in ESTADOS.iter().take(3) { chips = chips.push(chip(v, FiltroEstado::Estado(k))); }
        let topo = column![
            text_input(tr("Filtrar por texto, autor ou tipo"), &r.filtro).on_input(|t| Msg::Rev(Rv::Filtro(t))).padding([5, 8]).size(13),
            chips.wrap(),
            row![
                text(trf!("{} de {}", principais.len(), lista.iter().filter(|a| a.responde_a.is_none()).count())).size(12).color(muted),
                button(text(tr("CSV…")).size(12)).padding([3, 8]).style(tema::estilo_botao_pequeno(false))
                    .on_press_maybe((!lista.is_empty()).then_some(Msg::Rev(Rv::Exportar))),
                button(text(tr("Resumo PDF…")).size(12)).padding([3, 8]).style(tema::estilo_botao_pequeno(false))
                    .on_press_maybe((!lista.is_empty()).then_some(Msg::Rev(Rv::Resumo))),
                button(text(tr("Para o FeatherSheet")).size(12)).padding([3, 8]).style(tema::estilo_botao_pequeno(false))
                    .on_press_maybe((!lista.is_empty()).then_some(Msg::Rev(Rv::ParaSheet))),
            ].spacing(4).align_y(Align::Center).wrap(),
        ].spacing(6);

        let mut col = column![].spacing(6);
        let mostrados = LOTE + r.a_mais;
        for a in principais.iter().take(mostrados) {
            let (pagina, indice) = (a.pagina, a.indice);
            let estado = estado_atual(&lista, a);
            let mut cab = row![text(tr(a.tipo)).size(12).color(muted)].spacing(6).align_y(Align::Center);
            if let Some(e) = estado {
                cab = cab.push(container(text(tr(nome_estado(e)).to_string()).size(10.5).color(tema::COR_AZUL_ACENTO())).padding([1, 6]).style(|_| Style {
                    border: Border { color: tema::COR_AZUL_ACENTO(), width: 1.0, radius: [8.0; 4] }, ..Default::default() }));
            }
            cab = cab.push(Space::with_width(Length::FILL)).push(text(trf!("p. {pagina}")).size(11).color(muted));
            let mut info = column![cab].spacing(2);
            if !a.texto.is_empty() { info = info.push(text(a.texto.clone()).size(13)); }
            let assinatura = [a.autor.as_str(), a.data.as_str()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" · ");
            if !assinatura.is_empty() { info = info.push(text(assinatura).size(11).color(muted)); }
            let mut cartao = column![row![
                button(info).padding(0).width(Length::FILL).style(tema::estilo_botao_pequeno(false)).on_press(Msg::IrPagina(pagina)),
                // O realce guarda o texto marcado: copia sem precisar selecionar de novo na página.
                button(ic::icone("copy", 13.0)).padding(3).style(tema::estilo_botao_pequeno(false))
                    .on_press_maybe((!a.texto.is_empty()).then(|| Msg::Rev(Rv::CopiarTexto(a.texto.clone())))),
                button(ic::icone("trash", 13.0)).padding(3).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Com(crate::comentar::Cm::Apagar(pagina, indice))),
            ].spacing(6).align_y(Align::Start)].spacing(6);
            // Respostas, recuadas, na ordem em que foram gravadas.
            for resp in lista.iter().filter(|x| x.pagina == pagina && x.responde_a == Some(indice) && x.estado.is_none()) {
                let assinatura = [resp.autor.as_str(), resp.data.as_str()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" · ");
                cartao = cartao.push(row![Space::with_width(10), container(column![
                    text(resp.texto.clone()).size(12.5),
                    text(assinatura).size(10.5).color(muted),
                ].spacing(1)).padding([4, 8]).width(Length::FILL).style(|_| Style {
                    border: Border { color: tema::COR_BORDA(), width: 0.0, radius: [4.0; 4] },
                    background: Some(Background::Color(tema::COR_HOVER())), ..Default::default() })]);
            }
            match &r.respondendo {
                Some(((p, i), texto)) if (*p, *i) == (pagina, indice) => {
                    let (dica, rotulo) = if r.editando { (tr("Texto do comentário (Enter grava)"), tr("Gravar")) } else { (tr("Escreva a resposta e tecle Enter"), tr("Responder")) };
                    // Editar pode esvaziar a nota (some o texto, fica o ícone); responder pede texto.
                    let pode = r.editando || !texto.trim().is_empty();
                    cartao = cartao.push(text_input(dica, texto).id(id_resposta())
                        .on_input(|t| Msg::Rev(Rv::Texto(t))).on_submit(Msg::Rev(Rv::Enviar)).padding([5, 8]).size(12.5))
                        .push(row![Space::with_width(Length::FILL),
                            button(text(tr("Cancelar")).size(11.5)).padding([3, 8]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Rev(Rv::Cancelar)),
                            button(text(rotulo).size(11.5)).padding([3, 8]).style(tema::estilo_botao_pequeno(true))
                                .on_press_maybe(pode.then_some(Msg::Rev(Rv::Enviar))),
                        ].spacing(4));
                }
                _ => {
                    let mut acoes = row![
                        button(text(tr("Responder")).size(11.5)).padding([3, 8]).style(tema::estilo_botao_pequeno(false))
                            .on_press(Msg::Rev(Rv::Responder(pagina, indice))),
                        button(text(tr("Editar")).size(11.5)).padding([3, 8]).style(tema::estilo_botao_pequeno(false))
                            .on_press(Msg::Rev(Rv::Editar(pagina, indice, a.texto.clone()))),
                    ].spacing(3);
                    for (k, v) in ESTADOS.iter().take(3) {
                        let ativo = estado == Some(*k);
                        acoes = acoes.push(button(text(tr(v)).size(11.5)).padding([3, 6]).style(tema::estilo_botao_pequeno(ativo))
                            .on_press(Msg::Rev(Rv::Marcar(pagina, indice, if ativo { "None" } else { k }))));
                    }
                    // Opacidade: três degraus (um passo de Ctrl+Z cada), o atual marcado.
                    for v in [1.0f32, 0.7, 0.4] {
                        let ativo = (a.opacidade - v).abs() < 0.05;
                        acoes = acoes.push(button(text(format!("{:.0}%", v * 100.0)).size(11.5)).padding([3, 6]).style(tema::estilo_botao_pequeno(ativo))
                            .on_press(Msg::Rev(Rv::Opacidade(pagina, indice, v))));
                    }
                    cartao = cartao.push(acoes.wrap());
                    // Cor (e espessura no desenho à mão): um passo de Ctrl+Z cada; carimbo e figura têm a cor do sentido.
                    if !matches!(a.tipo, "Carimbo") {
                        let mut cores = row![].spacing(3).align_y(Align::Center);
                        for c in CORES_COMENTARIO {
                            let tinta = Color::rgb(c[0], c[1], c[2]);
                            let escolhida = a.cor.iter().zip(c).all(|(x, y)| (x - y).abs() < 0.02);
                            cores = cores.push(button(Space::new(14, 14)).padding(0).width(18).height(18).style(move |_, _| Style {
                                    background: Some(Background::Color(tinta)),
                                    border: Border { radius: [4.0; 4], width: if escolhida { 2.0 } else { 1.0 }, color: if escolhida { tema::COR_AZUL_ACENTO() } else { tema::COR_BORDA() } },
                                    ..Default::default() })
                                .on_press(Msg::Rev(Rv::Cor(pagina, indice, c, None))));
                        }
                        if a.tipo == "Desenho" {
                            for (rotulo, e) in [("Fino", 1.0f32), ("Médio", 2.5), ("Grosso", 4.5)] {
                                cores = cores.push(button(text(tr(rotulo)).size(11.5)).padding([3, 6]).style(tema::estilo_botao_pequeno(false))
                                    .on_press(Msg::Rev(Rv::Cor(pagina, indice, a.cor, Some(e)))));
                            }
                        }
                        cartao = cartao.push(cores);
                    }
                }
            }
            col = col.push(container(cartao).padding([6, 8]).style(|_| Style {
                background: Some(Background::Color(tema::COR_PAINEL())),
                border: Border { color: tema::COR_BORDA(), width: 1.0, radius: [6.0; 4] }, ..Default::default()
            }));
        }
        if principais.len() > mostrados {
            col = col.push(button(text(trf!("Mostrar mais {}", LOTE.min(principais.len() - mostrados))).size(12.5)).padding([6, 10])
                .style(tema::estilo_botao_secundario).on_press(Msg::Rev(Rv::MostrarMais)));
        }
        if lista.is_empty() {
            col = col.push(text(tr("Nenhum comentário. Use Destacar, Nota, Caixa de texto, Desenhar ou Carimbo na aba Comentar.")).size(13).color(muted));
        } else if principais.is_empty() {
            col = col.push(text(tr("Nenhum comentário com esse filtro.")).size(13).color(muted));
        }
        column![topo, scrollable(col.padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 0.0 })).height(Length::FILL)].spacing(10).into()
    }
}

#[cfg(test)]
mod testes_resumo {
    use super::*;

    #[test]
    fn resumo_lista_comentario_com_resposta_e_vira_pdf() {
        let c = |indice, texto: &str, autor: &str, responde_a| Anotacao { pagina: 2, indice, tipo: "Nota", texto: texto.into(), autor: autor.into(),
            caixa: [0.0; 4], responde_a, data: String::new(), estado: None, opacidade: 1.0, cor: [0.0; 3] };
        let lista = vec![c(0, "Conferir o valor", "Ana", None), c(1, "Conferido", "Bia", Some(0))];
        let t = resumo("contrato.pdf", &lista);
        assert!(t.contains("Página 2 · Nota · Ana") && t.contains("Conferir o valor") && t.contains("↳ Bia: Conferido"), "{t}");
        assert!(resumo("x.pdf", &[]).contains("não tem comentários"));
        let mut pdf = featherpdf_io::criar_a4().unwrap();
        pdf.escrever_texto_corrido(&t).unwrap();
        assert!(pdf.texto_pagina(1).unwrap().contains("Conferir o valor"));
    }
}
