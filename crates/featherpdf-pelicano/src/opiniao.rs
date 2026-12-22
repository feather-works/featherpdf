//! "Enviar opinião…": o diálogo comum da suíte (`feather_ui::opiniao`). Nada sai sozinho: ele só abre o
//! rascunho no programa de e-mail ou no navegador, ou copia o texto.
use feather_ui::opiniao::{Acao, Msg as Op, Opiniao};
use pelicano::*;

use crate::idioma::tr;
use crate::{App, Auxiliar, Msg};

impl App {
    pub fn abrir_opiniao(&mut self) -> Task<Msg> {
        self.menu = false;
        // Já aberta: o que a pessoa escreveu fica.
        self.opiniao.get_or_insert_with(|| (Opiniao::nova("FeatherPDF", env!("CARGO_PKG_VERSION"), "featherpdf"), String::new()));
        // Veio de Configurações ▸ Sobre: o diálogo abre na janela principal, atrás dela.
        match self.janelas.id(Auxiliar::Configuracoes) {
            Some(id) => Task::batch([self.update(Msg::FecharJanela(id)), Task::window(WindowCmd::Focus)]),
            None => Task::none(),
        }
    }

    pub fn update_opiniao(&mut self, m: Op) -> Task<Msg> {
        let Some((opiniao, aviso)) = &mut self.opiniao else { return Task::none() };
        match opiniao.atualizar(m) {
            Acao::Nada => {}
            Acao::Fechar => self.opiniao = None,
            Acao::Copiar(t) => {
                *aviso = tr("Texto copiado. Cole num e-mail para contato@maragon.dev.").into();
                return Task::write_clipboard(t);
            }
            // Fica aberto: sem programa de e-mail o sistema não avisa, e fechar perderia o texto.
            Acao::Abrir(url) => *aviso = match crate::navegar::abrir_site(&url) {
                Ok(()) => tr("Abrindo o rascunho. Se nada aparecer, use Copiar texto e escreva para contato@maragon.dev.").into(),
                Err(e) => trf!("Não consegui abrir: {e}. Use Copiar texto e escreva para contato@maragon.dev."),
            },
        }
        Task::none()
    }

    pub fn com_opiniao<'a>(&'a self, base: Element<'a, Msg>) -> Element<'a, Msg> {
        let Some((opiniao, aviso)) = &self.opiniao else { return crate::inicio::sem_camada(base) };
        // Na janela mínima (480) os botões do rodapé também precisam caber: o corpo rola.
        let altura = crate::inserir::janela().1.max(480.0);
        let mut d = opiniao.dialogo(Msg::Opiniao).altura_janela(altura).topo(((altura - 440.0) / 2.0).clamp(20.0, 110.0));
        if !aviso.is_empty() { d = d.subtitulo(aviso.clone()); }
        d.sobre(base)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O filtro do `mailto:` (feito para links de PDF) não corta nada do rascunho.
    #[test]
    fn rascunho_chega_inteiro_ao_programa_de_email() {
        let mut o = Opiniao::nova("FeatherPDF", "1.0", "featherpdf");
        o.atualizar(Op::Nota(2));
        let Acao::Abrir(url) = o.atualizar(Op::Email) else { panic!() };
        assert!(url.contains("?subject=") && url.contains("&body="), "{url}");
        assert_eq!(crate::navegar::so_assunto_e_texto(&url), url);
        let Acao::Abrir(url) = o.atualizar(Op::GitHub) else { panic!() };
        assert_eq!(crate::navegar::so_assunto_e_texto(&url), url);
    }

    #[test]
    fn abre_copia_e_fecha_com_esc_sem_mexer_no_documento() {
        let (mut app, _) = App::novo();
        let _ = app.update(Msg::NovoA4);
        let _ = app.update(Msg::Menu);
        let _ = app.update(Msg::AbrirOpiniao);
        assert!(app.opiniao.is_some() && !app.menu);
        let _ = app.update(Msg::Opiniao(Op::Nota(0)));
        let _ = app.update(Msg::Opiniao(Op::Copiar));
        assert!(app.opiniao.as_ref().unwrap().1.contains("copiado"));
        let tecla = |app: &mut App, k| { let _ = app.update(Msg::Teclado(WindowId::MAIN, Key::Named(k), Modifiers::empty())); };
        let _ = app.update(Msg::MudarAba(crate::Aba::Paginas));
        let paginas = (app.total_paginas(), app.historico.len());
        tecla(&mut app, NamedKey::Delete);
        assert_eq!((app.total_paginas(), app.historico.len()), paginas);
        tecla(&mut app, NamedKey::Escape);
        assert!(app.opiniao.is_none());
    }

    #[test]
    fn textos_da_suite_tem_traducao() {
        for json in [include_str!("../dados/en-US.json"), include_str!("../dados/es-ES.json")] {
            let d: std::collections::HashMap<String, String> = serde_json::from_str(json).unwrap();
            for t in feather_ui::opiniao::TEXTOS { assert!(d.contains_key(*t), "sem tradução: {t}"); }
        }
    }
}
