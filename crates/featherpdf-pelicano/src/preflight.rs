//! Painel do preflight: escolhe o destino (gráfica, escritório, tela, leitor de tela) e lista o que atrapalha,
//! no mesmo desenho da lista do PDF/A. Clicar numa página leva até ela.

use feather_ui::{icones, tema};
use featherpdf_core::{DestinoPreflight as Destino, ItemPreflight, NivelPreflight as N};

use pelicano::*;
use pelicano::column;
use crate::compat::*;
use crate::{App, Msg, Painel};

#[derive(Debug, Clone)]
/// `Acessibilidade`: abre (ou fecha) o painel já no destino "Leitor de tela".
pub enum Pf { Abrir, Acessibilidade, Destino(Destino), Idioma(String), Corrigir(Correcao), Alt(String), Descrever, Dica(String), DescreverCampo, Exportar, Gravar(String, Option<std::path::PathBuf>) }

/// O que o painel do leitor de tela corrige sozinho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Correcao { Idioma, TituloNaJanela, Tab, Tags, Links }

pub struct Preflight {
    pub destino: Destino,
    pub itens: Vec<ItemPreflight>,
    /// Código digitado para o idioma do documento (vazio: o da interface).
    pub idioma: String,
    /// Figuras sem descrição (elemento, página) e o texto digitado para a primeira.
    pub figuras: Vec<((u32, u16), u32)>,
    pub alt: String,
    /// Campos sem descrição (campo, página, nome interno) e o texto digitado para o primeiro.
    pub campos: Vec<((u32, u16), u32, String)>,
    pub dica: String,
}

impl Default for Preflight {
    fn default() -> Self { Self { destino: Destino::Grafica, itens: vec![], idioma: String::new(), figuras: vec![], alt: String::new(), campos: vec![], dica: String::new() } }
}

fn cores(n: N) -> (&'static str, Color, Color) {
    let (nome, icone, texto) = match n {
        N::Ok => ("circle-check", Color::rgb8(0x28, 0x78, 0x46), Color::rgb8(0x1e, 0x5c, 0x35)),
        N::Aviso => ("alert-triangle", Color::rgb8(0xa3, 0x6a, 0x00), Color::rgb8(0x6b, 0x4e, 0x05)),
        N::Erro => ("alert-triangle", Color::rgb8(0xb3, 0x26, 0x1e), Color::rgb8(0x8f, 0x22, 0x19)),
    };
    (nome, crate::inicio::texto_escuro(icone), crate::inicio::texto_escuro(texto))
}

impl App {
    pub fn update_preflight(&mut self, m: Pf) -> Task<Msg> {
        let mut tarefa = Task::none();
        match m {
            Pf::Abrir => self.painel = if self.painel == Some(Painel::Preflight) { None } else { Some(Painel::Preflight) },
            Pf::Acessibilidade => {
                let aberto = self.painel == Some(Painel::Preflight) && self.preflight.destino == Destino::LeitorDeTela;
                self.painel = if aberto { None } else { Some(Painel::Preflight) };
                self.preflight.destino = Destino::LeitorDeTela;
            }
            Pf::Destino(d) => self.preflight.destino = d,
            Pf::Idioma(t) => { self.preflight.idioma = t; return Task::none(); }
            Pf::Alt(t) => { self.preflight.alt = t; return Task::none(); }
            Pf::Dica(t) => { self.preflight.dica = t; return Task::none(); }
            Pf::Exportar => {
                let relatorio = self.relatorio_preflight();
                let nome = format!("{} — {}.txt", self.base_nome(), tr("verificação"));
                return Task::perform(async move {
                    rfd::AsyncFileDialog::new().add_filter(tr("Texto"), &["txt"]).set_file_name(nome).save_file().await.map(|h| h.path().to_path_buf())
                }, move |d| Msg::Preflight(Pf::Gravar(relatorio.clone(), d)));
            }
            Pf::Gravar(_, None) => return Task::none(),
            Pf::Gravar(texto, Some(destino)) => {
                match featherpdf_io::gravar_atomico(&destino, texto.as_bytes()) {
                    Ok(()) => self.avisar_salvo(trf!("Relatório salvo em {}", destino.display()), destino),
                    Err(e) => self.status = trf!("Não consegui salvar: {e}"),
                }
                return Task::none();
            }
            Pf::DescreverCampo => if let Some((campo, _, nome)) = self.preflight.campos.first().cloned() {
                let dica = std::mem::take(&mut self.preflight.dica);
                let digitado = dica.clone();
                tarefa = self.editar(move |pdf| pdf.descrever_campo(campo, &dica).map(|()| trf!("Campo “{nome}” descrito. Ctrl+Z desfaz.")));
                if !self.ultima_edicao_ok { self.preflight.dica = digitado; }
            },
            Pf::Descrever => if let Some(&(elemento, pagina)) = self.preflight.figuras.first() {
                let alt = std::mem::take(&mut self.preflight.alt);
                let digitado = alt.clone();
                tarefa = self.editar(move |pdf| pdf.descrever_figura(elemento, &alt).map(|()| trf!("Figura da página {pagina} descrita. Ctrl+Z desfaz.")));
                if !self.ultima_edicao_ok { self.preflight.alt = digitado; }
            },
            Pf::Corrigir(c) => {
                let idioma = self.idioma_do_documento();
                tarefa = self.editar(move |pdf| match c {
                    Correcao::Idioma => pdf.definir_idioma(&idioma).map(|()| trf!("Idioma do documento: {idioma}. Ctrl+Z desfaz.")),
                    Correcao::TituloNaJanela => pdf.mostrar_titulo_na_janela().map(|()| tr("A janela do leitor mostra o título. Ctrl+Z desfaz.").to_string()),
                    Correcao::Tab => Ok(trf!("O Tab segue a estrutura em {} página(s). Ctrl+Z desfaz.", pdf.tab_pela_estrutura())),
                    Correcao::Links => Ok(trf!("{} link(s) descritos pelo destino. Ctrl+Z desfaz.", pdf.descrever_links(|d| match d {
                        featherpdf_core::Destino::Endereco(u) => match u.strip_prefix("mailto:") { Some(e) => trf!("Escrever para {e}"), None => trf!("Abre {u}") },
                        featherpdf_core::Destino::Pagina(n) => trf!("Vai para a página {n}"),
                        featherpdf_core::Destino::Arquivo(f, n) => trf!("Abre {f}, página {n}"),
                        featherpdf_core::Destino::ArquivoNomeado(f, nome) => trf!("Abre {f}, em {nome}"),
                    }))),
                    Correcao::Tags => pdf.criar_tags().map(|t| {
                        let pulos = if t.puladas.is_empty() { String::new() } else { trf!(" Ficaram sem tags as páginas que não li: {}.", t.puladas.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")) };
                        trf!("{} título(s), {} parágrafo(s), {} item(ns) de lista, {} figura(s) e {} campo(s) marcados na ordem do conteúdo. Ctrl+Z desfaz.", t.titulos, t.paragrafos, t.itens, t.figuras, t.campos) + &pulos
                    }),
                });
            }
        }
        self.reler_preflight();
        tarefa
    }

    /// Confere de novo o documento da frente: depois de edição, Ctrl+Z ou troca de aba, os ids das
    /// figuras e campos guardados seriam de outro documento (ou de antes do desfazer).
    pub fn reler_preflight(&mut self) {
        let Some(a) = &self.aberto else { self.preflight.itens.clear(); self.preflight.figuras.clear(); self.preflight.campos.clear(); return };
        self.preflight.itens = a.pdf.preflight(self.preflight.destino);
        let leitor = self.preflight.destino == Destino::LeitorDeTela;
        self.preflight.figuras = if leitor { a.pdf.figuras_sem_descricao() } else { vec![] };
        self.preflight.campos = if leitor { a.pdf.campos_sem_descricao() } else { vec![] };
    }

    /// O que o painel mostra, em texto: o arquivo, o destino e cada regra com o detalhe e as páginas.
    fn relatorio_preflight(&self) -> String {
        let p = &self.preflight;
        let destino = match p.destino { Destino::Grafica => "Gráfica", Destino::Escritorio => "Escritório", Destino::Tela => "Tela", Destino::LeitorDeTela => "Leitor de tela" };
        let mut t = format!("{}\n{}: {}\n\n", self.base_nome(), tr("Destino"), tr(destino));
        for i in &p.itens {
            let nivel = match i.nivel { N::Ok => tr("OK"), N::Aviso => tr("Aviso"), N::Erro => tr("Erro") };
            t += &format!("[{nivel}] {}\n", tr(i.regra));
            if !i.detalhe.is_empty() { t += &format!("    {}\n", crate::idioma::tr_erro(&i.detalhe)); }
            if !i.paginas.is_empty() { t += &format!("    {} {}\n", tr("Páginas:"), i.paginas.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")); }
        }
        t
    }

    fn idioma_do_documento(&self) -> String {
        let t = self.preflight.idioma.trim();
        if t.is_empty() { crate::idioma::atual().to_string() } else { t.to_string() }
    }

    pub fn painel_preflight(&self) -> Element<'_, Msg> {
        let p = &self.preflight;
        let muted = tema::COR_TEXTO_MUTED();
        let negrito = Font::SEMIBOLD;
        let escolha = |rotulo: &'static str, d: Destino| button(text(tr(rotulo)).size(12).center()).width(Length::FILL).padding([5, 4])
            .style(tema::estilo_botao_pequeno(p.destino == d)).on_press(Msg::Preflight(Pf::Destino(d)));
        let conta = |n: N| p.itens.iter().filter(|i| i.nivel == n).count();
        let resumo = match (conta(N::Erro), conta(N::Aviso)) {
            (0, 0) => tr("Pronto para esse destino.").to_string(),
            (e, a) => trf!("{e} erro(s) e {a} aviso(s)."),
        };
        let mut lista = column![].spacing(6);
        for i in &p.itens {
            let (nome, cor, escura) = cores(i.nivel);
            let mut t = column![text(tr(i.regra)).size(13).font(negrito)].spacing(3);
            if i.nivel != N::Ok || !i.detalhe.is_empty() { t = t.push(text(crate::idioma::tr_erro(&i.detalhe)).size(12).color(if i.nivel == N::Ok { muted } else { escura })); }
            if p.destino == Destino::LeitorDeTela && i.nivel != N::Ok {
                let corrigir = |rotulo: &'static str, c: Correcao| button(text(tr(rotulo)).size(12)).padding([3, 8])
                    .style(tema::estilo_botao_pequeno(false)).on_press(Msg::Preflight(Pf::Corrigir(c)));
                match i.regra {
                    "Idioma do documento" => t = t.push(row![
                        text_input(crate::idioma::atual(), &p.idioma).on_input(|t| Msg::Preflight(Pf::Idioma(t)))
                            .on_submit(Msg::Preflight(Pf::Corrigir(Correcao::Idioma))).padding([3, 6]).size(12).width(90),
                        corrigir("Definir o idioma", Correcao::Idioma),
                    ].spacing(6).align_y(Align::Center)),
                    // Aviso: tem título, só falta a janela mostrar; sem título, o rodapé manda às Propriedades.
                    "Título" if i.nivel == N::Aviso => t = t.push(corrigir("Mostrar o título na janela", Correcao::TituloNaJanela)),
                    "Ordem de tabulação" => t = t.push(corrigir("Tab pela estrutura", Correcao::Tab)),
                    "Marcado com tags" => t = t.push(corrigir("Criar tags", Correcao::Tags)),
                    "Descrição dos links" => t = t.push(corrigir("Descrever os links pelo destino", Correcao::Links)),
                    "Descrição dos campos" => if let Some((_, pagina, nome)) = p.campos.first() {
                        t = t.push(row![
                            button(text(trf!("Página {pagina}")).size(11)).padding([1, 6]).style(tema::estilo_botao_pequeno(*pagina == self.pagina)).on_press(Msg::IrPagina(*pagina)),
                            text(trf!("“{nome}” · {} campo(s) para descrever", p.campos.len())).size(11).color(muted),
                        ].spacing(6).align_y(Align::Center));
                        t = t.push(row![
                            text_input(tr("O que o campo pede"), &p.dica).on_input(|t| Msg::Preflight(Pf::Dica(t)))
                                .on_submit(Msg::Preflight(Pf::DescreverCampo)).padding([3, 6]).size(12),
                            button(text(tr("Descrever")).size(12)).padding([3, 8]).style(tema::estilo_botao_pequeno(false))
                                .on_press_maybe((!p.dica.trim().is_empty()).then_some(Msg::Preflight(Pf::DescreverCampo))),
                        ].spacing(6).align_y(Align::Center));
                    },
                    "Texto alternativo das figuras" => if let Some(&(_, pagina)) = p.figuras.first() {
                        t = t.push(row![
                            button(text(trf!("Página {pagina}")).size(11)).padding([1, 6]).style(tema::estilo_botao_pequeno(pagina == self.pagina)).on_press(Msg::IrPagina(pagina)),
                            text(trf!("{} figura(s) para descrever", p.figuras.len())).size(11).color(muted),
                        ].spacing(6).align_y(Align::Center));
                        t = t.push(row![
                            text_input(tr("O que a figura mostra"), &p.alt).on_input(|t| Msg::Preflight(Pf::Alt(t)))
                                .on_submit(Msg::Preflight(Pf::Descrever)).padding([3, 6]).size(12),
                            button(text(tr("Descrever")).size(12)).padding([3, 8]).style(tema::estilo_botao_pequeno(false))
                                .on_press_maybe((!p.alt.trim().is_empty()).then_some(Msg::Preflight(Pf::Descrever))),
                        ].spacing(6).align_y(Align::Center));
                    },
                    _ => {}
                }
            }
            if !i.paginas.is_empty() {
                let mut pags = row![text(tr("Páginas:")).size(11).color(muted)].spacing(4).align_y(Align::Center);
                for &n in i.paginas.iter().take(8) {
                    pags = pags.push(button(text(n.to_string()).size(11)).padding([1, 6]).style(tema::estilo_botao_pequeno(n == self.pagina)).on_press(Msg::IrPagina(n)));
                }
                if i.paginas.len() > 8 { pags = pags.push(text(format!("+{}", i.paginas.len() - 8)).size(11).color(muted)); }
                t = t.push(pags);
            }
            let icone = icones::icone_traco(nome, 16.).color(cor);
            lista = lista.push(container(row![icone, t].spacing(10)).width(Length::FILL).padding([8, 10]).style(|_| Style {
                background: Some(Background::Color(tema::COR_PAINEL())),
                border: Border { color: tema::COR_BORDA_SUAVE(), width: 1.0, radius: [6.0; 4] },
                ..Default::default()
            }));
        }
        column![
            text(tr("Para onde vai o PDF?")).size(12).color(muted),
            row![escolha("Gráfica", Destino::Grafica), escolha("Escritório", Destino::Escritorio)].spacing(4),
            row![escolha("Tela", Destino::Tela), escolha("Leitor de tela", Destino::LeitorDeTela)].spacing(4),
            // Resumo numa linha e os botões na de baixo: juntos não cabiam na largura do painel.
            text(resumo).size(13).font(negrito),
            row![
                button(text(tr("Verificar de novo")).size(12)).padding([3, 8]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Preflight(Pf::Destino(p.destino))),
                button(text(tr("Salvar relatório")).size(12)).padding([3, 8]).style(tema::estilo_botao_pequeno(false))
                    .on_press_maybe((!p.itens.is_empty()).then_some(Msg::Preflight(Pf::Exportar))),
            ].spacing(6),
            lista,
            text(if p.destino == Destino::LeitorDeTela { tr("Só confere; nada muda no arquivo. Título: Propriedades (Ctrl+D); páginas sem texto: OCR.") }
                else { tr("Só confere; nada muda no arquivo. Fontes e imagens: Converter → Comprimir; comentários: Proteger → Achatar.") }).size(11).color(muted),
        ].spacing(10).into()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn leitor_de_tela_cria_tags_e_salva_o_relatorio() {
        let (mut app, _) = App::novo();
        let _ = app.update(Msg::NovoA4);
        let _ = app.update(Msg::Preflight(Pf::Acessibilidade));
        let relatorio = app.relatorio_preflight();
        assert!(relatorio.contains("Leitor de tela") && relatorio.contains("Marcado com tags"), "{relatorio}");
        let _: Element<'_, Msg> = app.painel_preflight();
        // Página em branco: nada para marcar, a edição recusa e nada muda.
        let _ = app.update(Msg::Preflight(Pf::Corrigir(Correcao::Tags)));
        assert!(!app.ultima_edicao_ok);
        // Campo novo aparece na lista; Ctrl+Z (que passa por refazer_vista) tira de novo.
        app.aberto.as_mut().unwrap().pdf.criar_campo(1, [100.0, 700.0, 250.0, 720.0], &featherpdf_core::CampoNovo::Texto, "Text1").unwrap();
        let _ = app.update(Msg::Preflight(Pf::Destino(Destino::LeitorDeTela)));
        assert_eq!(app.preflight.campos.len(), 1);
        let _ = app.update(Msg::Preflight(Pf::Dica("Nome".into())));
        let _ = app.update(Msg::Preflight(Pf::DescreverCampo));
        assert!(app.preflight.campos.is_empty(), "descrito: {}", app.status);
        let _ = app.update(Msg::Desfazer);
        assert_eq!(app.preflight.campos.len(), 1, "o Ctrl+Z relê a lista");
    }
}
