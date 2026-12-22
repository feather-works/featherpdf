//! Painéis Marcadores (o sumário do PDF: clicar leva à página; criar, renomear e excluir) e Anexos (salvar o arquivo anexado),
//! e os links do próprio PDF clicáveis na página.

use std::path::PathBuf;

use feather_ui::{icones, tema};
use featherpdf_core::{numero, Anexo, BordaLink, Destino, EstiloBorda, Marcador, MoverMarcador};

use pelicano::*;
// O `Stack` de camadas (o `pelicano::Stack` da raiz, desde a 0.1.35, é o empilhamento de pixel).
use pelicano::widget::Stack;
use pelicano::column;
use crate::compat::*;
use crate::{App, Msg};

#[derive(Debug, Clone)]
pub enum Nv {
    /// Marcadores tirados dos títulos (letra maior), num PDF sem marcadores.
    DosTitulos,
    /// Link interno: a página e, se o destino tiver, a altura do topo (pontos do PDF).
    IrPonto(u32, Option<f32>),
    Salvar(usize),
    /// Abre a escolha do arquivo a anexar.
    Anexar,
    /// Id do documento e arquivo escolhido.
    Anexado(u64, Option<PathBuf>),
    /// Escolhe o arquivo para prender num comentário de clipe na página atual.
    AnexarComentario,
    /// Documento, página e arquivo escolhido.
    AnexadoComentario(u64, u32, Option<PathBuf>),
    /// Tira o anexo da lista do PDF.
    RemoverAnexo(usize),
    /// Anexo que é PDF abre numa aba nova (outros tipos só se salvam: podem ser programas).
    AbrirAnexo(usize),
    /// Id do documento (`Aberto::id`), anexo e destino.
    Destino(u64, usize, Option<PathBuf>),
    /// Link de site do PDF (já filtrado para http/https/mailto em `DocumentoPdf::links`).
    Site(String),
    /// Link para outro PDF (caminho como está no link, relativo à pasta deste) e a página.
    Arquivo(String, u32),
    /// Link para um destino com nome em outro PDF.
    ArquivoNomeado(String, String),
    /// Depois de abrir `PathBuf`: vai à página do destino com esse nome.
    IrDestinoEm(PathBuf, String),
    /// Clique num marcador: escolhe e vai à página dele.
    Escolher(usize),
    /// Abre o campo de nome para um marcador novo (na página atual, depois do escolhido).
    Novo,
    /// Abre o campo de nome para um marcador novo dentro do escolhido.
    NovoDentro,
    /// Sobe, desce, entra no de cima ou sai do pai (com os de dentro).
    Mover(MoverMarcador),
    /// O escolhido passa a levar à página atual.
    PaginaAtual,
    /// Abre o campo de nome para renomear o escolhido.
    Renomear,
    Nome(String),
    Confirmar,
    Cancelar,
    Excluir,
    /// Texto que filtra a lista de marcadores.
    Filtro(String),
    /// Painel Links: abre o campo do destino do link `indice` da página atual.
    EditarLink(usize, String),
    TextoLink(String),
    ConfirmarLink,
    CancelarLink,
    ApagarLink(usize),
    /// Contorno do link `indice` (`None` = invisível).
    BordaLink(usize, Option<BordaLink>),
    /// Liga a ferramenta Link para arrastar a nova área do link `indice`.
    RedesenharLink(usize),
    /// Destinos nomeados: nome digitado, criar na página atual, levar à página atual, apagar.
    NomeDestino(String),
    CriarDestino,
    DestinoAqui(String),
    ApagarDestino(String),
}

/// O campo de nome aberto no painel Marcadores.
#[derive(Debug, Clone)]
pub enum EdicaoMarcador {
    Novo(String),
    /// Dentro do marcador de índice `usize`.
    Dentro(usize, String),
    Renomear(usize, String),
}

/// O que os dois painéis mostram, lido quando o painel abre.
#[derive(Debug, Default)]
pub struct Navegacao {
    pub marcadores: Vec<Marcador>,
    pub anexos: Vec<Anexo>,
    /// Marcador escolhido (índice em `marcadores`), alvo de Renomear e Excluir.
    pub escolhido: Option<usize>,
    pub edicao: Option<EdicaoMarcador>,
    /// Procurar nos marcadores: só os que têm esse texto no título aparecem.
    pub filtro: String,
    /// Link sendo editado: página, índice em /Annots e o destino digitado.
    pub link: Option<(u32, usize, String)>,
    /// Links da página já lidos: (página, versão do documento, links). O painel desenha a cada
    /// movimento do mouse, e ler percorria a árvore de páginas inteira.
    links_lidos: std::cell::RefCell<Option<(u32, u64, std::rc::Rc<Vec<featherpdf_core::LinkPdf>>)>>,
    /// Destinos nomeados já lidos, por versão do documento (como os links).
    destinos_lidos: std::cell::RefCell<Option<(u64, std::rc::Rc<Vec<featherpdf_core::DestinoNomeado>>)>>,
    /// Nome digitado para o destino novo.
    pub destino_novo: String,
    /// Site clicado uma vez: só abre no segundo clique, depois de o domínio aparecer na barra.
    site_pedido: Option<String>,
}

/// Cores do contorno de link: azul (o de sempre nos leitores), preto, vermelho, verde e cinza.
const CORES_LINK: [[f32; 3]; 5] = [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [0.8, 0.1, 0.1], [0.1, 0.55, 0.2], [0.55, 0.55, 0.55]];

/// Como o destino aparece no campo: o endereço, o número da página ou "outro.pdf#3".
fn destino_em_texto(d: &Option<Destino>) -> String {
    match d {
        Some(Destino::Endereco(u)) => u.clone(),
        Some(Destino::Pagina(p)) => p.to_string(),
        Some(Destino::Arquivo(f, 1)) => f.clone(),
        Some(Destino::Arquivo(f, p)) => format!("{f}#{p}"),
        Some(Destino::ArquivoNomeado(f, n)) => format!("{f}#{n}"),
        None => String::new(),
    }
}

/// O que se digitou no campo: número é página; "outro.pdf" ou "pasta/outro.pdf#3" é outro PDF (na
/// página depois do #, ou no destino com esse nome: "outro.pdf#Capítulo 2"); o resto, endereço (o motor põe https:// ou mailto:).
pub(crate) fn destino_do_texto(t: &str) -> Destino {
    let t = t.trim();
    if let Ok(n) = t.parse::<u32>() { return Destino::Pagina(n); }
    if let Some((f, depois)) = t.rsplit_once('#').filter(|(f, _)| !f.contains("://") && f.to_lowercase().ends_with(".pdf")) {
        let depois = depois.trim();
        return match depois.parse::<u32>() {
            Ok(p) => Destino::Arquivo(f.to_string(), p.max(1)),
            Err(_) if depois.is_empty() => Destino::Arquivo(f.to_string(), 1),
            Err(_) => Destino::ArquivoNomeado(f.to_string(), depois.to_string()),
        };
    }
    if !t.contains("://") && t.to_lowercase().ends_with(".pdf") { return Destino::Arquivo(t.to_string(), 1); }
    Destino::Endereco(t.to_string())
}

/// O caminho do link para gravar: relativo à pasta do PDF quando o arquivo está nela ou abaixo
/// (o par continua funcionando se a pasta for copiada para outro lugar), com "/".
pub(crate) fn caminho_para_link(arquivo: &std::path::Path, pdf: Option<&std::path::Path>) -> String {
    let base = pdf.and_then(std::path::Path::parent);
    let c = base.and_then(|b| arquivo.strip_prefix(b).ok()).unwrap_or(arquivo);
    c.to_string_lossy().replace('\\', "/")
}

/// Acima disto o painel Marcadores mostra um por linha (título comprido com reticências e inteiro na dica).
const MARCADORES_INTEIROS: usize = 300;
/// Altura de cada um na lista de muitos: texto 13 e as folgas do botão, mais 1 de vão.
const ALTURA_MARCADOR: f32 = 26.0;

impl App {
    /// Vai à página `p` e, com `topo` (/XYZ, /FitH… de marcador ou link), rola até essa altura, não só até a página.
    /// No texto corrido, o IrPagina já basta (lá não há página desenhada).
    pub(crate) fn ir_para_ponto(&mut self, p: u32, topo: Option<f32>) -> Task<Msg> {
        let ir = self.update_interno(Msg::IrPagina(p));
        if self.leitura && self.leitura_corrida { return ir; }
        match topo.and_then(|t| self.deslocamento_do_topo(p, t)) { Some(dy) => self.rolar_para_em(p, dy), None => ir }
    }

    /// O PDF de um link para outro arquivo, a partir da pasta deste; `None` (com aviso) se não é PDF ou não está lá.
    fn pdf_do_link(&mut self, f: &str) -> Option<PathBuf> {
        let base = self.aberto.as_ref().and_then(|a| a.pdf.origem()).and_then(std::path::Path::parent).map(std::path::Path::to_path_buf);
        let caminho = std::path::Path::new(f);
        let caminho = if caminho.is_absolute() { caminho.to_path_buf() } else { base.unwrap_or_default().join(caminho) };
        if !caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) { self.status = trf!("O link aponta para {f}, que não é PDF: não abre aqui."); return None; }
        if !caminho.is_file() { self.status = trf!("Não achei {}: o arquivo do link não está lá.", caminho.display()); return None; }
        Some(caminho)
    }

    pub fn ler_navegacao(&mut self) {
        let (escolhido, filtro, link) = (self.navegacao.escolhido, std::mem::take(&mut self.navegacao.filtro), self.navegacao.link.take());
        let destino_novo = std::mem::take(&mut self.navegacao.destino_novo);
        self.navegacao = self.aberto.as_ref()
            .map(|a| Navegacao { marcadores: a.pdf.marcadores(), anexos: a.pdf.anexos(), ..Default::default() })
            .unwrap_or_default();
        self.navegacao.escolhido = escolhido.filter(|&i| i < self.navegacao.marcadores.len());
        self.navegacao.filtro = filtro;
        self.navegacao.link = link;
        self.navegacao.destino_novo = destino_novo;
    }

    pub fn update_nav(&mut self, m: Nv) -> Task<Msg> {
        match m {
            Nv::Salvar(i) => {
                let nome = self.navegacao.anexos.get(i).map(|a| a.nome.clone()).unwrap_or_default();
                let Some(doc) = self.id_aberto() else { return Task::none() };
                return Task::perform(async move {
                    rfd::AsyncFileDialog::new().set_file_name(nome).save_file().await.map(|h| h.path().to_path_buf())
                }, move |d| Msg::Nav(Nv::Destino(doc, i, d)));
            }
            Nv::Anexar => {
                let Some(doc) = self.id_aberto() else { return Task::none() };
                return Task::perform(async move {
                    rfd::AsyncFileDialog::new().set_title(tr("Anexar arquivo ao PDF")).pick_file().await.map(|h| h.path().to_path_buf())
                }, move |c| Msg::Nav(Nv::Anexado(doc, c)));
            }
            Nv::AnexarComentario => {
                let (Some(doc), pagina) = (self.id_aberto(), self.pagina) else { return Task::none() };
                return Task::perform(async move {
                    rfd::AsyncFileDialog::new().set_title(tr("Arquivo para o comentário de clipe")).pick_file().await.map(|h| h.path().to_path_buf())
                }, move |c| Msg::Nav(Nv::AnexadoComentario(doc, pagina, c)));
            }
            Nv::AnexadoComentario(_, _, None) => {}
            Nv::AnexadoComentario(doc, _, Some(_)) if Some(doc) != self.id_aberto() => self.status = tr("O documento mudou: nada foi anexado.").into(),
            Nv::AnexadoComentario(_, pagina, Some(caminho)) => {
                return self.editar_fora(tr("Anexando…"), move |pdf| {
                    const TETO: u64 = 256 << 20;
                    let m = std::fs::metadata(&caminho).map_err(|e| trf!("Não consegui ler o arquivo: {e}"))?;
                    if m.len() > TETO { return Err(tr("Arquivo grande demais para anexar (mais de 256 MB).").into()); }
                    let bytes = std::fs::read(&caminho).map_err(|e| trf!("Não consegui ler o arquivo: {e}"))?;
                    let nome = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "anexo".into());
                    pdf.anexar_em_comentario(pagina, &nome, bytes).map(|()| trf!("Clipe com \"{nome}\" no canto da página {pagina}; o arquivo está no painel Anexos. Ctrl+Z desfaz."))
                });
            }
            Nv::Anexado(_, None) => {}
            Nv::Anexado(doc, Some(_)) if Some(doc) != self.id_aberto() => self.status = tr("O documento mudou: nada foi anexado.").into(),
            Nv::Anexado(_, Some(caminho)) => {
                // Lê e comprime fora da janela (até 256 MB).
                return self.editar_fora(tr("Anexando…"), move |pdf| {
                    // Teto: o anexo vai inteiro para a memória e para o arquivo salvo.
                    const TETO: u64 = 256 << 20;
                    let m = std::fs::metadata(&caminho).map_err(|e| trf!("Não consegui ler o arquivo: {e}"))?;
                    if m.len() > TETO { return Err(tr("Arquivo grande demais para anexar (mais de 256 MB).").into()); }
                    let bytes = std::fs::read(&caminho).map_err(|e| trf!("Não consegui ler o arquivo: {e}"))?;
                    let nome = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "anexo".into());
                    pdf.anexar(&nome, bytes).map(|n| trf!("\"{n}\" anexado ao PDF. Ctrl+Z desfaz."))
                });
            }
            Nv::AbrirAnexo(i) => {
                let Some(a) = &self.aberto else { return Task::none() };
                let (nome, bytes) = match a.pdf.anexo(i) { Ok(x) => x, Err(e) => { self.status = crate::idioma::tr_erro(&e); return Task::none() } };
                if !e_pdf(&bytes) { self.status = trf!("“{nome}” não é PDF: use Salvar… e abra com o programa dele."); return Task::none(); }
                // Comentário sem desenho ganha um (como ao abrir um arquivo); aí a tela desenha do documento.
                let aberto = featherpdf_core::DocumentoPdf::de_bytes(&bytes, None).and_then(|mut pdf| {
                    let bytes = if pdf.desenhar_comentarios_sem_aparencia() > 0 { pdf.serializar()? } else { bytes };
                    Ok((featherpdf_io::Visualizador::novo(bytes)?, pdf))
                });
                match aberto {
                    Ok((vis, pdf)) => {
                        let t = self.nova_aba(pdf, vis);
                        self.status = trf!("Anexo “{nome}” aberto numa aba nova (Ctrl+S pede onde salvar).");
                        return t;
                    }
                    Err(e) => self.status = trf!("Não consegui abrir o anexo: {}", crate::idioma::tr_erro(&e)),
                }
            }
            Nv::IrPonto(p, topo) => return self.ir_para_ponto(p, topo),
            Nv::RemoverAnexo(i) => {
                let tarefa = self.editar(move |pdf| pdf.remover_anexo(i).map(|()| tr("Anexo tirado do PDF. Ctrl+Z desfaz.").to_string()));
                self.ler_navegacao();
                return tarefa;
            }
            Nv::Escolher(i) => {
                self.navegacao.escolhido = Some(i);
                self.navegacao.edicao = None;
                if let Some((p, topo)) = self.navegacao.marcadores.get(i).map(|m| (m.pagina, m.topo)).filter(|m| m.0 > 0) {
                    return self.ir_para_ponto(p, topo);
                }
                self.status = tr("Este marcador não aponta para uma página do documento.").into();
            }
            Nv::Novo => self.navegacao.edicao = Some(EdicaoMarcador::Novo(trf!("Página {}", self.pagina))),
            Nv::NovoDentro => if let Some(i) = self.navegacao.escolhido {
                self.navegacao.edicao = Some(EdicaoMarcador::Dentro(i, trf!("Página {}", self.pagina)));
            },
            Nv::Mover(para) => if let Some(i) = self.navegacao.escolhido {
                self.navegacao.edicao = None;
                let mut novo = None;
                let tarefa = self.editar(|pdf| pdf.mover_marcador(i, para).map(|n| { novo = Some(n); tr("Marcador movido. Ctrl+Z desfaz.").to_string() }));
                if novo.is_some() { self.navegacao.escolhido = novo; }
                return tarefa;
            },
            Nv::PaginaAtual => if let Some(i) = self.navegacao.escolhido {
                let pagina = self.pagina;
                return self.editar(move |pdf| pdf.trocar_pagina_marcador(i, pagina)
                    .map(|()| trf!("O marcador agora leva à página {pagina}. Ctrl+Z desfaz.")));
            },
            Nv::Renomear => if let Some(i) = self.navegacao.escolhido {
                let nome = self.navegacao.marcadores.get(i).map(|m| m.titulo.clone()).unwrap_or_default();
                self.navegacao.edicao = Some(EdicaoMarcador::Renomear(i, nome));
            },
            Nv::Nome(t) => match &mut self.navegacao.edicao {
                Some(EdicaoMarcador::Novo(n) | EdicaoMarcador::Dentro(_, n) | EdicaoMarcador::Renomear(_, n)) => *n = t,
                None => {}
            },
            Nv::Cancelar => self.navegacao.edicao = None,
            Nv::Filtro(t) => self.navegacao.filtro = t,
            Nv::EditarLink(i, atual) => self.navegacao.link = Some((self.pagina, i, atual)),
            Nv::TextoLink(t) => if let Some((_, _, x)) = &mut self.navegacao.link { *x = t },
            Nv::CancelarLink => self.navegacao.link = None,
            Nv::ConfirmarLink => if let Some((pagina, i, t)) = self.navegacao.link.take() {
                let destino = destino_do_texto(&t);
                return self.editar(move |pdf| pdf.trocar_destino_link(pagina, i, destino).map(|()| tr("Destino do link trocado. Ctrl+Z desfaz.").to_string()));
            },
            Nv::ApagarLink(i) => {
                self.navegacao.link = None;
                let pagina = self.pagina;
                return self.editar(move |pdf| pdf.apagar_link(pagina, i).map(|()| tr("Link apagado. Ctrl+Z desfaz.").to_string()));
            }
            Nv::BordaLink(i, borda) => {
                let pagina = self.pagina;
                let msg = if borda.is_some() { tr("Contorno do link trocado. Ctrl+Z desfaz.") } else { tr("Link sem contorno. Ctrl+Z desfaz.") };
                return self.editar(move |pdf| pdf.trocar_borda_link(pagina, i, borda).map(|()| msg.to_string()));
            }
            Nv::RedesenharLink(i) => if let Some(id) = self.id_aberto() {
                let _ = self.update_ins(crate::inserir::Ins::Ferramenta(crate::inserir::Insercao::Link));
                self.ins.redesenhar_link = Some((id, self.pagina, i));
                self.status = trf!("Arraste a nova área do link na página {}.", self.pagina);
            },
            Nv::NomeDestino(t) => self.navegacao.destino_novo = t,
            Nv::CriarDestino => {
                let (nome, pagina) = (self.navegacao.destino_novo.trim().to_string(), self.pagina);
                let tarefa = self.editar(move |pdf| pdf.criar_destino_nomeado(&nome, pagina).map(|()| trf!("Destino “{nome}” criado na página {pagina}.")));
                if self.ultima_edicao_ok { self.navegacao.destino_novo.clear(); }
                return tarefa;
            }
            Nv::DestinoAqui(nome) => {
                let pagina = self.pagina;
                return self.editar(move |pdf| pdf.trocar_pagina_destino_nomeado(&nome, pagina).map(|()| trf!("“{nome}” agora leva à página {pagina}.")));
            }
            Nv::ApagarDestino(nome) => return self.editar(move |pdf| pdf.apagar_destino_nomeado(&nome)
                .map(|()| trf!("Destino “{nome}” apagado: links que usam o nome não levam mais a lugar nenhum. Ctrl+Z desfaz."))),
            Nv::Confirmar => {
                let Some(edicao) = self.navegacao.edicao.take() else { return Task::none() };
                return match edicao {
                    EdicaoMarcador::Novo(nome) => {
                        let (pagina, depois_de) = (self.pagina, self.navegacao.escolhido);
                        let mut criado = None;
                        let tarefa = self.editar(|pdf| pdf.criar_marcador(&nome, pagina, depois_de)
                            .map(|i| { criado = Some(i); trf!("Marcador \"{}\" criado na página {pagina}. Ctrl+Z desfaz.", nome.trim()) }));
                        if criado.is_some() { self.navegacao.escolhido = criado; }
                        tarefa
                    }
                    EdicaoMarcador::Dentro(pai, nome) => {
                        let pagina = self.pagina;
                        let mut criado = None;
                        let tarefa = self.editar(|pdf| pdf.criar_marcador_dentro(&nome, pagina, pai)
                            .map(|i| { criado = Some(i); trf!("Marcador \"{}\" criado na página {pagina}, dentro do escolhido. Ctrl+Z desfaz.", nome.trim()) }));
                        if criado.is_some() { self.navegacao.escolhido = criado; }
                        tarefa
                    }
                    EdicaoMarcador::Renomear(i, nome) => self.editar(move |pdf| pdf.renomear_marcador(i, &nome)
                        .map(|()| tr("Marcador renomeado. Ctrl+Z desfaz.").to_string())),
                };
            }
            Nv::DosTitulos => return self.editar_fora(tr("Procurando os títulos…"), |pdf| pdf.marcadores_dos_titulos()
                .map(|n| trf!("{n} marcador(es) criado(s) pelos títulos (letra maior que o texto). Ctrl+Z desfaz."))),
            Nv::Excluir => if let Some(i) = self.navegacao.escolhido {
                self.navegacao.edicao = None;
                let tarefa = self.editar(move |pdf| pdf.excluir_marcador(i).map(|()| tr("Marcador excluído (com os de dentro). Ctrl+Z desfaz.").to_string()));
                self.navegacao.escolhido = None;
                return tarefa;
            },
            Nv::Destino(_, _, None) => {}
            Nv::Destino(doc, _, Some(_)) if Some(doc) != self.id_aberto() => self.status = tr("O documento mudou: o anexo não foi salvo.").into(),
            Nv::Site(url) if !self.config.abrir_sites => self.status = trf!("Link para {url} (abrir sites está desligado nas Configurações)."),
            // O texto do link pode dizer um site e apontar outro: o primeiro clique mostra o domínio.
            Nv::Site(url) if self.navegacao.site_pedido.as_deref() != Some(url.as_str()) => {
                self.status = trf!("Abrir {} no navegador? Clique no link de novo para abrir.", dominio(&url));
                self.navegacao.site_pedido = Some(url);
            }
            Nv::Site(url) => self.status = match { self.navegacao.site_pedido = None; abrir_site(&url) } {
                Ok(()) => trf!("Abrindo {url} no navegador."),
                Err(e) => trf!("Não consegui abrir {url}: {e}"),
            },
            // Só abre PDF, no próprio app: um link nunca roda programa.
            Nv::Arquivo(f, pagina) => if let Some(caminho) = self.pdf_do_link(&f) { return self.abrir_na_pagina(caminho, pagina); },
            Nv::ArquivoNomeado(f, nome) => if let Some(caminho) = self.pdf_do_link(&f) {
                return self.abrir_e(caminho.clone(), Msg::Nav(Nv::IrDestinoEm(caminho, nome)));
            },
            // Outro arquivo abriu no lugar (pediu senha, outra abertura no meio): não procura nele.
            Nv::IrDestinoEm(arquivo, nome) => if let Some(a) = self.aberto.as_ref().filter(|a| a.pdf.origem() == Some(arquivo.as_path())) {
                match a.pdf.destinos_nomeados().into_iter().find(|d| d.nome == nome).and_then(|d| Some((d.pagina?, d.topo))) {
                    Some((p, topo)) => return self.ir_para_ponto(p, topo),
                    None => self.status = trf!("Este PDF não tem o destino “{nome}”: ficou na primeira página."),
                }
            },
            Nv::Destino(_, i, Some(destino)) => if let Some(a) = &self.aberto {
                match a.pdf.anexo(i).and_then(|(_, b)| featherpdf_io::gravar_atomico(&destino, &b)) {
                    Ok(()) => self.avisar_salvo(trf!("Anexo salvo em {}", destino.display()), destino),
                    Err(e) => self.status = trf!("Não consegui salvar o anexo: {e}"),
                }
            },
        }
        Task::none()
    }

    /// Áreas clicáveis por cima dos links da página `n` (tamanho na tela `l` × `a`), na ferramenta Selecionar.
    // shortcut: relê os links do lopdf a cada desenho da tela (poucas anotações por página); guardar por página se pesar.
    pub fn camada_links(&self, n: u32, l: f32, a: f32) -> Option<Element<'_, Msg>> {
        if self.ferramenta != crate::Ferramenta::Selecionar { return None; }
        let ab = self.aberto.as_ref()?;
        let links = ab.pdf.links_com_topo(n);
        if links.is_empty() { return None; }
        let (pagina, giro) = ab.geometria_vista(n).ok()?;
        let mut pilha = Stack::new().width(l).height(a);
        for (caixa, destino, topo) in links {
            let r = crate::edicao::na_tela(caixa, pagina, giro, self.zoom);
            let (msg, dica) = match destino {
                Destino::Pagina(p) => (Msg::Nav(Nv::IrPonto(p, topo)), trf!("Ir para a página {p}")),
                Destino::Endereco(url) => (Msg::Nav(Nv::Site(url.clone())), url),
                Destino::Arquivo(f, p) => (Msg::Nav(Nv::Arquivo(f.clone(), p)), trf!("Abrir {f} na página {p}")),
                Destino::ArquivoNomeado(f, n) => (Msg::Nav(Nv::ArquivoNomeado(f.clone(), n.clone())), trf!("Abrir {f} em “{n}”")),
            };
            let area = mouse_area(Space::new(r.width.max(4.0), r.height.max(4.0))).on_press(msg).cursor_icon(CursorIcon::Pointer);
            pilha = pilha.push(column![
                Space::with_height(r.y.max(0.0)),
                row![Space::with_width(r.x.max(0.0)), tooltip(area, dica, TooltipPosition::Bottom).style(tema::estilo_dica)],
            ]);
        }
        Some(pilha.into())
    }

    pub fn painel_marcadores(&self) -> Element<'_, Msg> {
        let muted = tema::COR_TEXTO_MUTED();
        let nv = &self.navegacao;
        let tem_doc = self.aberto.is_some();
        let acao = |icone: &'static str, dica: &'static str, msg: Option<Msg>| -> Element<'_, Msg> {
            let b = button(icones::icone(icone, 16.)).padding([4, 6]).style(tema::estilo_botao_pequeno(false));
            tooltip(match msg { Some(m) => b.on_press(m), None => b }, dica, TooltipPosition::Bottom).style(tema::estilo_dica).into()
        };
        let com_escolha = |msg: Msg| nv.escolhido.map(|_| msg);
        let barra = row![
            acao("plus", tr("Novo marcador na página atual"), tem_doc.then_some(Msg::Nav(Nv::Novo))),
            acao("copy-plus", tr("Novo marcador dentro do escolhido"), com_escolha(Msg::Nav(Nv::NovoDentro))),
            acao("pencil", tr("Renomear o marcador escolhido"), com_escolha(Msg::Nav(Nv::Renomear))),
            acao("link", tr("O escolhido passa a levar à página atual"), com_escolha(Msg::Nav(Nv::PaginaAtual))),
            acao("trash", tr("Excluir o marcador escolhido (e os de dentro)"), com_escolha(Msg::Nav(Nv::Excluir))),
            acao("wand", tr("Criar marcadores pelos títulos (letra maior que o texto)"),
                (tem_doc && nv.marcadores.is_empty()).then_some(Msg::Nav(Nv::DosTitulos))),
        ].spacing(4);
        let mover = row![
            acao("chevron-up", tr("Subir"), com_escolha(Msg::Nav(Nv::Mover(MoverMarcador::Subir)))),
            acao("chevron-down", tr("Descer"), com_escolha(Msg::Nav(Nv::Mover(MoverMarcador::Descer)))),
            acao("indent-increase", tr("Pôr dentro do marcador de cima"), com_escolha(Msg::Nav(Nv::Mover(MoverMarcador::Dentro)))),
            acao("indent-decrease", tr("Tirar de dentro (sobe um nível)"), com_escolha(Msg::Nav(Nv::Mover(MoverMarcador::Fora)))),
        ].spacing(4);
        let mut corpo = column![barra, mover].spacing(8);
        if let Some(edicao) = &nv.edicao {
            let (rotulo, nome) = match edicao {
                EdicaoMarcador::Novo(n) => (trf!("Marcador novo na página {}", self.pagina), n),
                EdicaoMarcador::Dentro(_, n) => (trf!("Marcador novo na página {}, dentro do escolhido", self.pagina), n),
                EdicaoMarcador::Renomear(_, n) => (tr("Novo nome").to_string(), n),
            };
            corpo = corpo.push(column![
                text(rotulo).size(12).color(muted),
                text_input(tr("Nome do marcador"), nome).on_input(|t| Msg::Nav(Nv::Nome(t))).on_submit(Msg::Nav(Nv::Confirmar)).padding([5, 8]).size(13),
                row![
                    Space::with_width(Length::FILL),
                    feather_ui::dialogo::botao_secundario(tr("Cancelar"), Some(Msg::Nav(Nv::Cancelar))),
                    feather_ui::dialogo::botao_primario("OK", (!nome.trim().is_empty()).then_some(Msg::Nav(Nv::Confirmar))),
                ].spacing(6),
            ].spacing(4));
        }
        if nv.marcadores.is_empty() {
            return corpo.push(text(tr("Este PDF não tem marcadores (sumário). Use + para criar um na página atual, ou a varinha para criar pelos títulos.")).size(13).color(muted)).into();
        }
        // Destaque: o escolhido; sem escolha, o último marcador que começa até a página atual.
        let atual_i = nv.escolhido.or_else(|| nv.marcadores.iter().enumerate().filter(|(_, m)| m.pagina > 0 && m.pagina <= self.pagina)
            .max_by_key(|(i, m)| (m.pagina, *i)).map(|(i, _)| i));
        corpo = corpo.push(text_input(tr("Procurar nos marcadores"), &nv.filtro).on_input(|t| Msg::Nav(Nv::Filtro(t))).padding([5, 8]).size(13));
        let filtro = nv.filtro.trim();
        let visiveis: Vec<usize> = nv.marcadores.iter().enumerate()
            .filter(|(_, m)| filtro.is_empty() || !featherpdf_core::achar_sem_caixa(&m.titulo, filtro).is_empty()).map(|(i, _)| i).collect();
        if visiveis.is_empty() {
            return corpo.push(text(trf!("Nenhum marcador com “{}”.", filtro)).size(13).color(muted)).into();
        }
        // Muitos (livro, norma técnica): só os que estão à vista são montados, e para isso cada um ocupa uma linha só.
        let muitos = visiveis.len() > MARCADORES_INTEIROS;
        let total = visiveis.len();
        let linha = move |k: usize| -> Element<'_, Msg> {
            let i = visiveis[k];
            let m = &nv.marcadores[i];
            let titulo = text(m.titulo.clone()).size(13).width(Length::FILL);
            let b = button(row![
                Space::with_width(((m.nivel - 1).min(6) * 14) as f32),
                if muitos { titulo.no_wrap().ellipsis() } else { titulo },
                text(if m.pagina > 0 { m.pagina.to_string() } else { String::new() }).size(12).color(muted),
            ].spacing(6).align_y(Align::Center)).width(Length::FILL).padding([4, 6])
                .style(tema::estilo_botao_pequeno(Some(i) == atual_i)).on_press(Msg::Nav(Nv::Escolher(i)));
            if muitos { tooltip(b, m.titulo.as_str(), TooltipPosition::Bottom).style(tema::estilo_dica).into() } else { b.into() }
        };
        let lista: Element<'_, Msg> = if muitos { pelicano::widget::virtual_list(total, ALTURA_MARCADOR, linha).into() }
            else { column((0..total).map(linha)).spacing(1).into() };
        corpo.push(scrollable(lista).height(Length::FILL)).into()
    }

    /// Links da página atual: para onde cada um vai, trocar o destino e apagar.
    pub fn painel_links(&self) -> Element<'_, Msg> {
        let muted = tema::COR_TEXTO_MUTED();
        let Some(a) = &self.aberto else { return text("").into() };
        let links = {
            let mut lidos = self.navegacao.links_lidos.borrow_mut();
            match &*lidos {
                Some((p, g, l)) if *p == self.pagina && *g == self.geracao_fundos => l.clone(),
                _ => {
                    let l = std::rc::Rc::new(a.pdf.links_da_pagina(self.pagina));
                    *lidos = Some((self.pagina, self.geracao_fundos, l.clone()));
                    l
                }
            }
        };
        let botao = |nome: &'static str, msg: Option<Msg>| button(icones::icone(nome, 14.)).padding(4).style(tema::estilo_botao_pequeno(false)).on_press_maybe(msg);
        let mut lista = column![text(if links.is_empty() { trf!("A página {} não tem links. Crie um na aba Editar (Link).", self.pagina) }
            else { trf!("{} link(s) na página {}. Número leva à página; o resto vira endereço de site ou e-mail.", links.len(), self.pagina) }).size(12).color(muted)].spacing(8);
        for l in links.iter() {
            match &self.navegacao.link {
                Some((p, i, t)) if *p == self.pagina && *i == l.indice => {
                    let i = l.indice;
                    let atual = l.borda;
                    let (cor, largura) = atual.map_or(([0.0, 0.0, 1.0], 1.0), |b| (b.cor, b.largura));
                    let estilo = |rotulo: &'static str, e: Option<EstiloBorda>| button(text(tr(rotulo)).size(11.5)).padding([3, 6])
                        .style(tema::estilo_botao_pequeno(atual.map(|b| b.estilo) == e))
                        .on_press(Msg::Nav(Nv::BordaLink(i, e.map(|estilo| BordaLink { cor, largura, estilo }))));
                    let mut cores = row![].spacing(4);
                    for c in CORES_LINK {
                        let escolhida = atual.is_some_and(|b| b.cor == c);
                        let estilo_atual = atual.map_or(EstiloBorda::Cheia, |b| b.estilo);
                        cores = cores.push(button(Space::new(14, 14)).padding(0).width(18).height(18).style(move |_, _| Style {
                            background: Some(Background::Color(Color::rgb(c[0], c[1], c[2]))),
                            border: Border { radius: [4.0; 4], width: if escolhida { 2.0 } else { 1.0 }, color: if escolhida { tema::COR_AZUL_ACENTO() } else { tema::COR_BORDA() } },
                            ..Default::default()
                        }).on_press(Msg::Nav(Nv::BordaLink(i, Some(BordaLink { cor: c, largura, estilo: estilo_atual })))));
                    }
                    lista = lista.push(column![
                        row![
                            text_input(tr("Página ou endereço"), t).on_input(|t| Msg::Nav(Nv::TextoLink(t))).on_submit(Msg::Nav(Nv::ConfirmarLink)).padding([4, 8]).size(13),
                            botao("check", (!t.trim().is_empty()).then_some(Msg::Nav(Nv::ConfirmarLink))),
                            botao("x", Some(Msg::Nav(Nv::CancelarLink))),
                        ].spacing(4).align_y(Align::Center),
                        text(tr("Contorno")).size(11.5).color(muted),
                        row![estilo("Nenhum", None), estilo("Cheio", Some(EstiloBorda::Cheia)), estilo("Tracejado", Some(EstiloBorda::Tracejada)), estilo("Sublinhado", Some(EstiloBorda::Sublinhado))].spacing(4),
                        cores,
                        button(row![icones::icone("crop", 14.), text(tr("Redesenhar a área clicável")).size(12)].spacing(6).align_y(Align::Center))
                            .padding([4, 8]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Nav(Nv::RedesenharLink(i))),
                    ].spacing(6));
                }
                _ => {
                    let rotulo = match &l.destino {
                        Some(Destino::Endereco(u)) => u.clone(),
                        Some(Destino::Pagina(p)) => trf!("Página {p}"),
                        Some(Destino::Arquivo(f, p)) => trf!("{f} · página {p}"),
                        Some(Destino::ArquivoNomeado(f, n)) => format!("{f} · “{n}”"),
                        None => tr("Outra ação (arquivo, programa ou script): não abre aqui").into(),
                    };
                    lista = lista.push(row![
                        icones::icone("link", 15.),
                        text(rotulo).size(13).width(Length::FILL),
                        botao("pencil", Some(Msg::Nav(Nv::EditarLink(l.indice, destino_em_texto(&l.destino))))),
                        botao("trash", Some(Msg::Nav(Nv::ApagarLink(l.indice)))),
                    ].spacing(6).align_y(Align::Center));
                }
            }
        }
        // Destinos nomeados: o que "outro.pdf#nome" e links pelo nome usam.
        let destinos = {
            let mut lidos = self.navegacao.destinos_lidos.borrow_mut();
            match &*lidos {
                Some((g, d)) if *g == self.geracao_fundos => d.clone(),
                _ => {
                    let d = std::rc::Rc::new(a.pdf.destinos_nomeados());
                    *lidos = Some((self.geracao_fundos, d.clone()));
                    d
                }
            }
        };
        let nome = &self.navegacao.destino_novo;
        let pode_criar = !nome.trim().is_empty() && !destinos.iter().any(|d| d.nome == nome.trim());
        lista = lista.push(Space::with_height(8)).push(text(tr("Destinos nomeados")).size(13))
            .push(text(tr("Um nome para uma página, que outros PDFs e links usam e que não muda quando páginas entram ou saem.")).size(12).color(muted))
            .push(row![
                text_input(tr("Nome do destino na página atual"), nome).on_input(|t| Msg::Nav(Nv::NomeDestino(t)))
                    .on_submit_maybe(pode_criar.then_some(Msg::Nav(Nv::CriarDestino))).padding([4, 8]).size(13),
                botao("plus", pode_criar.then_some(Msg::Nav(Nv::CriarDestino))),
            ].spacing(4).align_y(Align::Center));
        for d in destinos.iter() {
            let pagina = d.pagina.map_or_else(|| tr("sem página").to_string(), |p| trf!("p. {p}"));
            lista = lista.push(row![
                button(text(d.nome.clone()).size(13)).width(Length::FILL).padding([3, 6]).style(tema::estilo_botao_pequeno(false))
                    .on_press_maybe(d.pagina.map(|p| Msg::Nav(Nv::IrPonto(p, d.topo)))),
                text(pagina).size(11.5).color(muted),
                tooltip(botao("link", Some(Msg::Nav(Nv::DestinoAqui(d.nome.clone())))), tr("Passa a levar à página atual"), TooltipPosition::Bottom).style(tema::estilo_dica),
                tooltip(botao("trash", Some(Msg::Nav(Nv::ApagarDestino(d.nome.clone())))), tr("Apagar o destino"), TooltipPosition::Bottom).style(tema::estilo_dica),
            ].spacing(6).align_y(Align::Center));
        }
        scrollable(lista).height(Length::FILL).into()
    }

    pub fn painel_anexos(&self) -> Element<'_, Msg> {
        let muted = tema::COR_TEXTO_MUTED();
        let anexar = button(row![icones::icone("paperclip", 14.), text(tr("Anexar arquivo…")).size(12.5)].spacing(6).align_y(Align::Center))
            .padding([5, 10]).style(tema::estilo_botao_pequeno(false)).on_press_maybe(self.aberto.is_some().then_some(Msg::Nav(Nv::Anexar)));
        if self.navegacao.anexos.is_empty() {
            return column![anexar, text(tr("Este PDF não tem arquivos anexados.")).size(13).color(muted)].spacing(10).into();
        }
        let mut lista = column![anexar].spacing(8);
        for (i, a) in self.navegacao.anexos.iter().enumerate() {
            // `usize::MAX`: sem /Size e grande demais para medir (não é descomprimido só para isso).
            let tamanho = if a.tamanho == usize::MAX { tr("tamanho não informado").to_string() } else if a.tamanho >= 1024 * 1024 { format!("{} MB", numero(a.tamanho as f64 / 1048576.0, 1)) }
                else { format!("{} KB", numero((a.tamanho as f64 / 1024.0).ceil(), 0)) };
            let tamanho = match a.pagina { Some(p) => trf!("{tamanho} · comentário na página {p}"), None => tamanho };
            lista = lista.push(row![
                icones::icone("file-export", 16.),
                column![text(a.nome.clone()).size(13), text(tamanho).size(11.5).color(muted)].spacing(2).width(Length::FILL),
                button(text(tr("Abrir")).size(12)).padding([4, 8]).style(tema::estilo_botao_pequeno(false))
                    .on_press_maybe(a.nome.to_ascii_lowercase().ends_with(".pdf").then_some(Msg::Nav(Nv::AbrirAnexo(i)))),
                button(text(tr("Salvar…")).size(12)).padding([4, 8]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Nav(Nv::Salvar(i))),
                button(icones::icone("trash", 14.)).padding([4, 6]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Nav(Nv::RemoverAnexo(i))),
            ].spacing(8).align_y(Align::Center));
        }
        scrollable(lista).height(Length::FILL).into()
    }
}

/// Os bytes começam como PDF (`%PDF` no primeiro KB, como os leitores aceitam).
fn e_pdf(b: &[u8]) -> bool { b[..b.len().min(1024)].windows(4).any(|w| w == b"%PDF") }

/// Abre o endereço no navegador padrão. Só http, https e mailto: link de PDF não abre arquivo nem programa.
pub(crate) fn abrir_site(url: &str) -> Result<(), String> {
    let minusculo = url.to_ascii_lowercase();
    if !["http://", "https://", "mailto:"].iter().any(|e| minusculo.starts_with(e)) { return Err(tr("endereço não é de site").into()); }
    let url = &so_assunto_e_texto(url);
    // O rundll32 recebe o endereço inteiro como um argumento (o `cmd /c start` quebraria no `&`).
    let mut comando = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    comando.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// O domínio do endereço (`https://a.b.com/x` → `a.b.com`); `mailto:` fica inteiro, sem a consulta.
fn dominio(url: &str) -> &str {
    let Some((_, sem_esquema)) = url.split_once("://") else { return url.split('?').next().unwrap_or(url) };
    // O navegador lê `\` como `/` em http(s): `https://golpe.net\@banco.com` vai para golpe.net.
    let fim = sem_esquema.find(['/', '?', '#', '\\']).unwrap_or(sem_esquema.len());
    let host = &sem_esquema[..fim];
    // `https://banco.com@golpe.net` vai para golpe.net: o que vem antes do @ é usuário.
    host.rsplit_once('@').map_or(host, |(_, h)| h)
}

/// `mailto:` só com assunto e texto: `?attach=/home/…/.ssh/id_rsa` (de um PDF de fora) anexaria um
/// arquivo seu no rascunho dos programas de e-mail que aceitam `attach`. Outro endereço passa igual.
pub(crate) fn so_assunto_e_texto(url: &str) -> String {
    if !url.to_ascii_lowercase().starts_with("mailto:") { return url.to_string(); }
    let Some((para, consulta)) = url.split_once('?') else { return url.to_string() };
    let ficam: Vec<&str> = consulta.split('&')
        .filter(|p| p.split('=').next().is_some_and(|k| k.eq_ignore_ascii_case("subject") || k.eq_ignore_ascii_case("body"))).collect();
    if ficam.is_empty() { para.to_string() } else { format!("{para}?{}", ficam.join("&")) }
}

#[cfg(test)]
mod testes_site {
    #[test]
    fn dominio_mostra_para_onde_vai() {
        use super::dominio as d;
        assert_eq!(d("https://banco.com.br/login?x=1"), "banco.com.br");
        assert_eq!(d("https://banco.com@golpe.net/x"), "golpe.net");
        assert_eq!(d("https://golpe.net\\@banco.com.br"), "golpe.net");
        assert_eq!(d("mailto:a@b.com?subject=oi"), "mailto:a@b.com");
    }

    #[test]
    fn mailto_sem_anexo() {
        use super::so_assunto_e_texto as f;
        assert_eq!(f("mailto:a@b.com?subject=Oi&attach=/home/u/.ssh/id_rsa&body=x"), "mailto:a@b.com?subject=Oi&body=x");
        assert_eq!(f("MAILTO:a@b.com?Attach=%2Fetc%2Fpasswd"), "MAILTO:a@b.com");
        assert_eq!(f("https://x.com/?attach=1"), "https://x.com/?attach=1");
    }
    #[test]
    fn site_recusa_o_que_nao_e_endereco() {
        assert!(super::abrir_site("file:///c:/windows/calc.exe").is_err());
        assert!(super::abrir_site("javascript:alert(1)").is_err());
    }
}

#[cfg(test)]
mod testes_link {
    use super::*;

    #[test]
    fn texto_do_campo_vira_destino() {
        assert_eq!(destino_do_texto(" 3 "), Destino::Pagina(3));
        assert_eq!(destino_do_texto("exemplo.com"), Destino::Endereco("exemplo.com".into()));
        assert_eq!(destino_em_texto(&Some(Destino::Pagina(7))), "7");
        assert_eq!(destino_do_texto("anexos/Contrato.PDF#3"), Destino::Arquivo("anexos/Contrato.PDF".into(), 3));
        assert_eq!(destino_do_texto("outro.pdf"), Destino::Arquivo("outro.pdf".into(), 1));
        assert_eq!(destino_do_texto("https://site.com/a.pdf"), Destino::Endereco("https://site.com/a.pdf".into()));
        assert_eq!(destino_em_texto(&Some(Destino::Arquivo("a.pdf".into(), 2))), "a.pdf#2");
        let base = std::path::Path::new("/docs/caso/principal.pdf");
        assert_eq!(caminho_para_link(std::path::Path::new("/docs/caso/anexos/b.pdf"), Some(base)), "anexos/b.pdf");
        assert_eq!(caminho_para_link(std::path::Path::new("/outro/c.pdf"), Some(base)), "/outro/c.pdf");
    }
}

#[cfg(test)]
mod testes_anexo {
    use super::*;

    #[test]
    fn anexo_pdf_abre_numa_aba_nova_e_o_resto_nao() {
        let (mut app, _) = App::novo();
        let _ = app.update(Msg::NovoA4);
        let outro = featherpdf_io::criar_a4().unwrap().serializar().unwrap();
        let pdf = &mut app.aberto.as_mut().unwrap().pdf;
        pdf.anexar("contrato.pdf", outro).unwrap();
        pdf.anexar("setup.pdf.exe", b"MZ\x90\x00".to_vec()).unwrap();
        let nomes: Vec<String> = app.aberto.as_ref().unwrap().pdf.anexos().into_iter().map(|a| a.nome).collect();
        let k = |n: &str| nomes.iter().position(|x| x == n).unwrap();
        let _ = app.update(Msg::Nav(Nv::AbrirAnexo(k("setup.pdf.exe"))));
        assert_eq!(app.guias.len(), 1, "programa não abre");
        let _ = app.update(Msg::Nav(Nv::AbrirAnexo(k("contrato.pdf"))));
        assert_eq!(app.guias.len(), 2, "{}", app.status);
        assert!(app.aberto.as_ref().unwrap().pdf.origem().is_none(), "sem arquivo: Ctrl+S pede onde salvar");
    }
}
