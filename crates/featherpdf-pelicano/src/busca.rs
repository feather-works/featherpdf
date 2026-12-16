//! Localizar (Ctrl+F) e Localizar e trocar (Ctrl+H): barra flutuante no canto
//! da mesa, achados em amarelo nas páginas, Enter vai para o próximo.
//! A busca é por linha de texto (os objetos da ferramenta Editar texto); por escolha,
//! diferencia maiúscula e só pega a palavra inteira. Trocar regrava a linha na fonte
//! dela, com Ctrl+Z; os achados saem em CSV. "Procurar numa pasta" lê os PDFs de uma pasta (e das
//! subpastas) fora da janela e lista arquivo, página e trecho; clicar abre o arquivo na página.

use featherpdf_core::{achar, achar_faixas, OpcoesBusca, TipoObjeto};
use feather_ui::{icones, tema};

use pelicano::*;
use pelicano::column;
use crate::compat::*;
use crate::compat::mouse::Cursor;
use crate::compat::canvas::{self, Frame, Geometry};
use crate::edicao::{na_tela, ObjetosDaPagina};
use crate::{App, Msg};

pub fn id_localizar() -> &'static str { "featherpdf.localizar" }
fn id_trocar() -> &'static str { "featherpdf.trocar" }

#[derive(Debug, Clone)]
pub enum Busca {
    /// Abre a barra; `true` mostra também o campo de trocar.
    Abrir(bool),
    Fechar,
    Termo(String),
    Novo(String),
    Proximo,
    Anterior,
    Trocar,
    TrocarTudo,
    /// Liga/desliga refazer o parágrafo ao trocar.
    Refluxo,
    Maiusculas(bool),
    Palavra(bool),
    Acentos(bool),
    Variacoes(bool),
    /// Pede onde gravar os achados: em CSV (`false`) ou num PDF de resumo (`true`).
    Exportar(bool),
    /// O arquivo pronto (CSV ou PDF) e o destino escolhido.
    Gravar(Vec<u8>, Option<std::path::PathBuf>),
    /// Páginas, campos e anexos lidos fora da janela; `Some(i)` volta ao achado `i` (depois de trocar).
    Lido((usize, u64), std::sync::Arc<Lido>, Option<usize>),
    /// Pede a pasta onde procurar o termo.
    Pasta,
    PastaEscolhida(Option<std::path::PathBuf>),
    /// O que a leitura da pasta achou (o número diz de qual pedido é).
    PastaLida(u64, std::sync::Arc<NaPasta>),
    /// Abre o arquivo do achado `i` da pasta, na página dele.
    AbrirDaPasta(usize),
    /// Depois de abrir: vai à página só se o documento da frente é mesmo o do achado.
    PaginaDoAchado(std::path::PathBuf, u32),
    FecharPasta,
}

/// Um achado noutro arquivo: o arquivo, a página e a linha onde está.
#[derive(Debug, Clone, PartialEq)]
pub struct AchadoPasta { pub arquivo: std::path::PathBuf, pub pagina: u32, pub trecho: String }

/// O resultado de procurar numa pasta.
#[derive(Debug, Default, PartialEq)]
pub struct NaPasta {
    pub achados: Vec<AchadoPasta>,
    /// PDFs lidos e os que não abriram (senha, estragados).
    pub lidos: usize,
    pub sem_abrir: Vec<String>,
    /// Parou no teto de arquivos ou de achados.
    pub cortado: bool,
}

/// A busca numa pasta em andamento ou pronta. Sair (fechar, outra busca, fechar a barra) para a leitura.
#[derive(Debug)]
pub struct BuscaPasta {
    pub raiz: std::path::PathBuf,
    pub termo: String,
    pub pedido: u64,
    pub resultado: Option<std::sync::Arc<NaPasta>>,
    parar: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for BuscaPasta {
    fn drop(&mut self) { self.parar.store(true, std::sync::atomic::Ordering::Relaxed); }
}

/// O que a barra de busca lê do documento inteiro.
pub struct Lido {
    paginas: Vec<(u32, Result<(Vec<featherpdf_core::ObjetoPdf>, [f32; 4], i64), String>)>,
    campos: Vec<(String, String, u32)>,
    anexos: Vec<(String, Option<String>)>,
}

impl std::fmt::Debug for Lido {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Lido({} páginas)", self.paginas.len()) }
}

/// Um achado: página, objeto (linha) e onde o termo começa e termina na linha, em caracteres (o fim
/// não é início + tamanho do termo: "acao" achado em "ação" decomposto ocupa mais letras).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Achado { pub pagina: u32, pub objeto: usize, pub inicio: usize, pub fim: usize }

#[derive(Debug, Default)]
pub struct EstadoBusca {
    pub aberta: bool,
    pub trocar: bool,
    pub termo: String,
    pub novo: String,
    pub achados: Vec<Achado>,
    pub atual: usize,
    /// Trocar refaz as quebras do parágrafo (a frase nova não passa da margem).
    pub refluxo: bool,
    pub opcoes: OpcoesBusca,
    /// Campos (nome, valor, página) e anexos (nome, texto quando é texto) lidos ao abrir a barra.
    campos: Vec<(String, String, u32)>,
    anexos: Vec<(String, Option<String>)>,
    /// Achados fora das linhas da página: o que mostrar e a página (campo) ou nada (anexo).
    pub outros: Vec<(String, Option<u32>)>,
    pub pasta: Option<BuscaPasta>,
    /// Número da última busca na pasta: só cresce, para a resposta de uma busca fechada não voltar.
    pedidos: u64,
}

/// Tetos da busca numa pasta: uma pasta com milhares de PDFs não prende a máquina por horas.
const TETO_ARQUIVOS: usize = 2000;
const TETO_ACHADOS: usize = 1000;
/// Pastas e arquivos olhados (escolher "/" ou a pasta pessoal não varre o disco inteiro).
const TETO_ENTRADAS: usize = 200_000;
/// Páginas lidas por arquivo e tamanho do arquivo (lido em cópia, não mapeado: um arquivo que encolhe
/// durante a leitura, numa pasta sincronizando, derrubaria o app inteiro).
const TETO_PAGINAS: u32 = 3000;
const TETO_BYTES: u64 = 200 << 20;

/// Teto do texto de anexo lido para a busca: um por um e no total (anexo grande não enche a memória).
const TETO_ANEXO: usize = 4 << 20;
const TETO_ANEXOS: usize = 32 << 20;

/// Destaques amarelos dos achados de uma página (o atual mais forte).
struct Destaques { caixas: Vec<(Rect, bool)> }

impl canvas::Program<Msg> for Destaques {
    type State = ();
    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, limites: Rect, _: Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, limites.size());
        for (r, atual) in &self.caixas {
            let cor = if *atual { Color::rgba(1.0, 0.55, 0.0, 0.45) } else { Color::rgba(1.0, 0.85, 0.0, 0.38) };
            f.fill_rectangle(r.position(), r.size(), cor);
        }
        vec![f.into_geometry()]
    }
}

impl App {
    /// Lê as páginas que faltam, os campos e o texto dos anexos fora da thread da janela
    /// (~1–2 ms por página: mil páginas travavam a janela por segundos ao abrir o Ctrl+F).
    fn ler_para_buscar(&mut self, voltar_a: Option<usize>) -> Task<Msg> {
        let Some(a) = &self.aberto else { return Task::none() };
        let pdf = a.pdf.clone();
        let pendentes: Vec<u32> = (1..=self.total_paginas()).filter(|p| !self.objetos.contains_key(p)).collect();
        let quando = (self.ativa, self.scripts.rodada);
        Task::perform(async move {
            tokio::task::spawn_blocking(move || std::sync::Arc::new(ler_tudo(&pdf, &pendentes))).await.ok()
        }, move |lido| match lido {
            Some(l) => Msg::Busca(Busca::Lido(quando, l, voltar_a)),
            None => Msg::Busca(Busca::Termo(String::new())),
        })
    }

    fn refazer_busca(&mut self) {
        let b = &mut self.busca;
        b.achados.clear();
        b.outros.clear();
        if b.termo.is_empty() { return; }
        let tem = |t: &str| !achar(t, &b.termo, b.opcoes).is_empty();
        let mut outros = Vec::new();
        for (nome, valor, pagina) in &b.campos {
            if tem(nome) || tem(valor) { outros.push((trf!("Campo “{nome}”: {valor}"), Some(*pagina))); }
        }
        for (nome, texto) in &b.anexos {
            if tem(nome) { outros.push((trf!("Anexo “{nome}” (nome)"), None)); }
            else if texto.as_deref().is_some_and(tem) { outros.push((trf!("Anexo “{nome}” (conteúdo)"), None)); }
        }
        b.outros = outros;
        let mut paginas: Vec<&u32> = self.objetos.keys().collect();
        paginas.sort();
        for &p in paginas {
            for (k, o) in self.objetos[&p].lista.iter().enumerate() {
                if let TipoObjeto::Texto { texto, .. } = &o.tipo {
                    b.achados.extend(achar_faixas(texto, &b.termo, b.opcoes).into_iter().map(|(inicio, fim)| Achado { pagina: p, objeto: k, inicio, fim }));
                }
            }
        }
        // Começa no primeiro achado a partir da página atual.
        b.atual = b.achados.iter().position(|a| a.pagina >= self.pagina).unwrap_or(0);
    }

    /// Cada achado: página, posição na linha e a linha inteira.
    fn achados_linhas(&self) -> impl Iterator<Item = (u32, usize, String)> + '_ {
        self.busca.achados.iter().map(|a| {
            let linha = self.objetos.get(&a.pagina).and_then(|o| o.lista.get(a.objeto)).and_then(|o| match &o.tipo {
                TipoObjeto::Texto { texto, .. } => Some(texto.trim().to_string()),
                _ => None,
            }).unwrap_or_default();
            (a.pagina, a.inicio + 1, linha)
        })
    }

    /// Os achados em CSV (";", UTF-8 com BOM para o Excel): página, posição e a linha inteira.
    fn achados_csv(&self) -> String {
        let mut csv = String::from("\u{FEFF}Página;Posição;Linha\n");
        for (p, pos, linha) in self.achados_linhas() { csv += &format!("{};{};{}\n", p, pos, celula_csv(&linha)); }
        csv
    }

    /// Os achados num PDF A4 novo (Acrobat: exportar os resultados da busca em PDF): o termo, o total e cada linha com a página.
    fn achados_pdf(&self) -> Result<Vec<u8>, String> {
        let mut texto = trf!("Busca por “{}” em {}: {} achado(s)", self.busca.termo, self.nome_documento().unwrap_or_else(|| "documento.pdf".into()), self.busca.achados.len()) + "\n\n";
        for (p, _, linha) in self.achados_linhas() { texto += &trf!("Página {p}: {linha}"); texto.push('\n'); }
        let mut pdf = featherpdf_io::criar_a4()?;
        pdf.escrever_texto_corrido(&texto)?;
        pdf.serializar()
    }

    /// Refaz os achados guardando a posição (depois de uma edição).
    pub fn update_busca_refazer(&mut self, atual: usize) {
        self.refazer_busca();
        self.busca.atual = atual.min(self.busca.achados.len().saturating_sub(1));
    }

    fn ir_ao_atual(&mut self) -> Task<Msg> {
        let Some(a) = self.busca.achados.get(self.busca.atual).copied() else { return Task::none() };
        // Pelo IrPagina: o salto entra no Alt+← e a página a página desenha a página nova.
        self.update_interno(Msg::IrPagina(a.pagina))
    }

    pub fn update_busca(&mut self, msg: Busca) -> Task<Msg> {
        match msg {
            Busca::Abrir(trocar) => {
                if self.aberto.is_none() { return Task::none(); }
                self.busca.aberta = true;
                self.busca.trocar = trocar;
                self.refazer_busca();
                return Task::batch([crate::focar(id_localizar()), self.ler_para_buscar(None)]);
            }
            // Lido de outra aba ou antes de uma edição: as linhas não batem mais; lê de novo.
            Busca::Lido(quando, _, voltar_a) if quando != (self.ativa, self.scripts.rodada) =>
                if self.busca.aberta { return self.ler_para_buscar(voltar_a); },
            Busca::Lido(_, lido, voltar_a) => {
                let giro_vista = self.aberto.as_ref().map_or(0, |a| a.giro_vista);
                for (p, r) in &lido.paginas {
                    if self.objetos.contains_key(p) { continue; }
                    let o = match r {
                        Ok((lista, caixa, giro)) => ObjetosDaPagina { lista: lista.clone(), caixa: *caixa, giro: (giro + giro_vista).rem_euclid(360) },
                        Err(e) => {
                            self.status = trf!("Página {p}: {e}");
                            ObjetosDaPagina { lista: vec![], caixa: [0.0; 4], giro: 0 }
                        }
                    };
                    self.objetos.insert(*p, o);
                }
                self.busca.campos = lido.campos.clone();
                self.busca.anexos = lido.anexos.clone();
                let nada_antes = self.busca.achados.is_empty();
                self.refazer_busca();
                if let Some(i) = voltar_a { self.busca.atual = i.min(self.busca.achados.len().saturating_sub(1)); }
                // Só rola se o termo digitado durante a leitura achou agora (abrir a barra não mexe na tela).
                if voltar_a.is_some() || (nada_antes && !self.busca.termo.is_empty()) { return self.ir_ao_atual(); }
            }
            Busca::Fechar => { self.busca.aberta = false; self.busca.achados.clear(); self.busca.pasta = None; }
            Busca::Pasta => {
                if self.busca.termo.trim().is_empty() { self.status = tr("Escreva o que procurar antes de escolher a pasta.").into(); return Task::none(); }
                return Task::perform(async {
                    rfd::AsyncFileDialog::new().set_title(tr("Procurar nos PDFs desta pasta")).pick_folder().await.map(|h| h.path().to_path_buf())
                }, |d| Msg::Busca(Busca::PastaEscolhida(d)));
            }
            Busca::PastaEscolhida(None) => {}
            Busca::PastaEscolhida(Some(raiz)) => {
                let (termo, op) = (self.busca.termo.clone(), self.busca.opcoes);
                self.busca.pedidos += 1;
                let pedido = self.busca.pedidos;
                let parar = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                // Trocar a busca derruba a anterior (Drop): ela para no próximo arquivo ou página.
                self.busca.pasta = Some(BuscaPasta { raiz: raiz.clone(), termo: termo.clone(), pedido, resultado: None, parar: parar.clone() });
                // Thread própria, não a do tokio: a vez baixa dela não passa para a próxima tarefa do pool.
                let (tx, rx) = pelicano::futures::channel::oneshot::channel();
                std::thread::spawn(move || { let _ = tx.send(procurar_na_pasta(&raiz, &termo, op, &parar)); });
                return Task::perform(async move { std::sync::Arc::new(rx.await.unwrap_or_default()) }, move |r| Msg::Busca(Busca::PastaLida(pedido, r)));
            }
            Busca::PastaLida(pedido, r) => if let Some(p) = self.busca.pasta.as_mut().filter(|p| p.pedido == pedido) { p.resultado = Some(r); },
            Busca::FecharPasta => self.busca.pasta = None,
            Busca::AbrirDaPasta(i) => {
                let Some(a) = self.busca.pasta.as_ref().and_then(|p| p.resultado.as_ref()).and_then(|r| r.achados.get(i)).cloned() else { return Task::none() };
                return self.abrir_na_pagina(a.arquivo, a.pagina);
            }
            // Outro arquivo abriu no lugar (pediu senha, outra abertura no meio): não leva a página dele.
            Busca::PaginaDoAchado(arquivo, pagina) => if self.aberto.as_ref().and_then(|a| a.pdf.origem()) == Some(arquivo.as_path()) {
                return self.update_interno(Msg::IrPagina(pagina));
            },
            Busca::Termo(t) => {
                self.busca.termo = t;
                self.refazer_busca();
                return self.ir_ao_atual();
            }
            Busca::Novo(t) => self.busca.novo = t,
            Busca::Refluxo => self.busca.refluxo = !self.busca.refluxo,
            Busca::Maiusculas(v) | Busca::Palavra(v) | Busca::Acentos(v) | Busca::Variacoes(v) => {
                match msg {
                    Busca::Maiusculas(_) => self.busca.opcoes.maiusculas = v, Busca::Palavra(_) => self.busca.opcoes.palavra = v,
                    Busca::Variacoes(_) => self.busca.opcoes.variacoes = v, _ => self.busca.opcoes.acentos = v,
                }
                self.refazer_busca();
                return self.ir_ao_atual();
            }
            Busca::Exportar(em_pdf) => {
                if self.busca.achados.is_empty() { return Task::none(); }
                let dados = if em_pdf {
                    match self.achados_pdf() { Ok(b) => b, Err(e) => { self.status = trf!("Não consegui salvar: {e}"); return Task::none(); } }
                } else { self.achados_csv().into_bytes() };
                let (filtro, ext) = if em_pdf { ("PDF".to_string(), "pdf") } else { (tr("CSV (separado por ;)").to_string(), "csv") };
                let nome = format!("{} — busca.{ext}", self.base_nome());
                return Task::perform(async move {
                    rfd::AsyncFileDialog::new().add_filter(filtro, &[ext]).set_file_name(nome).save_file().await.map(|h| h.path().to_path_buf())
                }, move |d| Msg::Busca(Busca::Gravar(dados.clone(), d)));
            }
            Busca::Gravar(_, None) => {}
            Busca::Gravar(_, Some(destino)) if self.recusar_aberto(&destino) => {}
            Busca::Gravar(dados, Some(destino)) => match featherpdf_io::gravar_atomico(&destino, &dados) {
                Ok(()) => self.avisar_salvo(trf!("{} achado(s) salvos em {}", self.busca.achados.len(), destino.display()), destino),
                Err(e) => self.status = trf!("Não consegui salvar: {e}"),
            },
            Busca::Proximo | Busca::Anterior => {
                let n = self.busca.achados.len();
                if n == 0 { return Task::none(); }
                self.busca.atual = if matches!(msg, Busca::Proximo) { (self.busca.atual + 1) % n } else { (self.busca.atual + n - 1) % n };
                return self.ir_ao_atual();
            }
            // Com Variações, cada forma (contratos, contratada) viraria o mesmo texto novo: troca só a palavra exata.
            Busca::Trocar | Busca::TrocarTudo if self.busca.opcoes.variacoes => {}
            Busca::Trocar | Busca::TrocarTudo => {
                let alvos: Vec<(u32, usize)> = if matches!(msg, Busca::Trocar) {
                    self.busca.achados.get(self.busca.atual).map(|a| vec![(a.pagina, a.objeto)]).unwrap_or_default()
                } else {
                    let mut v: Vec<(u32, usize)> = self.busca.achados.iter().map(|a| (a.pagina, a.objeto)).collect();
                    v.dedup();
                    v
                };
                if alvos.is_empty() { return Task::none(); }
                let (termo, novo) = (self.busca.termo.clone(), self.busca.novo.clone());
                let atual = self.busca.atual;
                let refluxo = self.busca.refluxo;
                let op = self.busca.opcoes;
                let tarefa = self.editar(|pdf| {
                    if !refluxo {
                        let n = pdf.trocar_texto_com(&alvos, &termo, &novo, op)?;
                        return Ok(trf!("{n} troca(s) feita(s)."));
                    }
                    // De trás para a frente: refazer um parágrafo pode tirar linhas e mudar os índices seguintes.
                    let mut alvos = alvos;
                    alvos.sort_unstable_by(|a, b| b.cmp(a));
                    let mut ultimo = String::new();
                    for (pagina, objeto) in alvos { ultimo = pdf.substituir_com_refluxo_com(pagina, objeto, &termo, &novo, op).map_err(|e| trf!("Página {pagina}: {e}"))?; }
                    Ok(ultimo)
                });
                // `editar` esvaziou os objetos: lê de novo (fora da janela) e volta à mesma posição na lista.
                self.refazer_busca();
                return Task::batch([tarefa, self.ler_para_buscar(Some(atual))]);
            }
        }
        Task::none()
    }

    /// Camada de destaques da página `n`, se houver achados nela.
    pub fn destaques(&self, n: u32, l: f32, a: f32) -> Option<Element<'_, Msg>> {
        if !self.busca.aberta { return None; }
        let o = self.objetos.get(&n)?;
        let caixas: Vec<(Rect, bool)> = self.busca.achados.iter().enumerate()
            .filter(|(_, ac)| ac.pagina == n)
            .filter_map(|(i, ac)| {
                let ob = o.lista.get(ac.objeto)?;
                let TipoObjeto::Texto { texto, .. } = &ob.tipo else { return None };
                // Posição estimada pela fração de caracteres: a linha não guarda a largura de cada letra.
                let total = texto.trim_end().chars().count().max(1) as f32;
                let [x0, y0, x1, y1] = ob.caixa;
                let (a, b) = (ac.inicio as f32 / total, (ac.fim as f32 / total).min(1.0));
                let caixa = [x0 + (x1 - x0) * a, y0, x0 + (x1 - x0) * b, y1];
                Some((na_tela(caixa, o.caixa, o.giro, self.zoom), i == self.busca.atual))
            }).collect();
        if caixas.is_empty() { return None; }
        Some(canvas::Canvas::new(Destaques { caixas }).width(l).height(a).into())
    }

    /// A barra flutuante (canto de cima à direita da mesa).
    pub fn barra_busca(&self) -> Element<'_, Msg> {
        let b = &self.busca;
        let muted = tema::COR_TEXTO_MUTED();
        let contagem = if b.termo.is_empty() { String::new() }
            else if b.achados.is_empty() { tr("nada").into() }
            else { trf!("{} de {}", b.atual + 1, b.achados.len()) };
        let icone = |nome: &str, dica: &str, msg: Option<Msg>| feather_ui::componentes::botao_icone(icones::icone_traco(nome, 16.), dica, msg, false);
        let alternar = feather_ui::componentes::botao_icone(icones::icone_traco("edit", 16.),
            if b.trocar { tr("Só localizar (Ctrl+F)") } else { tr("Trocar (Ctrl+H)") }, Some(Msg::Busca(Busca::Abrir(!b.trocar))), b.trocar);
        let tem = !b.achados.is_empty();
        let mut corpo = column![row![
            text_input(tr("Localizar no documento"), &b.termo).id(id_localizar())
                .on_input(|t| Msg::Busca(Busca::Termo(t))).on_submit(Msg::Busca(Busca::Proximo))
                .width(220).padding([5, 8]).size(13),
            text(contagem).size(12).color(muted).width(64).align_x(Align::Center),
            icone("chevron-up", tr("Anterior (Shift+Enter)"), tem.then_some(Msg::Busca(Busca::Anterior))),
            icone("chevron-down", tr("Próximo (Enter)"), tem.then_some(Msg::Busca(Busca::Proximo))),
            alternar,
            icone("x", tr("Fechar (Esc)"), Some(Msg::Busca(Busca::Fechar))),
        ].spacing(4).align_y(Align::Center)].spacing(6);
        corpo = corpo.push(row![
            checkbox(tr("Maiúsculas/minúsculas"), b.opcoes.maiusculas).on_toggle(|v| Msg::Busca(Busca::Maiusculas(v))).size(14).text_size(12),
            checkbox(tr("Palavra inteira"), b.opcoes.palavra).on_toggle(|v| Msg::Busca(Busca::Palavra(v))).size(14).text_size(12),
            checkbox(tr("Acentos"), b.opcoes.acentos).on_toggle(|v| Msg::Busca(Busca::Acentos(v))).size(14).text_size(12),
            tooltip(checkbox(tr("Variações"), b.opcoes.variacoes).on_toggle(|v| Msg::Busca(Busca::Variacoes(v))).size(14).text_size(12),
                tr("Acha a palavra no plural, no feminino e conjugada: contrato, contratos, contratada, contratou. Maiúsculas/minúsculas e Acentos, se ligados, também contam."), TooltipPosition::Bottom).style(tema::estilo_dica),
            icone("file-export", tr("Salvar os achados em CSV (página e linha)"), tem.then_some(Msg::Busca(Busca::Exportar(false)))),
            icone("file-type-pdf", tr("Salvar os achados num PDF, para imprimir ou mandar"), tem.then_some(Msg::Busca(Busca::Exportar(true)))),
        ].spacing(10).align_y(Align::Center));
        if !b.outros.is_empty() {
            let mut outros = column![text(trf!("Também em {} campo(s) ou anexo(s):", b.outros.len())).size(11.5).color(muted)].spacing(2);
            for (rotulo, pagina) in b.outros.iter().take(8) {
                let t = text(rotulo.clone()).size(12);
                outros = outros.push(match pagina {
                    Some(p) => Element::from(button(row![t, text(trf!("p. {p}")).size(11).color(muted)].spacing(6)).padding([2, 6])
                        .style(tema::estilo_botao_pequeno(false)).on_press(Msg::IrPagina(*p))),
                    None => t.into(),
                });
            }
            if b.outros.len() > 8 { outros = outros.push(text(trf!("e mais {}.", b.outros.len() - 8)).size(11.5).color(muted)); }
            corpo = corpo.push(outros);
        }
        corpo = corpo.push(self.busca_na_pasta());
        if b.trocar {
            let tem = tem && !b.opcoes.variacoes;
            let botao = |r: &'static str, msg: Option<Msg>| button(text(r).size(12)).padding([5, 10])
                .style(tema::estilo_botao_pequeno(false)).on_press_maybe(msg);
            corpo = corpo.push(row![
                text_input(tr("Trocar por"), &b.novo).id(id_trocar())
                    .on_input(|t| Msg::Busca(Busca::Novo(t))).on_submit(Msg::Busca(Busca::Trocar))
                    .width(220).padding([5, 8]).size(13),
                botao(tr("Trocar"), tem.then_some(Msg::Busca(Busca::Trocar))),
                botao(tr("Trocar tudo"), tem.then_some(Msg::Busca(Busca::TrocarTudo))),
                checkbox(tr("Refazer o parágrafo"), b.refluxo).on_toggle(|_| Msg::Busca(Busca::Refluxo)).size(14).text_size(12),
            ].spacing(6).align_y(Align::Center));
            if b.opcoes.variacoes {
                corpo = corpo.push(text(tr("Desligue Variações para trocar: cada forma da palavra viraria o mesmo texto.")).size(12).color(tema::COR_TEXTO_MUTED()));
            }
        }
        container(corpo).padding([8, 10]).style(|_| Style {
            background: Some(Background::Color(tema::COR_PAINEL())),
            border: Border { color: tema::COR_BORDA(), width: 1.0, radius: [10.0; 4] },
            shadow: Some(Shadow { color: Color::rgba(0.0, 0.0, 0.0, 0.18), offset: Point::new(0.0, 3.0), blur: 12.0 }),
            ..Default::default()
        }).into()
    }
}

impl App {
    /// Abre `arquivo` (achado da busca, link para outro PDF) e vai à `pagina`. Já aberto: só troca de
    /// aba (abrir de novo leria o arquivo do disco à toa).
    pub(crate) fn abrir_na_pagina(&mut self, arquivo: std::path::PathBuf, pagina: u32) -> Task<Msg> {
        self.abrir_e(arquivo.clone(), Msg::Busca(Busca::PaginaDoAchado(arquivo, pagina)))
    }

    /// Vai para a aba do arquivo (ou abre) e então manda `depois` (que confere se é mesmo esse arquivo).
    pub(crate) fn abrir_e(&mut self, arquivo: std::path::PathBuf, depois: Msg) -> Task<Msg> {
        if let Some(aba) = self.aba_do_arquivo(&arquivo) {
            let ir = self.ir_para_aba(aba);
            return Task::batch([ir, self.update_interno(depois)]);
        }
        self.depois_de_abrir = Some(depois);
        self.update_interno(Msg::AbrirCaminho(arquivo))
    }

    /// O botão "Procurar numa pasta…" e, depois dele, os achados em outros arquivos.
    fn busca_na_pasta(&self) -> Element<'_, Msg> {
        let muted = tema::COR_TEXTO_MUTED();
        let Some(p) = &self.busca.pasta else {
            return button(row![icones::icone_traco("folder-open", 14.), text(tr("Procurar numa pasta…")).size(12)].spacing(6).align_y(Align::Center))
                .padding([4, 8]).style(tema::estilo_botao_pequeno(false))
                .on_press_maybe((!self.busca.termo.trim().is_empty()).then_some(Msg::Busca(Busca::Pasta))).into();
        };
        let pasta = p.raiz.file_name().map_or_else(|| p.raiz.display().to_string(), |n| n.to_string_lossy().into_owned());
        let termo = &p.termo;
        let titulo = match &p.resultado {
            None => trf!("Procurando “{termo}” em {pasta}…"),
            Some(r) => {
                let arquivos = r.achados.iter().map(|a| &a.arquivo).collect::<std::collections::HashSet<_>>().len();
                let mut t = trf!("“{termo}” em {pasta}: {} achado(s) em {arquivos} de {} PDF(s)", r.achados.len(), r.lidos);
                if !r.sem_abrir.is_empty() { t += &trf!(" · {} não abriram (senha, estragados ou grandes demais)", r.sem_abrir.len()); }
                if r.cortado { t += tr(" · parou no limite; escolha uma pasta menor"); }
                t
            }
        };
        let mut c = column![row![text(titulo).size(11.5).color(muted).width(Length::FILL),
            feather_ui::componentes::botao_icone(icones::icone_traco("x", 14.), tr("Fechar a busca na pasta"), Some(Msg::Busca(Busca::FecharPasta)), false)]
            .spacing(4).align_y(Align::Center)].spacing(2);
        if let Some(r) = &p.resultado {
            let mut lista = column![].spacing(1);
            for (i, a) in r.achados.iter().enumerate() {
                // O caminho a partir da pasta escolhida: dois "contrato.pdf" em subpastas diferentes se distinguem.
                let nome = a.arquivo.strip_prefix(&p.raiz).unwrap_or(&a.arquivo).display().to_string();
                lista = lista.push(button(column![
                    row![text(nome).size(12).font(Font::SEMIBOLD), text(trf!("p. {}", a.pagina)).size(11).color(muted)].spacing(6),
                    text(a.trecho.clone()).size(11.5).color(muted),
                ].width(Length::FILL)).width(Length::FILL).padding([3, 6]).style(tema::estilo_botao_pequeno(false)).on_press(Msg::Busca(Busca::AbrirDaPasta(i))));
            }
            c = c.push(scrollable(lista).height(Length::Shrink).max_height(260.0));
        }
        // Largura fixa: com FILL a barra flutuante se esticava pela mesa inteira.
        c.width(470).into()
    }
}

/// Os PDFs de `raiz` e das subpastas (ordem do caminho), até o teto; `true` se passou de um teto.
fn pdfs_da_pasta(raiz: &std::path::Path, parar: &std::sync::atomic::AtomicBool) -> (Vec<std::path::PathBuf>, bool) {
    let (mut pdfs, mut pastas, mut vistos) = (Vec::new(), vec![(raiz.to_path_buf(), 0u8)], 0usize);
    while let Some((pasta, nivel)) = pastas.pop() {
        if parar.load(std::sync::atomic::Ordering::Relaxed) { break; }
        let Ok(itens) = std::fs::read_dir(&pasta) else { continue };
        for e in itens.flatten() {
            vistos += 1;
            if vistos > TETO_ENTRADAS { pdfs.sort(); pdfs.truncate(TETO_ARQUIVOS); return (pdfs, true); }
            let Ok(tipo) = e.file_type() else { continue };
            let caminho = e.path();
            // Atalhos (symlinks) ficam de fora: um que aponta para cima daria volta sem fim.
            if tipo.is_dir() && nivel < 16 && !e.file_name().to_string_lossy().starts_with('.') { pastas.push((caminho, nivel + 1)); }
            else if tipo.is_file() && caminho.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) { pdfs.push(caminho); }
        }
        if pdfs.len() > TETO_ARQUIVOS { break; }
    }
    pdfs.sort();
    let cortado = pdfs.len() > TETO_ARQUIVOS;
    pdfs.truncate(TETO_ARQUIVOS);
    (pdfs, cortado)
}

/// O PDF lido em cópia (não mapeado) e só até [`TETO_BYTES`].
fn abrir_copiado(arquivo: &std::path::Path) -> Option<featherpdf_core::DocumentoPdf> {
    if std::fs::metadata(arquivo).ok()?.len() > TETO_BYTES { return None; }
    let bytes = std::fs::read(arquivo).ok()?;
    // Como o `abrir` do io: o %PDF- pode vir depois de lixo (boleto de sistema antigo).
    let inicio = bytes.windows(5).take(1024).position(|j| j == b"%PDF-")?;
    featherpdf_core::DocumentoPdf::de_bytes(&bytes[inicio..], Some(arquivo.to_path_buf())).ok()
}

/// Procura `termo` linha a linha em cada PDF da pasta (o texto das páginas, sem desenhar). Para logo
/// que `parar` liga; um PDF que derruba o leitor conta como "não abriu" e a busca segue.
pub(crate) fn procurar_na_pasta(raiz: &std::path::Path, termo: &str, op: OpcoesBusca, parar: &std::sync::atomic::AtomicBool) -> NaPasta {
    crate::alocador::prioridade_baixa();
    let parou = || parar.load(std::sync::atomic::Ordering::Relaxed);
    let (pdfs, mut cortado) = pdfs_da_pasta(raiz, parar);
    let mut r = NaPasta::default();
    for arquivo in pdfs {
        if parou() || r.achados.len() >= TETO_ACHADOS { cortado |= r.achados.len() >= TETO_ACHADOS; break; }
        let lido = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let pdf = abrir_copiado(&arquivo)?;
            let total = pdf.total_paginas();
            let mut achados = Vec::new();
            for pagina in 1..=total.min(TETO_PAGINAS) {
                if parou() { break; }
                let Ok(texto) = pdf.texto_pagina(pagina) else { continue };
                achados.extend(texto.lines().filter(|l| !achar(l, termo, op).is_empty())
                    .map(|l| AchadoPasta { arquivo: arquivo.clone(), pagina, trecho: trecho(l.trim(), 140) }));
            }
            Some((achados, total > TETO_PAGINAS))
        }));
        match lido {
            Ok(Some((achados, longo))) => {
                r.lidos += 1;
                cortado |= longo;
                let cabe = TETO_ACHADOS - r.achados.len();
                cortado |= achados.len() > cabe;
                r.achados.extend(achados.into_iter().take(cabe));
            }
            _ => r.sem_abrir.push(arquivo.display().to_string()),
        }
    }
    r.cortado = cortado;
    r
}

/// A linha cortada em `max` letras, com "…" quando foi cortada.
fn trecho(linha: &str, max: usize) -> String {
    match linha.char_indices().nth(max) { Some((i, _)) => format!("{}…", &linha[..i]), None => linha.to_owned() }
}

/// Texto do PDF numa célula de CSV: entre aspas, e com apóstrofo na frente quando começaria
/// por = + - @ (a planilha leria como fórmula vinda do arquivo).
fn celula_csv(t: &str) -> String {
    let t: String = t.chars().filter(|c| *c != '\r' && *c != '\n').collect();
    let t = if t.starts_with(['=', '+', '-', '@']) { format!("'{t}") } else { t };
    format!("\"{}\"", t.replace('"', "\"\""))
}

#[cfg(test)]
mod testes {
    #[test]
    fn celula_csv_protege_formula_e_aspas() {
        assert_eq!(super::celula_csv("=SOMA(A1)"), "\"'=SOMA(A1)\"");
        assert_eq!(super::celula_csv("diz \"oi\";\nfim"), "\"diz \"\"oi\"\";fim\"");
    }

    #[test]
    fn procurar_na_pasta_acha_em_subpasta_e_conta_o_que_nao_abriu() {
        let raiz = std::env::temp_dir().join(format!("featherpdf-busca-pasta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(raiz.join("sub")).unwrap();
        let mut pdf = featherpdf_io::criar_a4().unwrap();
        pdf.duplicar_paginas(&[1]).unwrap();
        pdf.inserir_texto(2, 72.0, 700.0, "Contrato social da empresa", 12.0, false, [0.0; 3]).unwrap();
        std::fs::write(raiz.join("sub/a.PDF"), pdf.serializar().unwrap()).unwrap();
        std::fs::write(raiz.join("b.pdf"), featherpdf_io::criar_a4().unwrap().serializar().unwrap()).unwrap();
        std::fs::write(raiz.join("estragado.pdf"), b"lixo").unwrap();
        std::fs::write(raiz.join("nota.txt"), b"contrato").unwrap();
        let nao = std::sync::atomic::AtomicBool::new(false);
        let r = super::procurar_na_pasta(&raiz, "contrato", featherpdf_core::OpcoesBusca::default(), &nao);
        assert_eq!((r.lidos, r.sem_abrir.len(), r.cortado), (2, 1, false));
        assert_eq!(r.achados.len(), 1);
        assert_eq!((r.achados[0].arquivo.file_name().unwrap().to_str(), r.achados[0].pagina), (Some("a.PDF"), 2));
        assert!(r.achados[0].trecho.contains("Contrato"));
        assert!(super::procurar_na_pasta(&raiz, "contrato", featherpdf_core::OpcoesBusca { maiusculas: true, ..Default::default() }, &nao).achados.is_empty());
        // Parada pedida: não lê nada.
        let sim = std::sync::atomic::AtomicBool::new(true);
        assert_eq!(super::procurar_na_pasta(&raiz, "contrato", featherpdf_core::OpcoesBusca::default(), &sim).lidos, 0);
        assert_eq!(super::trecho("abcdef", 3), "abc…");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn ler_tudo_acha_o_texto_e_o_anexo() {
        let mut pdf = featherpdf_io::criar_a4().unwrap();
        pdf.inserir_texto(1, 72.0, 700.0, "contrato social", 12.0, false, [0.0; 3]).unwrap();
        pdf.anexar("nota.txt", b"segredo".to_vec()).unwrap();
        let lido = super::ler_tudo(&pdf, &[1]);
        let (_, r) = &lido.paginas[0];
        assert!(r.as_ref().unwrap().0.iter().any(|o| matches!(&o.tipo, featherpdf_core::TipoObjeto::Texto { texto, .. } if texto.contains("contrato"))));
        assert_eq!(lido.anexos, vec![("nota.txt".to_string(), Some("segredo".to_string()))]);
    }

    #[test]
    fn achados_viram_pdf_com_pagina_e_linha() {
        use crate::{App, Msg};
        let (mut app, _) = App::novo();
        let _ = app.update(Msg::NovoA4);
        let a = app.aberto.as_mut().unwrap();
        a.pdf.inserir_texto(1, 72.0, 700.0, "Multa de 2% por atraso", 12.0, false, [0.0; 3]).unwrap();
        let lido = std::sync::Arc::new(super::ler_tudo(&a.pdf, &[1]));
        let _ = app.update(Msg::Busca(super::Busca::Abrir(false)));
        let _ = app.update(Msg::Busca(super::Busca::Termo("multa".into())));
        app.objetos.clear(); // o texto entrou por fora do app: a página é lida de novo
        let _ = app.update(Msg::Busca(super::Busca::Lido((app.ativa, app.scripts.rodada), lido, None)));
        assert_eq!(app.busca.achados.len(), 1);
        let pdf = featherpdf_core::DocumentoPdf::de_bytes(&app.achados_pdf().unwrap(), None).unwrap();
        let t = pdf.texto_pagina(1).unwrap();
        assert!(t.contains("“multa”") && t.contains("1 achado(s)") && t.contains("Página 1: Multa de 2% por atraso"), "{t}");
    }
}

/// Objetos das `paginas` (com a caixa e o giro do arquivo), campos e texto dos anexos.
fn ler_tudo(pdf: &featherpdf_core::DocumentoPdf, paginas: &[u32]) -> Lido {
    crate::alocador::prioridade_baixa();
    let paginas = paginas.iter().map(|&p| (p, pdf.objetos(p).and_then(|l| pdf.geometria(p).map(|(c, g)| (l, c, g))))).collect();
    let campos = pdf.campos().into_iter().map(|c| (c.nome, c.valor, c.pagina)).collect();
    let mut lido = 0;
    let anexos = pdf.anexos().into_iter().enumerate().map(|(i, an)| {
        // `anexo_ate`: o /Size pode mentir; a leitura para no teto de qualquer jeito.
        // Conta o que foi lido antes de ver se é texto: binário também custa descomprimir.
        let texto = (an.tamanho <= TETO_ANEXO && lido + an.tamanho <= TETO_ANEXOS).then(|| pdf.anexo_ate(i, TETO_ANEXO as u64)).flatten()
            .and_then(|(_, b)| { lido += b.len(); String::from_utf8(b).ok() });
        (an.nome, texto)
    }).collect();
    Lido { paginas, campos, anexos }
}
