//! Configurações do FeatherPDF: a janela (Aparência, Exibição, Documentos, Atalhos, Sobre) e
//! as preferências gravadas em `config.txt` ("chave=valor", uma por linha) na pasta de
//! configuração do usuário, ao lado do `recentes.tsv`.

use std::path::{Path, PathBuf};

use feather_ui::{cromo, tema};

use pelicano::*;
use pelicano::column;
use crate::compat::*;
use crate::{App, Msg};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tema { Automatico, Claro, Escuro }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomInicial { Largura, Inteira, Cem, Manter }

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub tema: Tema,
    pub zoom: ZoomInicial,
    /// Painel Ferramentas e faixa como ficaram da última vez.
    pub ferramentas: bool,
    pub faixa: bool,
    /// Clicar num link de site do PDF abre o navegador; desligado, só mostra o endereço.
    pub abrir_sites: bool,
    /// Código do idioma da interface ("pt-BR", "en-US", "es-ES"); vazio = segue o sistema.
    pub idioma: String,
    /// Ao abrir sem arquivo, volta com as abas (salvas em arquivo) de quando o app foi fechado. Desligado por padrão: privacidade.
    pub reabrir_abas: bool,
    /// Aberturas sem arquivo, até a pergunta de opinião (`feather_ui::opiniao::ao_abrir`).
    pub aberturas: u32,
}

impl Default for Config {
    fn default() -> Self { Self { tema: Tema::Automatico, zoom: ZoomInicial::Manter, ferramentas: true, faixa: true, abrir_sites: true, idioma: String::new(), reabrir_abas: false, aberturas: 0 } }
}

#[derive(Debug, Clone)]
pub enum Cf { Tema(Tema), Idioma(&'static str), Zoom(ZoomInicial), LimparRecentes, LeitorPadrao, AbrirSites(bool), ReabrirAbas(bool) }

fn arquivo() -> Option<PathBuf> { crate::recentes::pasta_config().map(|p| p.join("config.txt")) }
fn arquivo_abas() -> Option<PathBuf> { crate::recentes::pasta_config().map(|p| p.join("abas.txt")) }

/// Grava os arquivos das abas abertas (um por linha, a da frente com "* "); lista vazia apaga o arquivo.
pub fn guardar_abas(abas: &[PathBuf], ativa: Option<&Path>) {
    if cfg!(test) { return; }
    let Some(a) = arquivo_abas() else { return };
    if abas.is_empty() { let _ = std::fs::remove_file(&a); return; }
    let texto = texto_abas(abas, ativa);
    let _ = a.parent().map(std::fs::create_dir_all);
    let _ = featherpdf_io::gravar_atomico(&a, texto.as_bytes());
}

pub fn texto_abas(abas: &[PathBuf], ativa: Option<&Path>) -> String {
    abas.iter().map(|c| format!("{}{}\n", if Some(c.as_path()) == ativa { "* " } else { "" }, c.display())).collect()
}

/// Lê e apaga a lista (as abas e a da frente); o app a grava de novo a cada minuto e ao fechar. Depois de uma queda ela volta
/// junto com as cópias de recuperação: a cópia de um arquivo salvo e o próprio arquivo ficam em abas separadas.
pub fn tomar_abas() -> (Vec<PathBuf>, Option<PathBuf>) {
    // Os testes criam o App: sem isso apagariam a lista de verdade do usuário.
    if cfg!(test) { return (Vec::new(), None); }
    let Some(a) = arquivo_abas() else { return (Vec::new(), None) };
    let lista = abas_de(&std::fs::read_to_string(&a).unwrap_or_default());
    let _ = std::fs::remove_file(&a);
    lista
}

// shortcut: caminho com quebra de linha ou fora do UTF-8 não volta (vira um que não existe e é pulado).
// Caminho de verdade começa com "/" ou com a letra do disco, nunca com "* ".
fn abas_de(texto: &str) -> (Vec<PathBuf>, Option<PathBuf>) {
    let mut ativa = None;
    let abas = texto.lines().filter(|l| !l.is_empty()).map(|l| match l.strip_prefix("* ") {
        Some(c) => { ativa = Some(PathBuf::from(c)); PathBuf::from(c) }
        None => PathBuf::from(l),
    }).filter(|c| c.is_file()).collect();
    (abas, ativa)
}

impl Config {
    pub fn carregar() -> Self { arquivo().map(|a| Self::carregar_de(&a)).unwrap_or_default() }

    /// Chave desconhecida ou valor estranho fica no padrão: um arquivo velho ou mexido à mão não quebra a abertura.
    fn carregar_de(a: &Path) -> Self {
        let mut c = Self::default();
        for linha in std::fs::read_to_string(a).unwrap_or_default().lines() {
            let Some((k, v)) = linha.split_once('=') else { continue };
            match (k.trim(), v.trim()) {
                ("tema", "claro") => c.tema = Tema::Claro,
                ("tema", "escuro") => c.tema = Tema::Escuro,
                ("zoom", "largura") => c.zoom = ZoomInicial::Largura,
                ("zoom", "inteira") => c.zoom = ZoomInicial::Inteira,
                ("zoom", "100") => c.zoom = ZoomInicial::Cem,
                ("ferramentas", v) => c.ferramentas = v != "0",
                ("faixa", v) => c.faixa = v != "0",
                ("sites", v) => c.abrir_sites = v != "0",
                ("abas", v) => c.reabrir_abas = v == "1",
                ("aberturas", v) => c.aberturas = v.parse().unwrap_or(0),
                ("idioma", v) if crate::idioma::IDIOMAS.iter().any(|(cod, _)| *cod == v) => c.idioma = v.to_owned(),
                _ => {}
            }
        }
        c
    }

    fn texto(&self) -> String {
        let tema = match self.tema { Tema::Automatico => "auto", Tema::Claro => "claro", Tema::Escuro => "escuro" };
        let zoom = match self.zoom { ZoomInicial::Largura => "largura", ZoomInicial::Inteira => "inteira", ZoomInicial::Cem => "100", ZoomInicial::Manter => "manter" };
        format!("tema={tema}\nzoom={zoom}\nferramentas={}\nfaixa={}\nsites={}\nidioma={}\nabas={}\naberturas={}\n", self.ferramentas as u8, self.faixa as u8, self.abrir_sites as u8, self.idioma, self.reabrir_abas as u8, self.aberturas)
    }

    /// Falha ao gravar não atrapalha o uso: só a preferência não volta na próxima abertura.
    pub fn gravar(&self) {
        if cfg!(test) { return; }
        if let Some(a) = arquivo() {
            let _ = a.parent().map(std::fs::create_dir_all);
            let _ = featherpdf_io::gravar_atomico(&a, self.texto().as_bytes());
        }
    }

    /// O idioma da interface: o escolhido ou, sem escolha, o do sistema.
    pub fn idioma(&self) -> &str { if self.idioma.is_empty() { crate::idioma::do_sistema() } else { &self.idioma } }

    /// O tema escuro vale agora? (Automático segue o sistema.)
    pub fn escuro(&self) -> bool {
        match self.tema { Tema::Automatico => tema::escuro_resolvido(true, false), Tema::Claro => false, Tema::Escuro => true }
    }
}

impl App {
    pub fn update_config(&mut self, m: Cf) -> Task<Msg> {
        match m {
            Cf::Tema(t) => {
                self.config.tema = t;
                self.tema_escuro = self.config.escuro();
                tema::definir_tema(self.tema_escuro, crate::ACENTO_PDF);
            }
            Cf::Idioma(i) => { self.config.idioma = i.to_owned(); crate::idioma::definir(i); }
            Cf::Zoom(z) => self.config.zoom = z,
            Cf::AbrirSites(v) => self.config.abrir_sites = v,
            Cf::ReabrirAbas(v) => self.config.reabrir_abas = v,
            Cf::LimparRecentes => { self.recentes.limpar(); return Task::none(); }
            Cf::LeitorPadrao => {
                self.leitor_padrao = Some(crate::leitor_padrao::pedir().unwrap_or_else(|e| e));
                return Task::none();
            }
        }
        self.config.gravar();
        Task::none()
    }

    /// O zoom escolhido para quando um documento abre.
    pub fn zoom_ao_abrir(&mut self) -> Task<Msg> {
        match self.config.zoom {
            ZoomInicial::Largura => self.update(Msg::AjustarLargura),
            ZoomInicial::Inteira => self.update(Msg::AjustarPagina),
            ZoomInicial::Cem => self.update(Msg::Zoom(1.0)),
            ZoomInicial::Manter => Task::none(),
        }
    }

    /// Mesmo layout das Configurações do FeatherSheet e do FeatherDocs (`feather_ui::configuracoes`).
    pub fn view_configuracoes(&self, id: WindowId) -> Element<'_, Msg> {
        use feather_ui::configuracoes::{linha, menu, tela};
        let secoes = ["Aparência", "Exibição", "Documentos", "Atalhos", "Sobre"];
        let muted = tema::COR_TEXTO_MUTED();
        // Como no FeatherDocs: a opção escolhida fica acesa, e nenhuma fica desativada (desativada some no tema claro).
        let opcao = |nome: &'static str, ativo: bool, msg: Msg| button(text(tr(nome)).size(12.5)).padding([6u16, 13])
            .style(tema::estilo_botao_pequeno(ativo)).on_press(msg);
        let c = &self.config;
        let corpo: Element<'_, Msg> = match self.config_secao {
            0 => column![
                linha(tr("Tema"), tr("Automático segue a aparência do sistema na abertura."), row![
                    opcao("Automático", c.tema == Tema::Automatico, Msg::Config(Cf::Tema(Tema::Automatico))),
                    opcao("Claro", c.tema == Tema::Claro, Msg::Config(Cf::Tema(Tema::Claro))),
                    opcao("Escuro", c.tema == Tema::Escuro, Msg::Config(Cf::Tema(Tema::Escuro))),
                ].spacing(4)),
                linha(tr("Idioma"), tr("Idioma dos menus, botões e mensagens. Sem escolha, segue o do sistema."), row(
                    crate::idioma::IDIOMAS.iter().map(|&(cod, nome)| opcao(nome, c.idioma() == cod, Msg::Config(Cf::Idioma(cod))).into())).spacing(4)),
                linha(tr("Página escura"), tr("Inverte o papel e o texto na tela, sem mudar o arquivo. Só nesta sessão."),
                    toggler("", self.modo_escuro).on_toggle(|_| Msg::ModoEscuro)),
            ].into(),
            1 => column![
                linha(tr("Zoom ao abrir"), tr("Como a página aparece quando um PDF é aberto."), row![
                    opcao("Largura", c.zoom == ZoomInicial::Largura, Msg::Config(Cf::Zoom(ZoomInicial::Largura))),
                    opcao("Inteira", c.zoom == ZoomInicial::Inteira, Msg::Config(Cf::Zoom(ZoomInicial::Inteira))),
                    opcao("100%", c.zoom == ZoomInicial::Cem, Msg::Config(Cf::Zoom(ZoomInicial::Cem))),
                    opcao("Manter", c.zoom == ZoomInicial::Manter, Msg::Config(Cf::Zoom(ZoomInicial::Manter))),
                ].spacing(4)),
                linha(tr("Painel Ferramentas"), tr("A lista de ferramentas à esquerda. Fica como você deixar."),
                    toggler("", self.ferramentas_abertas).on_toggle(|_| Msg::AlternarFerramentas)),
                linha(tr("Faixa de opções"), tr("Ctrl+F1 mostra ou recolhe a faixa. Fica como você deixar."),
                    toggler("", self.faixa_aberta).on_toggle(|_| Msg::AlternarFaixa)),
            ].into(),
            2 => {
                column![
                    linha(tr("Leitor de PDF padrão"), tr("Dois cliques num PDF abrem no FeatherPDF."), row![
                        button(text(tr("Tornar padrão")).size(12.5))
                            .padding([6u16, 13]).style(tema::estilo_botao_pequeno(false))
                            .on_press(Msg::Config(Cf::LeitorPadrao)),
                        text(self.leitor_padrao.clone().unwrap_or_default()).size(12.5).color(muted),
                    ].spacing(10).align_y(Align::Center)),
                    linha(tr("PDFs recentes"), tr("A lista da tela inicial e do menu Arquivo."), row![
                        text(trf!("{} na lista", self.recentes.itens.len())).size(12.5).color(muted),
                        button(text(tr("Limpar lista")).size(12.5)).padding([6u16, 13]).style(tema::estilo_botao_pequeno(false))
                            .on_press_maybe((!self.recentes.itens.is_empty()).then_some(Msg::Config(Cf::LimparRecentes))),
                    ].spacing(10).align_y(Align::Center)),
                    linha(tr("Reabrir as abas"), tr("Abrir o FeatherPDF sem arquivo volta com os PDFs que estavam abertos ao fechar."),
                        toggler("", c.reabrir_abas).on_toggle(|v| Msg::Config(Cf::ReabrirAbas(v)))),
                    linha(tr("Links de sites"), tr("Clicar num link do PDF abre o navegador. Desligado, só mostra o endereço (para PDF de origem duvidosa)."),
                        toggler("", c.abrir_sites).on_toggle(|v| Msg::Config(Cf::AbrirSites(v)))),
                    linha(tr("Motor de visualização"), tr("Desenha as páginas na tela e nas miniaturas, sem PDFium nem MuPDF."),
                        text(tr("Hayro (Rust puro)")).size(12.5).color(muted)),
                    linha(tr("Gravação"), tr("Salvar grava num arquivo temporário e troca no fim: uma queda no meio não corrompe o PDF."),
                        text(tr("Atômica")).size(12.5).color(muted)),
                ].into()
            }
            3 => {
                let atalho = |tecla: &'static str, o_que: &'static str| row![
                    container(text(tecla).size(12)).width(150), text(tr(o_que)).size(12.5)].spacing(12);
                column![
                    text(tr("Atalhos de teclado")).size(17),
                    atalho("Ctrl+N", "Novo PDF"), atalho("Ctrl+O", "Abrir"), atalho("Ctrl+S", "Salvar"),
                    atalho("Ctrl+Shift+S", "Salvar como"), atalho("Ctrl+P", "Imprimir"), atalho("Ctrl+W", "Fechar documento"),
                    atalho("Ctrl+Z / Ctrl+Y", "Desfazer / refazer"), atalho("Ctrl+K", "Pesquisar comandos"),
                    atalho("Ctrl++ / Ctrl+-", "Aumentar / diminuir zoom"), atalho("PageUp / PageDown", "Página anterior / seguinte"),
                    atalho("Ctrl+F1", "Mostrar ou recolher a faixa"), atalho("F11", "Tela cheia"),
                    atalho("F1", "Ajuda"), atalho("F12", "Monitor e inspetor"),
                ].spacing(8).into()
            }
            _ => column![
                text(format!("FeatherPDF {}", env!("CARGO_PKG_VERSION"))).size(22),
                text(tr("Leitor e editor de PDF nativo da suíte FeatherWorks, em Rust.")).size(12.5),
                text(tr("Os arquivos são abertos e processados no computador: sem conta, sem telemetria, sem envio de conteúdo. O OCR roda localmente.")).size(12.5),
                text(tr("Tema, botões, menus e esta janela vêm da biblioteca feather-ui.")).size(12).color(muted),
                button(text(tr("Enviar opinião…")).size(12.5)).padding([6u16, 13]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::AbrirOpiniao),
                feather_ui::creditos::colaboradores(),
            ].spacing(12).into(),
        };
        let menu = menu(tr("Configurações"), secoes.iter().enumerate()
            .map(|(i, nome)| (tr(nome).to_string(), i == self.config_secao, Msg::SecaoConfig(i))));
        cromo::janela_com_barra(tr("Configurações · FeatherPDF"),
            tela(menu, tr(secoes[self.config_secao.min(secoes.len() - 1)]), corpo, None), Self::acoes_janela(id))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn grava_e_le_de_volta() {
        let a = std::env::temp_dir().join(format!("featherpdf-config-{}.txt", std::process::id()));
        let c = Config { tema: Tema::Escuro, zoom: ZoomInicial::Largura, ferramentas: false, faixa: false, abrir_sites: false, idioma: "en-US".into(), reabrir_abas: true, aberturas: 7 };
        std::fs::write(&a, c.texto()).unwrap();
        assert_eq!(Config::carregar_de(&a), c);
        // Arquivo estranho: o que não se entende fica no padrão.
        std::fs::write(&a, "tema=roxo\nlingua_ocr=99\nprocurar_atualizacoes=1\nlixo\nfaixa=0\n").unwrap();
        assert_eq!(Config::carregar_de(&a), Config { faixa: false, ..Config::default() });
        let _ = std::fs::remove_file(&a);
        assert_eq!(Config::carregar_de(&a), Config::default());
    }

    #[test]
    fn lista_de_abas_pula_o_que_sumiu() {
        let existe = std::env::current_exe().unwrap();
        let outro = std::env::temp_dir();
        let texto = texto_abas(&[existe.clone(), PathBuf::from("/nao/existe.pdf"), outro.clone()], Some(&existe)) + "\n";
        // A pasta (não é arquivo) e o que sumiu ficam de fora; a da frente volta marcada.
        assert_eq!(abas_de(&texto), (vec![existe.clone()], Some(existe)));
        assert_eq!(abas_de(&texto_abas(std::slice::from_ref(&outro), None)).1, None);
    }
}
