//! Painel Versões: a linha do tempo das atualizações incrementais guardadas no próprio arquivo
//! (cada assinatura e cada salvamento rápido do Acrobat deixa uma). Abrir uma versão traz o
//! documento como era, sem nome, para comparar ou salvar à parte.

use std::path::PathBuf;

use feather_ui::tema;
use featherpdf_core::Versao;

use pelicano::*;
use pelicano::column;
use crate::compat::*;
use crate::{App, Msg, Painel};

#[derive(Debug, Clone)]
pub enum Vs {
    Abrir,
    /// Documento (id da aba), arquivo e versões.
    Lidas(Option<u64>, PathBuf, Result<Vec<Versao>, String>),
    AbrirVersao(usize),
    /// Compara a versão com o documento aberto, no painel Comparar.
    Comparar(usize),
}

#[derive(Default)]
pub struct Versoes { pub doc: Option<u64>, pub arquivo: Option<PathBuf>, pub lista: Option<Result<Vec<Versao>, String>> }

impl App {
    pub fn update_versoes(&mut self, m: Vs) -> Task<Msg> {
        match m {
            Vs::Abrir => {
                self.painel = if self.painel == Some(Painel::Versoes) { None } else { Some(Painel::Versoes) };
                self.versoes.doc = self.id_aberto();
                let Some(caminho) = self.aberto.as_ref().and_then(|a| a.pdf.origem()).map(|p| p.to_path_buf()) else {
                    self.versoes.lista = Some(Err(tr("O documento ainda não foi salvo: as versões ficam no arquivo.").into()));
                    return Task::none();
                };
                self.versoes.lista = None;
                let doc = self.versoes.doc;
                return Task::perform(async move {
                    let c = caminho.clone();
                    let r = tokio::task::spawn_blocking(move || std::fs::read(&c).map_err(|e| e.to_string()).map(|b| featherpdf_core::versoes(&b)))
                        .await.unwrap_or_else(|e| Err(e.to_string()));
                    (caminho, r)
                }, move |(c, r)| Msg::Versoes(Vs::Lidas(doc, c, r)));
            }
            Vs::Lidas(doc, c, r) => { self.versoes.doc = doc; self.versoes.arquivo = Some(c); self.versoes.lista = Some(r); }
            // A lista é de outro documento (trocou de aba com o painel aberto): lê de novo em vez de usar a velha.
            Vs::Comparar(_) | Vs::AbrirVersao(_) if self.versoes.doc != self.id_aberto() => {
                self.painel = None;
                return self.update_versoes(Vs::Abrir);
            }
            Vs::Comparar(i) => {
                let (Some(caminho), Some(Ok(lista))) = (self.versoes.arquivo.clone(), &self.versoes.lista) else { return Task::none() };
                let Some(fim) = lista.get(i).map(|v| v.fim) else { return Task::none() };
                let nome = caminho.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                self.painel = Some(Painel::Comparar);
                let senha = self.aberto.as_ref().and_then(|a| a.pdf.senha_de_abrir()).map(str::to_string);
                return self.comparar_com(PathBuf::from(trf!("{nome} — versão {}", i + 1)), move || {
                    let b = std::fs::read(&caminho).map_err(|e| e.to_string())?;
                    featherpdf_core::DocumentoPdf::de_bytes_com_senha(&b[..fim.min(b.len())], None, senha.as_deref())
                });
            }
            Vs::AbrirVersao(i) => {
                let (Some(caminho), Some(Ok(lista))) = (&self.versoes.arquivo, &self.versoes.lista) else { return Task::none() };
                let Some(fim) = lista.get(i).map(|v| v.fim) else { return Task::none() };
                let senha = self.aberto.as_ref().and_then(|a| a.pdf.senha_de_abrir()).map(str::to_string);
                let aberto = std::fs::read(caminho).map_err(|e| e.to_string()).and_then(|b| {
                    let pdf = featherpdf_core::DocumentoPdf::de_bytes_com_senha(&b[..fim.min(b.len())], None, senha.as_deref())?;
                    // O desenho sai do documento já decifrado (arquivo com senha de abrir).
                    let vis = featherpdf_io::Visualizador::novo(pdf.serializar()?)?;
                    Ok((pdf, vis))
                });
                match aberto {
                    Ok((pdf, vis)) => {
                        let tarefa = self.entrar(pdf, vis);
                        self.status = trf!("Versão {} aberta como documento novo (o arquivo não muda). Salve à parte com Ctrl+Shift+S.", i + 1);
                        return tarefa;
                    }
                    Err(e) => self.status = e,
                }
            }
        }
        Task::none()
    }

    pub fn painel_versoes(&self) -> Element<'_, Msg> {
        let muted = tema::COR_TEXTO_MUTED();
        let lista = self.versoes.lista.as_ref().filter(|_| self.versoes.doc == self.id_aberto());
        let corpo = match lista {
            None => column![text(tr("Lendo o arquivo…")).size(13).color(muted)],
            Some(Err(e)) => column![text(crate::idioma::tr_erro(e)).size(13).color(muted)],
            Some(Ok(v)) if v.len() <= 1 => column![text(tr("Este arquivo tem uma versão só: ninguém o assinou nem salvou por cima com atualização incremental.")).size(13).color(muted)],
            Some(Ok(v)) => {
                let mut c = column![text(trf!("{} versões guardadas no arquivo, da mais nova para a mais antiga.", v.len())).size(12.5).color(muted)].spacing(6);
                for (i, ver) in v.iter().enumerate().rev() {
                    let atual = i + 1 == v.len();
                    let mut detalhe = trf!("{} página(s) · {}", ver.paginas, featherpdf_core::tamanho(ver.fim));
                    if ver.assinaturas > 0 { detalhe += &trf!(" · {} assinatura(s)", ver.assinaturas); }
                    let mut linha = row![column![
                        text(format!("{}{}", trf!("Versão {}", i + 1), if atual { tr(" (atual)") } else { "" })).size(13),
                        text(ver.data.clone().unwrap_or_else(|| tr("sem data").into())).size(11.5).color(muted),
                        text(detalhe).size(11.5).color(muted),
                    ].spacing(1), Space::with_width(Length::FILL)].align_y(Align::Center);
                    if !atual {
                        linha = linha.push(row![
                            button(text(tr("Comparar")).size(12)).padding([3, 10]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Versoes(Vs::Comparar(i))),
                            button(text(tr("Abrir")).size(12)).padding([3, 10]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Versoes(Vs::AbrirVersao(i))),
                        ].spacing(4));
                    }
                    c = c.push(container(linha).padding([8, 10]).width(Length::FILL).style(|_| Style {
                        background: Some(Background::Color(tema::COR_PAINEL())),
                        border: Border { color: tema::COR_BORDA_SUAVE(), width: 1.0, radius: [6.0; 4] },
                        ..Default::default()
                    }));
                }
                c.push(text(tr("Uma versão antiga mostra o documento como era antes das mudanças seguintes — útil para ver o que mudou depois de uma assinatura. \
                    Salvar por cima (Ctrl+S) grava o arquivo inteiro de novo e as versões antigas saem dele: guarde uma cópia antes, se precisar delas.")).size(11.5).color(muted))
            }
        };
        scrollable(corpo.spacing(8).padding([0, 4])).height(Length::FILL).into()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn lista_de_outro_documento_nao_compara() {
        let (mut app, _) = App::novo();
        let _ = app.update(Msg::NovoA4);
        let antigo = app.id_aberto();
        app.versoes = Versoes { doc: antigo, arquivo: Some(PathBuf::from("/nao/existe.pdf")), lista: Some(Ok(vec![Versao::default(), Versao::default()])) };
        let _ = app.update(Msg::NovoA4);
        assert_ne!(app.id_aberto(), antigo, "outra aba");
        let _ = app.update(Msg::Versoes(Vs::Comparar(0)));
        assert!(!app.comparar.lendo, "não compara a versão de outro arquivo");
        assert_eq!(app.versoes.doc, app.id_aberto(), "o painel volta a ler o documento da frente");
    }
}
