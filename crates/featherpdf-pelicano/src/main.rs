#![cfg_attr(windows, windows_subsystem = "windows")]
//! FeatherPDF no pelicano. A manipulação do PDF pertence ao core, o desenho das páginas ao
//! featherpdf-io (Hayro) e tema, marca e diálogos ao feather-ui. A janela (barra com as abas
//! de documento, faixa, painel de ferramentas, mesa, trilho e rodapé) fica em `tela.rs`; cada
//! ferramenta mora no seu módulo, com o estado, as mensagens e as camadas dela.

#[macro_use]
mod idioma;
mod voz;
mod ajuda_pdf;
mod recuperacao;
mod leitor_padrao;
mod assinar;
mod busca;
mod camadas;
mod comentar;
mod configuracoes;
mod comparar;
mod compat;
mod encaixe;
mod contexto;
mod copias;
mod desbloquear;
mod propriedades;
mod edicao;
mod imprimir_windows;
mod instancia;
mod equacao;
mod exportar;
mod fluxos;
mod form_dados;
mod formularios;
mod imagem;
mod imprimir;
mod inicio;
mod inserir;
mod inspetor;
mod juntar;
mod marcas;
mod medir;
mod monitor;
mod navegar;
mod ocr;
mod opiniao;
mod organizar;
mod preflight;
mod proteger;
mod reconhecer;
mod recentes;
mod regiao;
mod regras_campos;
mod revisao;
mod rubrica;
mod sanitizar;
mod scripts;
mod selecao;
mod tabelas_vivas;
mod tarja;
mod tela;
mod versoes;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use feather_ui::{atalhos, cromo, janelas::Janelas, marca, tema};
use featherpdf_core::{DocumentoPdf, Historico};
use featherpdf_io::Visualizador;
use idioma::tr;
use pelicano::*;

pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
/// Índice de "Vermelho" em `tema::ACENTOS`: a cor do FeatherPDF.
pub(crate) const ACENTO_PDF: usize = 4;
pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 8.0;
/// Rolagem automática: velocidade inicial, limites e quanto ↑/↓ mudam (px por segundo).
const ROLAGEM_PADRAO: f32 = 60.0;
const ROLAGEM_MIN: f32 = 10.0;
const ROLAGEM_MAX: f32 = 800.0;
const ROLAGEM_PASSO: f32 = 20.0;
/// Espaço entre páginas e margem da mesa, em pixels lógicos.
pub const VAO_PAGINAS: f32 = 16.0;
/// Roda que troca uma página no Página a página (um clique da roda dá 48 px no pelicano; no Windows, mais).
const PASSO_RODA: f32 = 40.0;
/// Passos de Ctrl+Z guardados.
const LIMITE_DESFAZER: usize = 20;
/// PDF danificado que abriu refazendo a tabela de objetos (ou com páginas faltando).
const REPARADO: &str = "Este PDF estava danificado e foi recuperado ao abrir: confira as páginas e salve com outro nome (o original fica como está).";
/// Teto do Ctrl+Z pelo peso: cada passo guarda só o que mudou, mas trocar as imagens de um PDF grande pesa.
const LIMITE_DESFAZER_BYTES: usize = 512 << 20;

/// Regravar o arquivo inteiro invalida as assinaturas: com elas, só "Salvar como". Todo
/// dicionário de assinatura tem /ByteRange; procurar é linear. Sem conseguir ler o original,
/// na dúvida, "Salvar como"; original apagado não tem assinatura a proteger.
/// Erro: (pede "Salvar como", mensagem).
fn original_sem_assinatura(d: &std::path::Path) -> Result<(), (bool, String)> {
    match if d.exists() { featherpdf_io::arquivo_assinado(d) } else { Ok(false) } {
        Ok(false) => Ok(()),
        Ok(true) => Err((true, tr("Este PDF é assinado: gravar por cima invalidaria as assinaturas. Salve com outro nome.").into())),
        Err(e) => Err((true, trf!("Não consegui conferir se o original é assinado ({e}). Salve com outro nome."))),
    }
}

pub const ID_MESA: &str = "featherpdf.mesa";
/// A rolagem do texto corrido da leitura (volta ao topo a cada página).
pub const ID_CORRIDO: &str = "featherpdf.corrido";
/// O número da página na barra de baixo (Ctrl+G).
pub const ID_CAMPO_PAGINA: &str = "featherpdf.campo-pagina";

/// Desenho de uma página inteira, ou só do trecho à vista quando a página
/// inteira passaria de [`LIMITE_INTEIRA`] pixels (zoom alto numa planta A1).
impl Desenho {
    /// Cor RGBA do pixel (`x`, `y`) do desenho, lida da própria imagem da tela (sem segunda cópia).
    pub fn cor(&self, x: f32, y: f32) -> Option<[u8; 4]> { self.imagem.pixel(x as u32, y as u32) }
}

pub struct Desenho {
    pub imagem: Image,
    pub largura: u32,
    pub altura: u32,
    pub geracao: u64,
    /// Zoom × escala da tela em que foi desenhado.
    pub escala: f32,
    /// Trecho `[x, y, largura, altura]` em pixels da página nessa escala; `None` = inteira.
    pub trecho: Option<[u32; 4]>,
}

const LIMITE_INTEIRA: f32 = 12_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auxiliar { Ajuda, Monitor, Configuracoes, Converter, Ocr, Imprimir, Fluxos }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aba { Inicio, Paginas, Editar, Comentar, Formularios, Medir, Proteger, Converter, Exibir }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Painel { Comentarios, Miniaturas, Marcadores, Links, Camadas, Anexos, Texto, Medidas, Tarja, Assinar, Assinaturas, Paginas, Marcas, Sanitizar, Preflight, Imagem, RegrasCampos, Versoes, Comparar, Regiao, Reconhecer, Scripts, Equacao, Tabelas }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ferramenta { Selecionar, Mao, Texto, Editar, Tarja, Comentar(comentar::Anotador), Campo(formularios::Novo), Inserir(inserir::Insercao), Medir(medir::Medidor), Regiao(regiao::Uso) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// `PaginaAPagina`: só a página atual na tela; PageUp/PageDown trocam. `DuasComCapa`: a 1 sozinha,
/// depois 2-3, 4-5 (livro e revista abertos: par à esquerda, ímpar à direita).
pub enum Disposicao { UmaPagina, DuasPaginas, PaginaAPagina, DuasComCapa }

/// Menu suspenso da faixa (aberto embaixo do botão, na largura do texto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suspenso { Girar, Excluir, Inserir, Extrair, Modelos, Abas }

#[derive(Debug, Clone)]
pub enum Msg {
    // Arquivo
    NovoA4,
    /// PDF novo com o que está na área de transferência (imagem ou texto).
    NovoDaArea,
    Abrir,
    AbrirCaminho(PathBuf),
    /// Dois cliques num PDF com o app aberto: chegou da outra instância (`instancia.rs`).
    DeOutraInstancia(PathBuf),
    CaminhoEscolhido(Option<Vec<PathBuf>>),
    Aberto(Result<(DocumentoPdf, Visualizador), String>),
    /// De minuto em minuto, com alteração por salvar: grava as cópias de recuperação.
    Recuperar,
    /// O estado copiado ((rodada, documentos)); `None` se a gravação falhou.
    RecuperacaoGravada(Option<(u64, Vec<u64>)>),
    /// A cada minuto, com Reabrir as abas ligado: grava a lista se mudou (desligar o computador não passa pelo fechar).
    GuardarAbas,
    Salvar,
    SalvarComo,
    ParaFeatherDocs,
    Medir(medir::Med),
    Prot(proteger::Pr),
    Assin(assinar::As),
    Rub(rubrica::Rb),
    Nav(navegar::Nv),
    Exp(exportar::Ex),
    Tarja(tarja::Tj),
    Com(comentar::Cm),
    Form(formularios::Fm),
    Marca(marcas::Mc),
    Rev(revisao::Rv),
    Juntar(juntar::Jt),
    Sanitizar(sanitizar::Sz),
    Imagem(imagem::Im),
    Cam(camadas::Ca),
    FormDados(form_dados::Fd),
    Ocr(ocr::Oc),
    /// Destino do "Salvar como", com a aba que pediu.
    /// Id do documento (`Aberto::id`) que abriu o diálogo e o destino escolhido.
    DestinoEscolhido(u64, Option<PathBuf>),
    /// Gravação em segundo plano terminou: (documento, destino, tinha assinatura, erro e se pede "Salvar como").
    Salvo(u64, PathBuf, bool, Result<(), (bool, String)>),
    /// Fecha o documento da frente (Ctrl+W).
    IrInicio,
    /// Ctrl+Shift+T: reabre o último documento salvo que foi fechado.
    ReabrirFechada,
    /// Abre no gerenciador de arquivos a pasta do documento da frente.
    AbrirPasta,
    BuscaRecentes(String),
    InicioMais,
    /// Cartão "Salvo": abre o arquivo (`false`) ou a pasta dele (`true`).
    AbrirSalvo(bool),
    FecharSalvo,
    /// Capa (página 1) de um recente, desenhada fora da janela: caminho, quando foi aberto, imagem.
    Capa(PathBuf, u64, Result<featherpdf_io::PaginaRaster, String>),
    /// Abre um recente do começo, esquecendo onde a pessoa tinha parado.
    AbrirDoComeco(PathBuf),
    // Abas de documento
    Guia(usize),
    FecharGuia(usize),
    ProximaGuia,
    // Páginas e zoom
    ZoomParou(u64),
    ZoomQuadro,
    /// Resposta ao "salvar antes de fechar?": Some(true) salva, Some(false) descarta, None cancela.
    FecharResposta(Option<bool>),
    /// Página inicial: escolhe um PDF e, aberto, segue para a ferramenta (OCR, Comprimir…).
    AbrirPara(Box<Msg>),
    Fundo(u64, u32, Result<featherpdf_io::PaginaRaster, String>),
    /// O desenhador preparado em segundo plano ficou pronto: (documento, vez, tamanhos dele, erro).
    VistaPronta(u64, u64, Vec<(f32, f32)>, Result<(), String>),
    Desenhada { geracao: u64, pagina: u32, escala: f32, trecho: Option<[u32; 4]>, resultado: Result<featherpdf_io::PaginaRaster, String> },
    Rolou(Viewport),
    IrPagina(u32),
    /// Alt+← (`false`): volta à página de antes do último salto; Alt+→ (`true`): desfaz o voltar.
    Voltar(bool),
    Anterior,
    Proxima,
    ZoomMais,
    ZoomMenos,
    Zoom(f32),
    AjustarLargura,
    AjustarPagina,
    /// Página digitada no rodapé (texto enquanto edita; Enter vai).
    CampoPagina(String),
    /// Percentual digitado na caixa do zoom; Enter aplica.
    CampoZoom(String),
    ConfirmarZoom,
    AjustarAltura,
    ConfirmarPagina,
    Disposicao(Disposicao),
    Pag(organizar::Pag),
    Obj(edicao::Obj),
    Ctx(contexto::Ct),
    Senha(desbloquear::Sb),
    Prop(propriedades::Pp),
    /// Comentários, carimbos e campos viram desenho da página.
    Achatar,
    Preflight(preflight::Pf),
    Copia(copias::Cp),
    ModoEscuro,
    LimparCaderno,
    /// Ruído do scan: pontinhos soltos viram papel.
    TirarPontinhos,
    /// Página escaneada torta fica reta (sem OCR).
    EndireitarScan,
    EmbutirFontes,
    Regras(regras_campos::Rg),
    Versoes(versoes::Vs),
    Reconhecer(reconhecer::Rc),
    Fluxos(fluxos::Fx),
    Scripts(scripts::Sc),
    Equacao(equacao::Eq),
    Tabelas(tabelas_vivas::Tv),
    Comparar(comparar::Cmp),
    Regiao(regiao::Rr),
    Selecao(selecao::Sel),
    Imp(imprimir::Im),
    Ins(inserir::Ins),
    Desfazer,
    Refazer,
    Modificadores(Modifiers),
    /// Roda do mouse com Ctrl: zoom (passos, positivo aproxima).
    Roda(f32),
    /// Roda sem Ctrl no Página a página com a página na largura da tela (`dy` em pixels, positivo sobe).
    RodaPagina(f32),
    /// Arquivo solto na janela: abre, ou junta na aba Páginas.
    Soltou(PathBuf),
    GirarEsquerda,
    GirarDireita,
    /// Gira só a vista (graus, horário): o arquivo não muda.
    GirarVista(i64),
    /// Gira a página atual (ou as escolhidas) por estes graus.
    Girar(i64),
    Excluir,
    /// Edição feita numa cópia fora da janela ((documento, rodada) de quando começou, cópia e aviso).
    EditadoFora((u64, u64), Result<(Box<DocumentoPdf>, String), String>),
    /// Exclui todas as páginas menos a atual.
    ExcluirOutras,
    Busca(busca::Busca),
    // Interface
    MudarAba(Aba),
    AlternarFaixa,
    /// Modo leitura: só a barra de título e as páginas.
    Leitura,
    LeituraCorrida,
    /// Lê a página atual em voz alta (`true`) ou cala (`false`).
    Voz(bool),
    /// Confere se a fala acabou (só para redesenhar).
    VozTique,
    /// Apresentação: tela cheia, uma página por vez em fundo preto (F5; Esc sai).
    Apresentar,
    /// Rolagem automática (Ctrl+Shift+H, como no Acrobat): liga/desliga.
    RolagemAuto,
    /// Um quadro da rolagem automática.
    RolagemQuadro,
    /// Um quadro da rolagem suave da roda no Página a página.
    RodaQuadro,
    /// Muda a velocidade da rolagem automática (px/s; negativo = mais devagar).
    RolagemVelocidade(f32),
    AlternarFerramentas,
    FiltroFerramentas(String),
    BuscaComandos(String),
    /// Ctrl+K: foco na pesquisa de comandos.
    Pesquisar,
    AlternarPainel(Painel),
    /// Arrasto da borda do painel lateral: `Some(x)` do cursor, `None` soltou.
    LarguraPainel(Option<f32>),
    /// Copia o texto da página atual (painel "Texto da página").
    CopiarTexto,
    Ferramenta(Ferramenta),
    /// Menu Arquivo (botão Menu).
    Menu,
    /// Abre (ou fecha, se já aberto) o menu suspenso, embaixo do ponteiro.
    Suspenso(Option<Suspenso>),
    /// Abre (ou fecha) por baixo da faixa o grupo que não coube nela.
    GrupoAbrir(Option<usize>),
    /// Um botão do grupo aberto: faz a ação e fecha o grupo.
    DoGrupo(Box<Msg>),
    /// Item do menu suspenso: fecha o menu e faz a ação.
    DoSuspenso(Box<Msg>),
    /// Um resultado da pesquisa de comandos: limpa o campo e executa.
    Comando(Box<Msg>),
    Escape,
    Status(String),
    /// Arrasto da ferramenta Mão na mesa.
    MaoApertou,
    MaoMoveu(Point),
    MaoSoltou,
    AbrirAjuda,
    AbrirMonitor,
    AbrirConfiguracoes,
    AlternarTema,
    SecaoConfig(usize),
    Config(configuracoes::Cf),
    AjudaEvento(feather_ui::ajuda::Evento),
    /// "Enviar opinião…" (Menu e Configurações ▸ Sobre).
    AbrirOpiniao,
    Opiniao(feather_ui::opiniao::Msg),
    // Janelas
    EscalaTela(f32),
    Arrastar(WindowId),
    Puxar(ResizeDirection),
    PuxarJanela(WindowId, ResizeDirection),
    Minimizar(WindowId),
    Maximizar(WindowId),
    TelaCheia,
    FecharJanela(WindowId),
    Teclado(WindowId, Key, Modifiers),
    MonitorTick,
    MonitorEvento(feather_ui::monitor::Evento),
    Insp(inspetor::Ins),
    /// O foco pedido por `focar`, já com o campo na tela.
    Focar(String),
}

fn data_do_arquivo(p: &std::path::Path) -> Option<std::time::SystemTime> { std::fs::metadata(p).ok()?.modified().ok() }

/// Documento aberto: a estrutura editável (lopdf) e a vista desenhável (Hayro).
pub struct Aberto {
    /// Único por documento aberto: a resposta de um diálogo só vale para o documento que o abriu.
    pub id: u64,
    pub pdf: DocumentoPdf,
    pub vis: Visualizador,
    /// Tamanho de cada página em pontos, com o giro aplicado.
    pub tamanhos: Vec<(f32, f32)>,
    /// Giro só da tela (Ctrl+Shift+= / Ctrl+Shift+-), somado ao /Rotate: o arquivo não muda.
    pub giro_vista: i64,
    /// Páginas de onde se saltou (link, marcador, busca, Ctrl+G): Alt+← volta, a mais recente primeiro.
    pub voltar: Vec<u32>,
    /// Páginas de onde o Alt+← voltou: Alt+→ vai de novo; um salto novo apaga.
    pub avancar: Vec<u32>,
}

impl Aberto {
    /// Largura e altura como aparecem na tela (trocadas com a vista deitada).
    pub fn virar(&self, (l, a): (f32, f32)) -> (f32, f32) { if self.giro_vista % 180 == 0 { (l, a) } else { (a, l) } }
    pub fn tamanho_visto(&self, pagina: u32) -> Option<(f32, f32)> { self.tamanhos.get(pagina.checked_sub(1)? as usize).map(|&t| self.virar(t)) }
    /// A geometria da página com o giro da vista: para converter entre a tela e os pontos do PDF.
    pub fn geometria_vista(&self, pagina: u32) -> Result<([f32; 4], i64), String> {
        self.pdf.geometria(pagina).map(|(c, g)| (c, (g + self.giro_vista).rem_euclid(360)))
    }
}

/// Documento de uma aba que não está na frente: volta para a tela como estava.
pub struct Guia {
    aberto: Aberto,
    historico: Historico,
    refeitos: Historico,
    zoom: f32,
    disposicao: Disposicao,
    pagina: u32,
    rolagem: Point,
}

pub struct App {
    /// Objetos lidos de cada página, para a ferramenta Editar texto.
    pub objetos: HashMap<u32, edicao::ObjetosDaPagina>,
    pub escolhidos: Option<(u32, std::collections::BTreeSet<usize>)>,
    pub edicao: Option<edicao::Edicao>,
    /// A última chamada de `editar` deu certo (a edição de texto reabre a caixa se não).
    pub ultima_edicao_ok: bool,
    pub org: organizar::Organizador,
    pub modificadores: Modifiers,
    /// Estado anterior a cada mudança de estrutura (Ctrl+Z) e o que foi desfeito (Ctrl+Y).
    historico: Historico,
    refeitos: Historico,
    /// O documento da frente. Sempre há um: fechar o último deixa um A4 em branco.
    pub aberto: Option<Aberto>,
    /// As abas de documento; `None` no lugar da que está na frente (ela vive nos campos).
    pub guias: Vec<Option<Guia>>,
    /// Arquivos das abas fechadas nesta sessão (só memória), o último no fim.
    pub fechadas: Vec<PathBuf>,
    /// Reabrir as abas da última vez: os que faltam (o próximo no fim), o que está carregando e o que estava na frente.
    /// Um por vez, para as abas voltarem na mesma ordem (em paralelo entraria primeiro o que carrega mais rápido).
    reabrir: Vec<PathBuf>,
    reabrir_esperando: Option<PathBuf>,
    reabrir_ativa: Option<PathBuf>,
    /// O que está no abas.txt (para não regravar o mesmo a cada minuto).
    abas_gravadas: String,
    pub ativa: usize,
    /// Aba com alterações à espera do segundo clique no ×; `usize::MAX`: fechar a janela.
    fechar_pendente: Option<usize>,
    /// Id do "PDF em branco" do Ctrl+N: abrir um arquivo com ele intocado usa a mesma aba.
    em_branco: Option<u64>,
    /// Pergunta "salvar antes de fechar?" aberta: a aba, ou `usize::MAX` para a janela inteira.
    pub perguntar_fechar: Option<usize>,
    /// Aba que fecha assim que o "Salvar como" dela terminar.
    fechar_depois_de_salvar: Option<u64>,
    /// Documento gravando em segundo plano: a aba dele e a janela não fecham até terminar.
    salvando: Option<u64>,
    /// A cópia de recuperação está sendo gravada em fundo.
    recuperando: bool,
    /// A rodada das edições e os documentos da última cópia de recuperação: iguais, não há o que copiar de novo.
    copiado: Option<(u64, Vec<u64>)>,
    /// Salvar sem sair da thread da janela (antes de fechar: a aba fecha logo depois).
    salvar_ja: bool,
    /// Conta os desenhadores pedidos em segundo plano: só o último vale.
    vez_da_vista: u64,
    /// A ferramenta que abre assim que o PDF escolhido na página inicial carregar.
    depois_de_abrir: Option<Msg>,
    pub pagina: u32,
    pub zoom: f32,
    pub disposicao: Disposicao,
    /// Páginas desenhadas. Um desenho de outra `geracao` (zoom ou conteúdo
    /// antigos) fica na tela, esticado, até o novo chegar: sem isso o zoom piscava.
    pub desenhadas: HashMap<u32, Desenho>,
    /// Página inteira em baixa resolução (até 2 MP), embaixo do trecho no zoom alto: não depende
    /// do zoom, então mudar o zoom não deixa a página em branco onde o trecho ainda não chegou.
    pub fundos: HashMap<u32, Image>,
    fundos_pedidos: std::collections::HashSet<u32>,
    geracao_fundos: u64,
    pedidas: HashSet<u32>,
    geracao: u64,
    pub escala_tela: f32,
    pub viewport: Option<(f32, f32, f32)>, // deslocamento y, largura e altura visíveis
    pub rolagem_x: f32,
    /// Ctrl+roda em andamento: o zoom anda até `alvo` quadro a quadro.
    pub zoom_animado: Option<ZoomAnimado>,
    /// Tamanho da mesa no último layout: o `Rolou` não chega antes da primeira rolagem nem
    /// quando a janela muda de tamanho, e o zoom no mouse precisa dele desde o começo.
    pub tamanho_mesa: std::cell::Cell<Size>,
    /// Roda somada no Página a página até dar um passo (o touchpad manda pedacinhos).
    pub roda_somada: f32,
    /// Página a página, página maior que a tela: onde a roda manda a rolagem chegar (anda até lá em quadros, `RodaQuadro`).
    rolagem_suave: Option<f32>,
    /// Zoom mudou e o desenho espera ele parar (`ZoomParou`).
    pub zoom_esperando: bool,
    pub status: String,
    /// O recado do botão "Tornar leitor padrão" (Configurações).
    pub leitor_padrao: Option<String>,
    pub aba: Aba,
    pub faixa_aberta: bool,
    pub leitura: bool,
    /// Na leitura, o texto da página em parágrafos, no tamanho do A−/A+ (reflow), em vez da página.
    pub leitura_corrida: bool,
    /// Leitura em voz alta da página (voz do sistema).
    pub voz: voz::Voz,
    /// Página que a voz está lendo: quando ela termina sozinha, segue para a próxima.
    voz_pagina: Option<u32>,
    /// Rolagem automática ligada: velocidade (px por segundo) e a hora do último quadro.
    rolagem_auto: Option<(f32, Instant)>,
    /// Em apresentação: o zoom e a disposição de antes, para voltar ao sair.
    pub apresentacao: Option<(f32, Disposicao)>,
    pub ferramentas_abertas: bool,
    pub painel: Option<Painel>,
    pub ferramenta: Ferramenta,
    pub filtro_ferramentas: String,
    pub busca_comandos: String,
    pub foco_pesquisa: u64,
    pub busca_recentes: String,
    /// Início mostrando todas as ações rápidas, não só as 4 primeiras.
    pub inicio_mais: bool,
    /// Capas dos recentes da página inicial, pela data de abertura (abrir de novo desenha outra).
    pub capas: HashMap<PathBuf, (u64, Option<Image>)>,
    capas_pedidas: HashSet<(PathBuf, u64)>,
    pub busca: busca::EstadoBusca,
    pub ins: inserir::Insercoes,
    pub medidas: medir::Medidas,
    /// Janela Comprimir ou Senha aberta, e os bytes esperando o destino.
    pub protecao: Option<proteger::Janela>,
    /// Painel Assinar (o formulário) e o resultado do Validar.
    pub assinatura: Option<assinar::Assinar>,
    pub rubrica: rubrica::Rubrica,
    pub contexto: Option<(contexto::Alvo, (f32, f32))>,
    /// Submenu "Página N ›" aberto no menu da seleção.
    pub contexto_sub: bool,
    pedido_senha: Option<desbloquear::PedidoSenha>,
    /// "Enviar opinião…" aberta e o aviso da última ação (copiado, não abriu).
    opiniao: Option<(feather_ui::opiniao::Opiniao, String)>,
    /// Data do arquivo de cada documento (pelo id) quando foi aberto ou salvo aqui: o Ctrl+S confere antes de gravar.
    datas: HashMap<u64, std::time::SystemTime>,
    propriedades: Option<propriedades::Janela>,
    preflight: preflight::Preflight,
    regras: regras_campos::RegrasUi,
    versoes: versoes::Versoes,
    reconhecer: reconhecer::Conferencia,
    fluxos: fluxos::Fluxos,
    scripts: scripts::Scripts,
    equacao: equacao::Equacao,
    tabelas_vivas: tabelas_vivas::TabelasVivas,
    comparar: comparar::Comparacao,
    regiao: regiao::Regiao,
    pub largura_painel: f32,
    arrastando_painel: bool,
    pub impressao: imprimir::Impressao,
    pub campo_pagina: Option<String>,
    pub campo_zoom: Option<String>,
    pub selecao_texto: Option<(u32, selecao::Posicao, selecao::Posicao)>,
    pub navegacao: navegar::Navegacao,
    /// Páginas copiadas ou recortadas (um PDF só com elas), para colar neste ou em outro documento.
    pub paginas_copiadas: Option<DocumentoPdf>,
    pub exportar: exportar::Exportar,
    pub validacao: Option<Result<Vec<featherpdf_core::assinatura::AssinaturaLida>, String>>,
    /// O último arquivo (ou pasta) gravado por uma ferramenta: o cartão "Salvo" no canto da janela.
    pub salvo: Option<(String, PathBuf)>,
    pub tarjas: tarja::Tarjas,
    pub comentarios: comentar::Comentarios,
    pub form: formularios::Formulario,
    pub marcas: marcas::Marcas,
    pub revisao: revisao::Revisao,
    pub sanitizar: sanitizar::Sanitizar,
    pub imagem: imagem::EditarImagem,
    pub camadas: camadas::EstadoCamadas,
    pub ocr: ocr::EstadoOcr,
    /// Texto extraído da página mostrada no painel "Texto da página" (página, texto).
    pub texto_da_pagina: (u32, String),
    pub recentes: recentes::Recentes,
    pub tema_escuro: bool,
    /// Ordem das páginas da última vista (`refazer_vista` joga fora desenhos de página que mudou de lugar).
    ordem_vista: Vec<(u32, u16)>,
    pub config: configuracoes::Config,
    /// Página escura (modo escuro inteligente), separado do tema da janela.
    pub modo_escuro: bool,
    config_secao: usize,
    janelas: Janelas<Auxiliar>,
    ajuda: feather_ui::ajuda::Estado,
    inicio_render: HashMap<u32, Instant>,
    monitor: monitor::EstadoMonitor,
    /// Quando um painel (F1, F12) abriu ou fechou pelo teclado: ver `painel_cedo`.
    painel_alternado: Option<std::time::Instant>,
    /// Menu Arquivo aberto.
    pub menu: bool,
    /// Menu suspenso aberto e o canto de cima à esquerda dele.
    pub suspenso: Option<(Suspenso, Point)>,
    pub grupo_aberto: Option<usize>,
    /// Arrasto da Mão: onde começou (tela) e a rolagem de então.
    mao: Option<(Option<Point>, Point)>,
}

/// O foco num campo que acaba de aparecer: o `Task::focus` do pelicano só acha campo já desenhado.
/// shortcut: espera 30 ms em vez do próximo quadro; trocar se o pelicano ganhar um foco adiado.
pub fn focar(id: impl Into<String>) -> Task<Msg> {
    let id = id.into();
    Task::perform(async { tokio::time::sleep(Duration::from_millis(30)).await }, move |_| Msg::Focar(id))
}

fn novo_id() -> u64 {
    static PROXIMO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    PROXIMO.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn nome_do(pdf: &DocumentoPdf) -> String {
    pdf.origem().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned())
        .or_else(|| pdf.nome_sugerido().map(str::to_owned))
        .unwrap_or_else(|| tr("Documento sem título.pdf").into())
}

impl App {
    fn novo() -> (Self, Task<Msg>) {
        // As fontes do sistema são lidas uma vez (lista de fontes da aba Editar, texto com →/≥…): aqui, fora da
        // thread da janela, para a primeira abertura da aba não travar.
        std::thread::spawn(|| { featherpdf_io::familias_do_sistema(); });
        let config = configuracoes::Config::carregar();
        idioma::definir(config.idioma());
        let escuro = config.escuro();
        tema::definir_tema(escuro, ACENTO_PDF);
        marca::definir_marca(marca::Produto::FeatherPDF, false);
        let mut app = Self {
            objetos: HashMap::new(),
            escolhidos: None,
            edicao: None,
            ultima_edicao_ok: true,
            org: organizar::Organizador::default(),
            modificadores: Modifiers::default(),
            historico: Historico::default(),
            refeitos: Historico::default(),
            aberto: None,
            guias: vec![None],
            fechadas: Vec::new(),
            reabrir: Vec::new(),
            reabrir_esperando: None,
            reabrir_ativa: None,
            abas_gravadas: String::new(),
            ativa: 0,
            fechar_pendente: None,
            em_branco: None,
            perguntar_fechar: None,
            fechar_depois_de_salvar: None,
            vez_da_vista: 0,
            salvando: None,
            recuperando: false,
            copiado: None,
            salvar_ja: false,
            depois_de_abrir: None,
            pagina: 1,
            zoom: 1.0,
            disposicao: Disposicao::UmaPagina,
            desenhadas: HashMap::new(),
            fundos: HashMap::new(),
            fundos_pedidos: Default::default(),
            geracao_fundos: 0,
            pedidas: HashSet::new(),
            geracao: 0,
            escala_tela: 1.0,
            viewport: None,
            rolagem_x: 0.0,
            zoom_animado: None,
            tamanho_mesa: std::cell::Cell::new(Size::new(0.0, 0.0)),
            roda_somada: 0.0,
            rolagem_suave: None,
            zoom_esperando: false,
            status: String::new(),
            leitor_padrao: None,
            aba: Aba::Inicio,
            faixa_aberta: config.faixa,
            leitura: false,
            leitura_corrida: false,
            voz: voz::Voz::default(),
            voz_pagina: None,
            apresentacao: None,
            rolagem_auto: None,
            ferramentas_abertas: config.ferramentas,
            painel: None,
            ferramenta: Ferramenta::Selecionar,
            filtro_ferramentas: String::new(),
            busca_comandos: String::new(),
            foco_pesquisa: 0,
            busca_recentes: String::new(),
            inicio_mais: false,
            capas: HashMap::new(),
            capas_pedidas: HashSet::new(),
            busca: busca::EstadoBusca::default(),
            ins: inserir::Insercoes::default(),
            medidas: medir::Medidas::default(),
            protecao: None,
            assinatura: None,
            rubrica: Default::default(),
            contexto: None,
            contexto_sub: false,
            pedido_senha: None,
            opiniao: None,
            datas: HashMap::new(),
            propriedades: None,
            preflight: Default::default(),
            regras: Default::default(),
            versoes: Default::default(),
            reconhecer: Default::default(),
            fluxos: Default::default(),
            scripts: Default::default(),
            equacao: Default::default(),
            tabelas_vivas: Default::default(),
            comparar: Default::default(),
            regiao: Default::default(),
            largura_painel: 300.0,
            arrastando_painel: false,
            selecao_texto: None,
            impressao: Default::default(),
            campo_pagina: None,
            campo_zoom: None,
            navegacao: navegar::Navegacao::default(),
            paginas_copiadas: None,
            exportar: exportar::Exportar::default(),
            validacao: None,
            salvo: None,
            tarjas: tarja::Tarjas::default(),
            comentarios: comentar::Comentarios::default(),
            form: formularios::Formulario::default(),
            marcas: Default::default(),
            revisao: Default::default(),
            sanitizar: Default::default(),
            imagem: Default::default(),
            camadas: Default::default(),
            ocr: ocr::EstadoOcr::default(),
            texto_da_pagina: (0, String::new()),
            recentes: recentes::Recentes::carregar(),
            tema_escuro: escuro,
            ordem_vista: Vec::new(),
            modo_escuro: false,
            config_secao: 0,
            janelas: Janelas::default(),
            ajuda: feather_ui::ajuda::Estado::default(),
            inicio_render: HashMap::new(),
            monitor: monitor::EstadoMonitor::default(),
            painel_alternado: None,
            menu: false,
            suspenso: None,
            grupo_aberto: None,
            mao: None,
            config,
        };
        app.janelas.principal = Some(WindowId::MAIN);
        // Sem arquivo, começa na página inicial (`aberto` vazio).
        let mut tarefas = Vec::new();
        // Arquivo pela linha de comando (abrir com…).
        // A lista sai sempre: aberta com arquivo e caída depois, a próxima abertura não traria a lista velha.
        // Segunda janela aberta: a lista é da primeira (nem lê, nem grava; senão as duas abririam os mesmos PDFs).
        let (abas, ativa) = if instancia::outra_aberta() { (Vec::new(), None) } else { configuracoes::tomar_abas() };
        if let Some(caminho) = std::env::args_os().nth(1).map(PathBuf::from) {
            tarefas.push(Task::done(Msg::AbrirCaminho(caminho)));
        } else if app.config.reabrir_abas && !instancia::outra_aberta() {
            app.reabrir = abas.into_iter().rev().collect();
            app.reabrir_ativa = ativa;
            tarefas.push(app.reabrir_proxima());
        }
        // O app caiu da última vez: os documentos não salvos voltam, cada um na sua aba.
        let (recuperados, mut perdidas) = recuperacao::recolher();
        // Só a abertura limpa (nada abrindo nem voltando) conta: a pergunta da décima não cai por cima de outra coisa.
        if !cfg!(test) && std::env::args_os().len() < 2 && app.reabrir_esperando.is_none() && recuperados.is_empty() && perdidas == 0
            && app.config.aberturas < feather_ui::opiniao::ABERTURA_DA_PERGUNTA {
            if feather_ui::opiniao::ao_abrir(&mut app.config.aberturas) { let _ = app.abrir_opiniao(); }
            app.config.gravar();
        }
        for pdf in recuperados {
            match pdf.serializar().and_then(Visualizador::novo) {
                Ok(vis) => tarefas.push(Task::done(Msg::Aberto(Ok((pdf, vis))))),
                Err(_) => perdidas += 1,
            }
        }
        // Depois das abas: abrir cada uma troca o texto da barra.
        if perdidas > 0 { tarefas.push(Task::done(Msg::Status(trf!("{perdidas} cópia(s) de recuperação estavam corrompidas e não abriram.")))); }
        tarefas.push(app.pedir_capas());
        (app, Task::batch(tarefas))
    }

    /// Os arquivos das abas, na ordem, e o da frente (documento sem arquivo fica de fora).
    /// No meio da reabertura (esperando uma senha, por exemplo), os que ainda não abriram vêm no fim: fechar ali não os perde.
    fn lista_de_abas(&self) -> (Vec<PathBuf>, Option<PathBuf>) {
        let mut abas: Vec<PathBuf> = (0..self.guias.len()).filter_map(|i| if i == self.ativa { self.aberto.as_ref().map(|a| &a.pdf) } else { self.guias[i].as_ref().map(|g| &g.aberto.pdf) })
            .filter_map(|pdf| pdf.origem()).map(PathBuf::from).collect();
        for c in self.reabrir_esperando.iter().chain(self.reabrir.iter().rev()) {
            if !abas.contains(c) { abas.push(c.clone()); }
        }
        let ativa = self.reabrir_ativa.clone().or_else(|| self.aberto.as_ref().and_then(|a| a.pdf.origem()).map(PathBuf::from));
        (abas, ativa)
    }

    /// Abre a próxima aba da última vez; acabando, volta para a que estava na frente.
    pub(crate) fn reabrir_proxima(&mut self) -> Task<Msg> {
        self.reabrir_esperando = self.reabrir.pop();
        match (&self.reabrir_esperando, self.reabrir_ativa.as_deref()) {
            (Some(c), _) => Task::done(Msg::AbrirCaminho(c.clone())),
            (None, Some(a)) => {
                let i = self.aba_do_arquivo(a);
                self.reabrir_ativa = None;
                i.map_or_else(Task::none, |i| self.ir_para_aba(i))
            }
            (None, None) => Task::none(),
        }
    }

    /// Chegou (aberto, com erro ou pedindo senha) o arquivo `caminho`: se era o da fila, abre o seguinte.
    pub(crate) fn reabriu(&mut self, caminho: Option<&std::path::Path>) -> Task<Msg> {
        if self.reabrir_esperando.is_none() || caminho.is_some_and(|c| self.reabrir_esperando.as_deref() != Some(c)) { return Task::none(); }
        self.reabrir_proxima()
    }

    /// Mostra o cartão "Salvo" (com Abrir e Abrir pasta) e o texto no rodapé.
    pub(crate) fn avisar_salvo(&mut self, texto: String, alvo: PathBuf) {
        self.status = texto.clone();
        self.salvo = Some((texto, alvo));
    }

    pub fn pode_desfazer(&self) -> bool { !self.historico.is_empty() }
    pub fn pode_refazer(&self) -> bool { !self.refeitos.is_empty() }

    /// Páginas do PDF em texto corrido, gravadas num `.docx` temporário e abertas no FeatherDocs.
    /// Monta o .docx fora da thread da janela (lê o texto de todas as páginas) e abre no FeatherDocs.
    pub(crate) fn para_featherdocs(&mut self) -> Task<Result<String, String>> {
        let Some(a) = self.aberto.as_ref() else { return Task::none() };
        let pdf = a.pdf.clone();
        let nome = self.nome_documento().unwrap_or_default();
        self.status = tr("Levando ao FeatherDocs…").into();
        Task::perform(async move {
            tokio::task::spawn_blocking(move || -> Result<String, String> {
                let fluxo = pdf.paginas_em_fluxo()?;
                if fluxo.iter().all(|p| p.blocos.is_empty()) { return Err(tr("Este PDF não tem texto nem imagem para levar ao documento.").into()); }
                let base = std::path::Path::new(&nome).file_stem().map_or("PDF".into(), |n| n.to_string_lossy().into_owned());
                let pasta = recentes::pasta_temporaria().map_err(|e| trf!("Não consegui gravar o documento: {e}"))?;
                let destino = pasta.join(format!("{base}.docx"));
                featherpdf_io::gravar_docx(&pdf, &fluxo, &destino)?;
                abrir_no("featherdocs", "FeatherDocs", &destino).map(|_| trf!("{} página(s) abertas no FeatherDocs.", fluxo.len()))
            }).await.unwrap_or_else(|e| Err(trf!("Falha: {e}")))
        }, |r| r)
    }

    pub fn nome_documento(&self) -> Option<String> {
        Some(nome_do(&self.aberto.as_ref()?.pdf))
    }

    pub fn total_paginas(&self) -> u32 {
        self.aberto.as_ref().map_or(0, |a| a.tamanhos.len() as u32)
    }

    // ---------- Abas de documento ----------

    pub fn nome_da_aba(&self, i: usize) -> String {
        if i == self.ativa { self.nome_documento().unwrap_or_default() } else { self.guias[i].as_ref().map_or_else(String::new, |g| nome_do(&g.aberto.pdf)) }
    }

    fn modificada(&self, i: usize) -> bool {
        if i == self.ativa { self.aberto.as_ref().is_some_and(|a| a.pdf.modificado()) }
        else { self.guias[i].as_ref().is_some_and(|g| g.aberto.pdf.modificado()) }
    }

    /// O documento da frente vai para a gaveta com zoom, rolagem e Ctrl+Z dele.
    fn guardar_guia(&mut self) -> Option<Guia> {
        self.lembrar_pagina();
        Some(Guia {
            aberto: self.aberto.take()?,
            historico: std::mem::take(&mut self.historico),
            refeitos: std::mem::take(&mut self.refeitos),
            zoom: self.zoom,
            disposicao: self.disposicao,
            pagina: self.pagina,
            rolagem: Point::new(self.rolagem_x, self.viewport.map_or(0.0, |v| v.0)),
        })
    }

    /// O documento da frente sai da tela: os recentes guardam a página para voltar nela.
    fn lembrar_pagina(&mut self) {
        if let Some(c) = self.aberto.as_ref().and_then(|a| a.pdf.origem()) { self.recentes.lembrar(c, self.pagina); }
    }

    /// Põe a aba `i` na frente.
    /// A aba (a da frente ou outra) que tem `caminho` aberto, comparando o caminho real (link simbólico).
    fn aba_do_arquivo(&self, caminho: &std::path::Path) -> Option<usize> {
        let real = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let alvo = real(caminho);
        let mesma = |a: &Aberto| a.pdf.origem().is_some_and(|o| real(o) == alvo);
        if self.aberto.as_ref().is_some_and(mesma) { return Some(self.ativa); }
        self.guias.iter().position(|g| g.as_ref().is_some_and(|g| mesma(&g.aberto)))
    }

    /// Gravar um arquivo novo por cima de um aberto numa aba (até a da frente) apagaria o que se grava ou o documento.
    pub(crate) fn recusar_aberto(&mut self, destino: &std::path::Path) -> bool {
        let aberto = self.aba_do_arquivo(destino).is_some();
        if aberto { self.status = tr("Esse arquivo está aberto numa aba: feche-a ou escolha outro nome.").into(); }
        aberto
    }

    fn ir_para_aba(&mut self, i: usize) -> Task<Msg> {
        if i == self.ativa || i >= self.guias.len() { return Task::none(); }
        let Some(g) = self.guias[i].take() else { return Task::none() };
        self.guias[self.ativa] = self.guardar_guia();
        self.ativa = i;
        self.fechar_pendente = None;
        self.trazer(g)
    }

    /// Documento da gaveta para a frente: a tela volta como estava (as ferramentas recomeçam).
    fn trazer(&mut self, g: Guia) -> Task<Msg> {
        let (pdf, vis, id, tamanhos, voltar, avancar) = (g.aberto.pdf, g.aberto.vis, g.aberto.id, g.aberto.tamanhos, g.aberto.voltar, g.aberto.avancar);
        // A aba volta girada como estava (o giro é só da vista, não está no arquivo).
        let tarefa = self.entrar_sem_registro(pdf, vis, g.aberto.giro_vista);
        // É o mesmo documento de antes: um diálogo aberto para ele continua valendo. Os tamanhos vêm
        // da aba: o desenhador refeito em segundo plano depois de uma edição ainda pode ter os velhos.
        if let Some(a) = &mut self.aberto { a.id = id; a.tamanhos = tamanhos; a.voltar = voltar; a.avancar = avancar; }
        self.historico = g.historico;
        self.refeitos = g.refeitos;
        self.zoom = g.zoom;
        self.disposicao = g.disposicao;
        self.pagina = g.pagina;
        if self.painel == Some(Painel::Preflight) { self.reler_preflight(); }
        if self.disposicao == Disposicao::PaginaAPagina { return Task::batch([tarefa, self.rolar_para(self.pagina)]); }
        Task::batch([tarefa, Task::scroll_to(ID_MESA, g.rolagem)])
    }

    fn responder_fechar(&mut self, resposta: Option<bool>) -> Task<Msg> {
        let Some(alvo) = self.perguntar_fechar.take() else { return Task::none() };
        if self.salvando.is_some() { self.status = tr("Espere terminar de salvar para fechar.").into(); return Task::none(); }
        match resposta {
            None => Task::none(),
            Some(false) => {
                self.fechar_pendente = Some(alvo);
                if alvo == usize::MAX { self.update_interno(Msg::FecharJanela(WindowId::MAIN)) } else { self.fechar_aba(alvo) }
            }
            Some(true) => {
                // A janela: salva cada aba alterada; se alguma pedir "Salvar como" (sem arquivo ou assinada), para nela.
                let abas: Vec<usize> = if alvo == usize::MAX { (0..self.guias.len()).filter(|&i| self.modificada(i)).collect() } else { vec![alvo] };
                let mut tarefas = Vec::new();
                for i in abas {
                    tarefas.push(self.ir_para_aba(i));
                    tarefas.push(self.salvar(true));
                    if self.modificada(i) {
                        // Esperando o "Salvar como": a aba fecha quando ele terminar.
                        if alvo != usize::MAX { self.fechar_depois_de_salvar = self.id_aberto(); }
                        return Task::batch(tarefas);
                    }
                }
                tarefas.push(if alvo == usize::MAX { self.update_interno(Msg::FecharJanela(WindowId::MAIN)) } else { self.fechar_aba(alvo) });
                Task::batch(tarefas)
            }
        }
    }

    /// "Salvar antes de fechar?" por cima da tela.
    pub fn com_pergunta_fechar<'a>(&'a self, base: Element<'a, Msg>) -> Element<'a, Msg> {
        let Some(alvo) = self.perguntar_fechar else { return inicio::sem_camada(base) };
        let texto = if alvo == usize::MAX {
            let n = (0..self.guias.len()).filter(|&i| self.modificada(i)).count();
            if n == 1 { tr("Um documento tem alterações que não foram salvas.").to_string() } else { trf!("{n} documentos têm alterações que não foram salvas.") }
        } else { trf!("“{}” tem alterações que não foram salvas.", self.nome_da_aba(alvo)) };
        let botoes = row![
            feather_ui::dialogo::botao_secundario(tr("Cancelar"), Some(Msg::FecharResposta(None))),
            Space::new(Length::FILL, 0.0),
            feather_ui::dialogo::botao_secundario(tr("Não salvar"), Some(Msg::FecharResposta(Some(false)))),
            feather_ui::dialogo::botao_primario(tr("Salvar"), Some(Msg::FecharResposta(Some(true)))),
        ].spacing(8);
        feather_ui::dialogo::Dialogo::new(tr("Salvar antes de fechar?"), pelicano::column![text(texto).size(13), botoes].spacing(18))
            .icone("device-floppy").ao_fechar(Msg::FecharResposta(None)).largura(440.0).topo((inserir::janela().1 / 2.0 - 90.0).max(40.0)).altura_janela(inserir::altura()).sobre(base)
    }

    /// Fecha a aba `i`; com alterações não salvas, pergunta antes (`com_pergunta_fechar`).
    /// Há documento alterado por salvar, sem contar `fora` (o que está sendo fechado sem salvar).
    fn algum_alterado_alem(&self, fora: Option<u64>) -> bool {
        self.alterados().any(|(id, _)| Some(id) != fora)
    }

    /// Documentos com algo por salvar, de todas as abas. O que está sendo salvo conta: a gravação pode
    /// falhar (pendrive tirado), e a cópia de recuperação não pode sumir antes de dar certo.
    fn alterados(&self) -> impl Iterator<Item = (u64, &DocumentoPdf)> {
        let frente = self.aberto.iter().map(|a| (a.id, &a.pdf));
        frente.chain(self.guias.iter().flatten().map(|g| (g.aberto.id, &g.aberto.pdf)))
            .filter(|(id, p)| p.modificado() || self.salvando == Some(*id))
    }

    fn fechar_aba(&mut self, i: usize) -> Task<Msg> {
        if i >= self.guias.len() { return Task::none(); }
        let id = if i == self.ativa { self.id_aberto() } else { self.guias[i].as_ref().map(|g| g.aberto.id) };
        if self.salvando.is_some() && self.salvando == id { self.status = tr("Espere terminar de salvar para fechar.").into(); return Task::none(); }
        if self.modificada(i) && self.fechar_pendente != Some(i) {
            self.perguntar_fechar = Some(i);
            return Task::none();
        }
        self.fechar_pendente = None;
        let origem = if i == self.ativa { self.aberto.as_ref().map(|a| &a.pdf) } else { self.guias[i].as_ref().map(|g| &g.aberto.pdf) }
            .and_then(|pdf| pdf.origem()).map(PathBuf::from);
        if let Some(c) = origem {
            self.fechadas.retain(|f| *f != c);
            if self.fechadas.len() >= 20 { self.fechadas.remove(0); }
            self.fechadas.push(c);
        }
        if let Some(id) = id { recuperacao::apagar(id); }
        if !self.algum_alterado_alem(id) { recuperacao::apagar_recolhidas(); }
        if self.guias.len() == 1 {
            // Última aba: volta para a página inicial.
            self.lembrar_pagina();
            self.aberto = None;
            self.historico.clear();
            self.refeitos.clear();
            self.desenhadas.clear();
            // A análise das páginas, os fundos e as miniaturas ficavam na memória sem documento.
            self.objetos.clear();
            self.fundos.clear();
            self.fundos_pedidos.clear();
            self.org.limpar_miniaturas();
            self.status.clear();
            soltar_imagens();
            return Task::none();
        }
        let mut tarefa = Task::none();
        if i == self.ativa { tarefa = self.ir_para_aba(if i + 1 < self.guias.len() { i + 1 } else { i - 1 }); }
        self.guias.remove(i);
        if i < self.ativa { self.ativa -= 1; }
        soltar_imagens();
        tarefa
    }

    // ---------- Desenho das páginas ----------

    /// Joga fora o que foi desenhado (zoom, giro ou documento mudaram).
    fn invalidar(&mut self) -> Task<Msg> {
        self.descartar();
        // Documento ou giro mudaram (o zoom não passa por aqui): o fundo também vale menos.
        self.fundos.clear();
        self.fundos_pedidos.clear();
        self.geracao_fundos += 1;
        self.org.limpar_miniaturas();
        Task::batch([self.pedir_visiveis(), self.pedir_miniaturas()])
    }

    fn descartar(&mut self) {
        self.geracao = self.geracao.wrapping_add(1);
        // Fica só o desenho em volta da página atual, para cobrir a tela enquanto o novo vem.
        self.soltar_longe();
        self.pedidas.clear();
        GERACAO.store(self.geracao, std::sync::atomic::Ordering::Relaxed);
    }

    /// Guarda o estado anterior a uma mudança feita aos poucos (digitar num campo).
    fn guardar_desfazer(&mut self, antes: DocumentoPdf) {
        self.historico.push(antes);
        // O teto vale para o app todo: o Ctrl+Z das outras abas também ocupa memória.
        let outras: usize = self.guias.iter().flatten().map(|g| g.historico.peso() + g.refeitos.peso()).sum();
        self.historico.aparar(LIMITE_DESFAZER, LIMITE_DESFAZER_BYTES.saturating_sub(outras));
        self.refeitos.clear();
        self.scripts.rodada += 1;
        // Alteração nova: o "clique de novo para fechar sem salvar" volta a avisar.
        self.fechar_pendente = None;
    }

    /// Mudança de estrutura com um passo de Ctrl+Z; refaz a vista se deu certo.
    fn editar(&mut self, f: impl FnOnce(&mut DocumentoPdf) -> Result<String, String>) -> Task<Msg> {
        let Some(a) = &mut self.aberto else { return Task::none() };
        let antes = a.pdf.clone();
        let origem = a.pdf.origem().map(PathBuf::from);
        match f(&mut a.pdf) {
            Ok(aviso) => {
                // Quem troca o documento inteiro (cópia feita em fundo) traz o arquivo de quando copiou:
                // depois de um "Salvar como" no meio, o Ctrl+S gravaria por cima do original.
                if let Some(o) = origem { a.pdf.gravado_em(o); }
                // Nem toda função do core marca (Embutir fontes não marcava: Ctrl+S dizia "Nada para salvar").
                a.pdf.marcar_modificado();
                self.ultima_edicao_ok = true;
                self.objetos.clear();
                self.selecao_texto = None;
                self.form.campos = None;
                self.guardar_desfazer(antes);
                // O OCR guarda números de página que a edição pode ter mudado.
                self.ocr.cancelar();
                self.status = aviso;
                self.texto_da_pagina.0 = 0;
                self.refazer_vista()
            }
            Err(e) => {
                a.pdf = antes;
                self.ultima_edicao_ok = false;
                self.status = e;
                Task::none()
            }
        }
    }

    /// Como `editar`, mas o trabalho pesado roda numa cópia fora da thread da janela. Se o
    /// documento mudar no meio (outra edição, Ctrl+Z, outra aba), a cópia é descartada: aplicá-la
    /// apagaria a mudança feita no meio.
    pub fn editar_fora(&mut self, espera: &str, f: impl FnOnce(&mut DocumentoPdf) -> Result<String, String> + Send + 'static) -> Task<Msg> {
        let Some(a) = &self.aberto else { return Task::none() };
        let mut pdf = a.pdf.clone();
        let quando = (a.id, self.scripts.rodada);
        self.status = espera.into();
        Task::perform(async move {
            tokio::task::spawn_blocking(move || f(&mut pdf).map(|aviso| (Box::new(pdf), aviso))).await
                .unwrap_or_else(|e| Err(trf!("Falha: {e}")))
        }, move |r| Msg::EditadoFora(quando, r))
    }

    fn voltar(&mut self, desfazer: bool) -> Task<Msg> {
        let Some(a) = &mut self.aberto else { return Task::none() };
        let (de, para) = if desfazer { (&mut self.historico, &mut self.refeitos) } else { (&mut self.refeitos, &mut self.historico) };
        let Some(pdf) = de.pop() else {
            self.status = if desfazer { tr("Nada para desfazer.").into() } else { tr("Nada para refazer.").into() };
            return Task::none();
        };
        // O passo guardado traz o arquivo de quando foi guardado: depois de um "Salvar como", o
        // Ctrl+S gravaria por cima do original. O arquivo continua o de agora.
        let origem = a.pdf.origem().map(PathBuf::from);
        para.push(std::mem::replace(&mut a.pdf, pdf));
        if let Some(o) = origem { a.pdf.gravado_em(o); }
        self.scripts.rodada += 1;
        // O passo guardado traz o `modificado` de quando foi guardado (talvez antes de salvar).
        a.pdf.marcar_modificado();
        self.ocr.cancelar();
        // O Ctrl+Z pode ter tirado a camada da área lida; a leitura é de antes dele, então o "Tornar
        // pesquisável" pede para ler a área de novo (a `rodada` mudou).
        self.regiao.pesquisavel = false;
        self.objetos.clear();
        self.selecao_texto = None;
        self.form.campos = None;
        self.edicao = None;
        // O índice do marcador e do link escolhidos é do documento de antes: Excluir apagaria outro.
        self.navegacao.escolhido = None;
        self.navegacao.link = None;
        self.status = if desfazer { tr("Desfeito.").into() } else { tr("Refeito.").into() };
        self.texto_da_pagina.0 = 0;
        let total = a.pdf.total_paginas();
        self.org.selecao.retain(|&p| p <= total);
        self.refazer_vista()
    }

    /// Altura de cada "linha" da mesa (uma página, ou duas lado a lado).
    pub fn linhas(&self) -> Vec<(Vec<u32>, f32)> {
        let Some(aberto) = &self.aberto else { return Vec::new() };
        let mut grupos: Vec<Vec<u32>> = Vec::new();
        for n in 1..=aberto.tamanhos.len() as u32 {
            let comeca = match self.disposicao {
                Disposicao::DuasPaginas => n % 2 == 1,
                Disposicao::DuasComCapa => n == 1 || n % 2 == 0,
                Disposicao::UmaPagina | Disposicao::PaginaAPagina => true,
            };
            match grupos.last_mut() { Some(g) if !comeca => g.push(n), _ => grupos.push(vec![n]) }
        }
        grupos.into_iter().map(|paginas| {
            let altura = paginas.iter().map(|&n| (aberto.virar(aberto.tamanhos[n as usize - 1]).1 * self.zoom).round()).fold(0.0, f32::max);
            (paginas, altura)
        }).filter(|(paginas, _): &(Vec<u32>, f32)| self.disposicao != Disposicao::PaginaAPagina || paginas.contains(&self.pagina)).collect()
    }

    /// Retângulo de cada página no conteúdo da mesa (o mesmo arranjo de `tela::paginas`).
    pub fn posicoes(&self) -> Vec<(u32, Rect)> {
        let Some(aberto) = &self.aberto else { return Vec::new() };
        let tamanho = |n: u32| {
            let (l, a) = aberto.virar(aberto.tamanhos[n as usize - 1]);
            ((l * self.zoom).round(), (a * self.zoom).round())
        };
        let largura = |ns: &[u32]| ns.iter().map(|&n| tamanho(n).0).sum::<f32>() + VAO_PAGINAS * (ns.len() as f32 - 1.0);
        let linhas = self.linhas();
        let mesa = (linhas.iter().map(|(ns, _)| largura(ns)).fold(0.0, f32::max) + 2.0 * VAO_PAGINAS)
            .max(self.viewport.map_or(self.tamanho_mesa.get().width, |v| v.1));
        let (mut y, mut lista) = (VAO_PAGINAS, Vec::new());
        for (ns, h) in &linhas {
            let mut x = VAO_PAGINAS + (mesa - 2.0 * VAO_PAGINAS - largura(ns)) / 2.0;
            for &n in ns {
                let (l, a) = tamanho(n);
                lista.push((n, Rect { x, y, width: l, height: a }));
                x += l + VAO_PAGINAS;
            }
            y += h + VAO_PAGINAS;
        }
        lista
    }

    /// Páginas na tela e uma altura de página de cada lado: as que `pedir_visiveis` desenha e as que ficam na memória.
    fn perto_da_tela(&self) -> Vec<(u32, Rect)> {
        let (topo, _, altura) = self.viewport.unwrap_or((0.0, 0.0, 900.0));
        self.posicoes().into_iter().filter(|(_, r)| r.y + r.height >= topo - r.height && r.y <= topo + altura + r.height).collect()
    }

    /// Guarda só o desenho das páginas perto da tela. Com "atual ± 1" a página da folga era
    /// desenhada, jogada fora no `Rolou` seguinte e desenhada de novo, sem parar, durante a rolagem.
    fn soltar_longe(&mut self) {
        let perto: HashSet<u32> = self.perto_da_tela().into_iter().map(|(p, _)| p).collect();
        self.desenhadas.retain(|p, _| perto.contains(p));
        self.fundos.retain(|p, _| perto.contains(p));
        self.fundos_pedidos.retain(|p| perto.contains(p));
        // A análise de cada página (letras e traços) é relida quando a página volta; com a busca
        // aberta ela fica, porque os achados apontam para todas.
        if !self.busca.aberta { self.objetos.retain(|p, _| perto.contains(p)); }
    }

    /// Página escura: retângulos (em pixels do desenho) das fotos, gráficos e carimbos, que ficam
    /// com as cores de verdade. Página girada fica sem nenhum (tudo escurece).
    fn fotos_da_pagina(&self, pagina: u32, escala: f32, trecho: Option<[u32; 4]>) -> Vec<[u32; 4]> {
        self.objetos.get(&pagina).filter(|o| o.giro == 0).map(|o| {
            let (dx, dy) = trecho.map_or((0.0, 0.0), |t| (t[0] as f32, t[1] as f32));
            o.lista.iter().filter(|x| matches!(x.tipo, featherpdf_core::TipoObjeto::Imagem { .. } | featherpdf_core::TipoObjeto::Grupo)).map(|x| {
                let x0 = ((x.caixa[0] - o.caixa[0]) * escala - dx).max(0.0);
                let y0 = ((o.caixa[3] - x.caixa[3]) * escala - dy).max(0.0);
                [x0 as u32, y0 as u32, ((x.caixa[2] - x.caixa[0]) * escala).ceil() as u32, ((x.caixa[3] - x.caixa[1]) * escala).ceil() as u32]
            }).collect()
        }).unwrap_or_default()
    }

    /// Pede as páginas na tela e uma de cada lado; as outras ficam como papel em branco.
    /// Página grande demais para um desenho só (zoom alto) é pedida só no trecho à vista.
    fn pedir_visiveis(&mut self) -> Task<Msg> {
        let (topo, largura, altura) = self.viewport.unwrap_or((0.0, 0.0, 900.0));
        let visiveis = self.perto_da_tela();
        self.ler_objetos(&visiveis.iter().map(|v| v.0).collect::<Vec<_>>());
        let Some(aberto) = &self.aberto else { return Task::none() };
        let escala = (self.zoom * self.escala_tela).clamp(0.1, 16.0);
        let tela = Rect { x: self.rolagem_x, y: topo, width: largura.max(1.0), height: altura };
        // Folga de meia tela em volta, para rolar um pouco sem esperar desenho novo.
        let folga = Rect { x: tela.x - tela.width / 2.0, y: tela.y - tela.height / 2.0, width: tela.width * 2.0, height: tela.height * 2.0 };
        let mut tarefas = Vec::new();
        for (pagina, r) in visiveis {
            let (pl, pa) = aberto.virar(aberto.tamanhos[pagina as usize - 1]);
            // shortcut: no modo escuro o fundo sairia claro (sem o `escurecer`); fica sem fundo.
            if !self.modo_escuro && pl * escala * pa * escala > LIMITE_INTEIRA && !self.fundos.contains_key(&pagina) && self.fundos_pedidos.insert(pagina) {
                let (vis, g) = (aberto.vis.girado(aberto.giro_vista), self.geracao_fundos);
                let escala_fundo = (2_000_000.0 / (pl * pa)).sqrt().clamp(0.1, 8.0);
                tarefas.push(Task::perform(async move {
                    let _vez = DESENHOS.acquire().await;
                    tokio::task::spawn_blocking(move || { alocador::prioridade_baixa(); vis.desenhar(pagina, escala_fundo) }).await
                        .unwrap_or_else(|e| Err(e.to_string()))
                }, move |r| Msg::Fundo(g, pagina, r)));
            }
            let (pl, pa) = (pl * escala, pa * escala);
            // Pedaço da página, em pixels do desenho.
            let em_pixels = |v: Rect| -> [u32; 4] {
                let f = escala / self.zoom;
                let x0 = ((v.x - r.x) * f).floor().clamp(0.0, pl) as u32;
                let y0 = ((v.y - r.y) * f).floor().clamp(0.0, pa) as u32;
                let x1 = ((v.x + v.width - r.x) * f).ceil().clamp(0.0, pl) as u32;
                let y1 = ((v.y + v.height - r.y) * f).ceil().clamp(0.0, pa) as u32;
                [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
            };
            // Página estreita e comprida (faixa de 600×20000) passa do lado máximo mesmo com poucos pixels.
            let trecho = if pl * pa <= LIMITE_INTEIRA && pl <= 8000.0 && pa <= 8000.0 { None } else {
                let Some(pedido) = interseccao(r, folga) else { continue };
                let Some(vista) = interseccao(r, tela) else { continue };
                let precisa = em_pixels(vista);
                let cobre = |t: [u32; 4]| t[0] <= precisa[0] && t[1] <= precisa[1]
                    && t[0] + t[2] >= precisa[0] + precisa[2] && t[1] + t[3] >= precisa[1] + precisa[3];
                if self.desenhadas.get(&pagina).is_some_and(|d| d.geracao == self.geracao && d.trecho.is_some_and(cobre)) { continue; }
                let mut t = em_pixels(pedido);
                // O desenhador recusa mais de 8000 px de lado.
                t[2] = t[2].min(8000);
                t[3] = t[3].min(8000);
                // Nem mais de 20 MP (monitor 4K com folga passa disso): fica só o que está na tela.
                if t[2] as u64 * t[3] as u64 > 20_000_000 { t = [precisa[0], precisa[1], precisa[2].min(8000), precisa[3].min(8000)]; }
                Some(t)
            };
            if trecho.is_none() && self.desenhadas.get(&pagina).is_some_and(|d| d.geracao == self.geracao && d.trecho.is_none()) { continue; }
            if !self.pedidas.insert(pagina) { continue; }
            let vis = aberto.vis.girado(aberto.giro_vista);
            let geracao = self.geracao;
            self.inicio_render.insert(pagina, Instant::now());
            let fotos = self.modo_escuro.then(|| self.fotos_da_pagina(pagina, escala, trecho));
            tarefas.push(Task::perform(async move {
                let _vez = DESENHOS.acquire().await;
                // Zoom ou rolagem mudaram enquanto esperava a vez: o resultado iria para o lixo.
                if GERACAO.load(std::sync::atomic::Ordering::Relaxed) != geracao { return Err("obsoleto".into()); }
                tokio::task::spawn_blocking(move || {
                    alocador::prioridade_baixa();
                    let mut r = match trecho {
                        Some(t) => vis.desenhar_trecho(pagina, escala, t),
                        None => vis.desenhar(pagina, escala),
                    }?;
                    if let Some(f) = fotos { featherpdf_core::escurecer(&mut r.rgba, r.largura, &f); }
                    Ok(r)
                }).await.unwrap_or_else(|e| Err(trf!("Falha na tarefa de desenho: {e}")))
            }, move |resultado| Msg::Desenhada { geracao, pagina, escala, trecho, resultado }));
        }
        Task::batch(tarefas)
    }

    /// Página no terço de cima da área visível.
    fn pagina_no_meio(&self) -> u32 {
        // Página a página: a tela mostra só a atual (a roda troca na beira dela, `RodaPagina`).
        if self.disposicao == Disposicao::PaginaAPagina { return self.pagina; }
        let Some((topo, _, altura)) = self.viewport else { return self.pagina };
        let meio = topo + altura / 3.0;
        let mut y = VAO_PAGINAS;
        for (paginas, h) in self.linhas() {
            if meio <= y + h + VAO_PAGINAS { return paginas[0]; }
            y += h + VAO_PAGINAS;
        }
        self.total_paginas().max(1)
    }

    /// Rola a mesa e já anota a posição: o `Rolou` só chega depois do próximo quadro (às vezes
    /// 100 ms depois), e o zoom seguinte, calculado com a posição velha, fazia a tela pular.
    fn rolar_mesa(&mut self, alvo: Point) -> Task<Msg> {
        if let Some((_, w, h)) = self.viewport.or(Some((0.0, self.tamanho_mesa.get().width, self.tamanho_mesa.get().height))) {
            let altura = self.linhas_alturas() + VAO_PAGINAS;
            let largura = self.posicoes().iter().map(|(_, r)| r.x + r.width).fold(0.0, f32::max) + VAO_PAGINAS;
            self.viewport = Some((alvo.y.clamp(0.0, (altura - h).max(0.0)), w, h));
            self.rolagem_x = alvo.x.clamp(0.0, (largura - w).max(0.0));
        }
        Task::scroll_to(ID_MESA, alvo)
    }

    /// Altura do conteúdo da mesa até o fim da última linha (com o vão de cima).
    fn linhas_alturas(&self) -> f32 {
        self.linhas().iter().map(|(_, h)| h + VAO_PAGINAS).sum::<f32>()
    }

    fn rolar_para(&mut self, pagina: u32) -> Task<Msg> { self.rolar_para_em(pagina, 0.0) }

    /// Rola até a página `pagina`, `dy` pixels abaixo do topo dela.
    pub(crate) fn rolar_para_em(&mut self, pagina: u32, dy: f32) -> Task<Msg> {
        let mut y = dy;
        for (paginas, h) in self.linhas() {
            if paginas.contains(&pagina) { break; }
            y += h + VAO_PAGINAS;
        }
        // Página a página: a mesa troca de página no lugar e a rolagem pode já estar no topo (sem Rolou que peça o desenho);
        // a posição fica anotada já, porque a roda olha se está na beira da página.
        if self.disposicao == Disposicao::PaginaAPagina {
            self.rolagem_suave = None;
            let rolar = self.rolar_mesa(Point::new(self.rolagem_x, y));
            return Task::batch([rolar, self.pedir_visiveis()]);
        }
        Task::scroll_to(ID_MESA, Point::new(self.rolagem_x, y))
    }

    /// Quantos pixels abaixo do topo da página está a altura `topo` (pontos do PDF), com uma folga em cima.
    /// Página de lado (90°/270°): `None`, o destino fica na página inteira.
    pub(crate) fn deslocamento_do_topo(&self, pagina: u32, topo: f32) -> Option<f32> {
        let (pag, giro) = self.aberto.as_ref()?.geometria_vista(pagina).ok()?;
        if giro % 180 != 0 { return None; }
        let r = crate::edicao::na_tela([pag[0], topo, pag[2], topo], pag, giro, self.zoom);
        // Topo abaixo da página (/XYZ com 0, /FitR estranho): no máximo o pé dela, não o vão nem a página seguinte.
        let altura = (pag[3] - pag[1]) * self.zoom;
        Some((r.y.min(altura) - 12.0).max(0.0))
    }

    /// Ctrl+roda: o ponto da página embaixo do mouse fica embaixo do mouse.
    /// O zoom anda até o alvo em alguns quadros (`ZoomQuadro`), em vez de saltar 10% de uma vez.
    fn zoom_no_ponteiro(&mut self, fator: f32) -> Task<Msg> {
        // O alvo da rolagem suave é em pixels do zoom de antes.
        self.rolagem_suave = None;
        let alvo = (self.zoom_animado.map_or(self.zoom, |z| z.alvo) * fator).clamp(ZOOM_MIN, ZOOM_MAX);
        let ancora = match self.zoom_animado { Some(z) => Some(z.ancora), None => self.ancora_do_ponteiro() };
        let Some(ancora) = ancora else { return self.mudar_zoom(alvo) };
        self.zoom_animado = Some(ZoomAnimado { alvo, ancora });
        Task::none()
    }

    /// Página embaixo do mouse, o ponto dentro dela (em fração) e onde ele está na mesa.
    fn ancora_do_ponteiro(&self) -> Option<(u32, f32, f32, Point)> {
        let Size { width: w, height: h } = self.tamanho_mesa.get();
        if w < 1.0 || h < 1.0 { return None; }
        let topo = self.viewport.map_or(0.0, |v| v.0);
        let (px, py) = inserir::ponteiro();
        let (_, altura_janela) = inserir::janela();
        // shortcut: a origem da mesa vem do layout de tela::janela (o scrollable só dá o tamanho);
        // mudou o rodapé ou o painel de ferramentas, ajuste aqui.
        let (ox, abaixo) = if self.leitura { (0.0, 0.0) } else { (12.0 + if self.ferramentas_abertas { 280.0 } else { 0.0 }, 71.0) };
        let local = Point::new((px - ox).clamp(0.0, w), (py - (altura_janela - abaixo - h)).clamp(0.0, h));
        let ponto = Point::new(self.rolagem_x + local.x, topo + local.y);
        // Distância do ponto até a página (0 dentro dela).
        let perto = |r: &Rect| (r.x - ponto.x).max(ponto.x - r.x - r.width).max(0.0) + (r.y - ponto.y).max(ponto.y - r.y - r.height).max(0.0);
        let (n, r) = self.posicoes().into_iter().min_by(|a, b| perto(&a.1).total_cmp(&perto(&b.1)))?;
        Some((n, (ponto.x - r.x) / r.width, (ponto.y - r.y) / r.height, local))
    }

    fn quadro_de_zoom(&mut self) -> Task<Msg> {
        let Some(ZoomAnimado { alvo, ancora: (n, fx, fy, local) }) = self.zoom_animado else { return Task::none() };
        // Anda 25% do que falta por quadro: rápido no começo, assenta suave. Com 40% ficava seco.
        // Assenta a 0,5% do alvo (~170 ms): o fim da curva não se vê e só atrasava o desenho nítido.
        let mut zoom = self.zoom + (alvo - self.zoom) * 0.25;
        let chegou = (alvo - zoom).abs() < alvo * 0.005;
        if chegou { zoom = alvo; self.zoom_animado = None; }
        let rolar = self.mudar_zoom_e(zoom, move |app| {
            let Some((_, r)) = app.posicoes().into_iter().find(|p| p.0 == n) else { return app.rolar_para(n) };
            // Pixel inteiro: meio pixel de rolagem faz a imagem tremer a cada quadro.
            let quer = Point::new(r.x + fx * r.width - local.x, r.y + fy * r.height - local.y);
            let tarefa = app.rolar_mesa(Point::new(quer.x.max(0.0).round(), quer.y.max(0.0).round()));
            // Página menor que a tela fica no meio e a rolagem não segura o ponto: a âncora passa a ser o que
            // está embaixo do mouse agora. Senão, quando a página enchia a tela, a rolagem pulava de uma vez.
            let topo = app.viewport.map_or(0.0, |v| v.0);
            // Só onde a rolagem bateu no limite: refazer sempre acumulava o meio pixel do arredondamento.
            if let Some(z) = app.zoom_animado.as_mut() {
                if (app.rolagem_x - quer.x).abs() > 1.0 { z.ancora.1 = (app.rolagem_x + local.x - r.x) / r.width; }
                if (topo - quer.y).abs() > 1.0 { z.ancora.2 = (topo + local.y - r.y) / r.height; }
            }
            tarefa
        });
        // Fim da animação: desenha já, sem os 60 ms do ZoomParou (que ficam para a rodinha sem animação).
        if !chegou { return rolar; }
        self.zoom_esperando = false;
        Task::batch([rolar, self.pedir_visiveis()])
    }

    fn mudar_zoom(&mut self, zoom: f32) -> Task<Msg> {
        self.mudar_zoom_e(zoom, |app| app.rolar_para(app.pagina))
    }

    fn mudar_zoom_e(&mut self, zoom: f32, rolar: impl FnOnce(&mut Self) -> Task<Msg>) -> Task<Msg> {
        // Zoom mudou por outro caminho: a caixa volta a mostrar o atual.
        self.campo_zoom = None;
        let zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (zoom - self.zoom).abs() < 0.001 { return Task::none(); }
        self.zoom = zoom;
        let rolar = rolar(self);
        // Cada passo da rodinha pedia um desenho novo da planta inteira; só desenha quando o zoom para.
        self.descartar();
        let g = self.geracao;
        self.zoom_esperando = true;
        let esperar = Task::perform(async { tokio::time::sleep(Duration::from_millis(60)).await }, move |_| Msg::ZoomParou(g));
        Task::batch([esperar, rolar])
    }

    // ---------- Arquivo ----------

    fn abrir_caminho(caminho: PathBuf, senha: Option<String>) -> Task<Msg> {
        let pedir = caminho.clone();
        Task::perform(async move {
            tokio::task::spawn_blocking(move || {
                // As etapas vão ao Console do F12, como o "[abrir]" do FeatherSheet.
                let inicio = Instant::now();
                // Uma imagem PNG/JPG abre como PDF novo de uma página (TIFF: uma por página do arquivo); um .txt, como texto corrido.
                let mut pdf = if juntar::vira_pdf(&caminho) { juntar::documento_de_arquivo(&caminho)? }
                    else { featherpdf_io::abrir_com_senha(&caminho, senha.as_deref())? };
                // Comentário sem desenho (/AP) ganha um; aí a tela desenha a partir do documento, não do arquivo.
                let desenhados = pdf.desenhar_comentarios_sem_aparencia();
                let ler = inicio.elapsed();
                let mapeado = (!juntar::vira_pdf(&caminho) && desenhados == 0).then(|| Visualizador::do_arquivo(&caminho, pdf.total_paginas())).flatten();
                let vis = match mapeado { Some(v) => v, None => Visualizador::novo(pdf.serializar()?)? };
                let serializar = inicio.elapsed() - ler;
                monitor::anotar(format!("[abrir] {} páginas em {} · ler a estrutura {} · serializar {} · preparar o desenho {}",
                    pdf.total_paginas(), monitor::tempo(inicio.elapsed()), monitor::tempo(ler),
                    monitor::tempo(serializar), monitor::tempo(inicio.elapsed() - ler - serializar)));
                Ok((pdf, vis))
            }).await.unwrap_or_else(|e| Err(trf!("Falha ao abrir: {e}")))
        }, move |r| match r {
            Err(e) if e == featherpdf_core::PRECISA_SENHA => Msg::Senha(desbloquear::Sb::Pedir(pedir.clone(), None)),
            Err(e) if e == featherpdf_core::SENHA_ERRADA => Msg::Senha(desbloquear::Sb::Pedir(pedir.clone(), Some(e))),
            r => Msg::Aberto(r),
        })
    }

    /// Documento aberto do disco ou criado: numa aba nova, a não ser que a da frente seja o
    /// "sem título" intocado do começo.
    pub(crate) fn entrar(&mut self, pdf: DocumentoPdf, vis: Visualizador) -> Task<Msg> {
        // O mesmo arquivo em duas abas: o segundo Ctrl+S apagava o que o primeiro salvou.
        if let Some(i) = pdf.origem().and_then(|c| self.aba_do_arquivo(c)) {
            self.status = tr("Este PDF já está aberto nesta aba.").into();
            return self.ir_para_aba(i);
        }
        if let Some(caminho) = pdf.origem() {
            self.recentes.registrar(caminho, pdf.total_paginas());
        }
        // Sem origem o PDF sempre conta como modificado: o que diz "intocado" é não ter Ctrl+Z.
        // Só o "PDF em branco" sem mexer: foto ou "Imagens para PDF" de uma página também não têm
        // arquivo nem Ctrl+Z, e abrir outro por cima perdia o que não foi salvo.
        let intocado = self.aberto.as_ref().is_none_or(|a| self.em_branco == Some(a.id) && self.historico.is_empty());
        if !intocado {
            self.guias[self.ativa] = self.guardar_guia();
            self.guias.push(None);
            self.ativa = self.guias.len() - 1;
        }
        // O A4 em branco do início não tem arquivo: o zoom escolhido vale para PDF aberto.
        let do_disco = pdf.origem().is_some();
        // Reabre com a vista girada como foi deixada; já no primeiro desenho pedido.
        let giro = pdf.origem().map_or(0, |c| self.recentes.giro(c));
        let entrar = self.entrar_sem_registro(pdf, vis, giro);
        if !do_disco { return entrar; }
        let zoom = self.zoom_ao_abrir();
        // Volta para onde parou da última vez (depois do zoom: a posição depende dele).
        let parou = self.aberto.as_ref().and_then(|a| a.pdf.origem()).and_then(|c| self.recentes.pagina(c)).filter(|&p| p > 1);
        let Some(p) = parou else { return Task::batch([entrar, zoom]) };
        self.pagina = p;
        Task::batch([entrar, zoom, self.rolar_para(p)])
    }

    /// Põe o documento na frente e recomeça as ferramentas, sem mexer nas abas.
    /// Documento sem arquivo (novo, anexo aberto) numa aba própria; o Ctrl+S pede onde salvar.
    pub(crate) fn nova_aba(&mut self, pdf: DocumentoPdf, vis: Visualizador) -> Task<Msg> {
        if self.aberto.is_some() {
            self.guias[self.ativa] = self.guardar_guia();
            self.guias.push(None);
            self.ativa = self.guias.len() - 1;
        }
        self.entrar_sem_registro(pdf, vis, 0)
    }

    fn entrar_sem_registro(&mut self, pdf: DocumentoPdf, vis: Visualizador, giro_vista: i64) -> Task<Msg> {
        let tamanhos = vis.tamanhos();
        self.status = trf!("{} página(s)", tamanhos.len());
        if pdf.reparado() { self.status = tr(REPARADO).into(); }
        let id = novo_id();
        if let Some(t) = pdf.origem().and_then(data_do_arquivo) { self.datas.insert(id, t); }
        self.aberto = Some(Aberto { id, pdf, vis, tamanhos, giro_vista, voltar: Vec::new(), avancar: Vec::new() });
        // Outro documento: o texto guardado e a voz eram do anterior.
        self.texto_da_pagina.0 = 0;
        self.voz.parar();
        self.voz_pagina = None;
        self.monitor.insp.novo_documento();
        self.validacao = None;
        self.assinatura = None;
        self.ocr.cancelar();
        self.exportar.esquecer();
        self.scripts.rodada += 1;
        // A comparação é deste documento contra a versão antiga dele: outra aba não herda trechos nem sobreposição.
        self.comparar = Default::default();
        // Escolhas feitas no documento de antes: Excluir ou Aplicar acertariam outro item deste.
        self.navegacao.escolhido = None;
        self.navegacao.link = None;
        self.tarjas.marcas.clear();
        self.comentarios.pendente = None;
        self.ler_navegacao();
        self.pagina = 1;
        self.historico.clear();
        self.refeitos.clear();
        self.objetos.clear();
        self.selecao_texto = None;
        self.form = Default::default();
        self.escolhidos = None;
        self.edicao = None;
        self.medidas.feitas.clear();
        self.medidas.atual = None;
        self.org.selecao = std::collections::BTreeSet::from([1]);
        self.org.dialogo = None;
        self.campo_pagina = None;
        self.rolagem_suave = None;
        // Os desenhos são do documento anterior.
        self.desenhadas.clear();
        let rolar = Task::scroll_to(ID_MESA, Point::new(0.0, 0.0));
        let desenhar = self.invalidar();
        Task::batch([desenhar, rolar])
    }

    /// Depois de mexer na estrutura (girar, excluir), a vista é refeita do PDF editado.
    fn refazer_vista(&mut self) -> Task<Msg> {
        // A tarja marca página e posição: depois de excluir, mover ou desfazer, cairia no lugar errado.
        // O link em edição é um índice em /Annots: apagar um comentário antes dele o deslocaria.
        self.navegacao.link = None;
        if !self.tarjas.marcas.is_empty() {
            self.tarjas.marcas.clear();
            self.status.push_str(tr(" As marcas de tarja foram descartadas (o documento mudou); marque de novo."));
        }
        // Edição e Ctrl+Z mudam o sumário: o painel aberto relê (anexos só com o painel, ler é caro).
        if matches!(self.painel, Some(Painel::Marcadores | Painel::Anexos)) { self.ler_navegacao(); }
        if self.painel == Some(Painel::Preflight) { self.reler_preflight(); }
        let Some(aberto) = &mut self.aberto else { return Task::none() };
        // Gravar e reinterpretar o PDF leva segundos num arquivo grande: vai para outra thread e a
        // janela não para. Os tamanhos saem do documento na hora; quem desenhar, imprimir ou
        // exportar antes espera o desenhador novo (nunca usa o velho).
        // Página apagada, movida ou de volta pelo Ctrl+Z: o desenho guardado pelo número seria de outra
        // página e ficaria na tela até o novo chegar (a pessoa apertava Delete de novo).
        let ordem = aberto.pdf.ordem_paginas();
        if ordem != self.ordem_vista { self.desenhadas.clear(); self.ordem_vista = ordem; }
        let Some(aberto) = &mut self.aberto else { return Task::none() };
        let pdf = aberto.pdf.clone();
        let (vis, pronto) = Visualizador::em_segundo_plano(&aberto.vis, move || pdf.serializar());
        aberto.tamanhos = aberto.pdf.tamanhos();
        aberto.vis = vis.clone();
        self.vez_da_vista += 1;
        let (id, vez) = (aberto.id, self.vez_da_vista);
        self.monitor.insp.sujo = true;
        // As tabelas lidas para o Converter eram do documento antes da mudança.
        self.exportar.esquecer();
        self.pagina = self.pagina.min(aberto.tamanhos.len() as u32).max(1);
        let tabelas = if self.janelas.aberta(Auxiliar::Converter) { self.ler_tabelas() } else { Task::none() };
        let conferir = Task::perform(async move {
            tokio::task::spawn_blocking(move || {
                let r = pronto.recv().unwrap_or_else(|_| Err(tr("Falha ao preparar o desenho das páginas.").into()));
                (vis.tamanhos(), r)
            }).await.unwrap_or_else(|e| (Vec::new(), Err(e.to_string())))
        }, move |(tamanhos, r)| Msg::VistaPronta(id, vez, tamanhos, r));
        Task::batch([self.invalidar(), tabelas, conferir])
    }

    /// Ctrl+S. `ja`: grava sem sair da thread da janela (antes de fechar: a aba fecha logo
    /// depois); senão em segundo plano.
    fn salvar(&mut self, ja: bool) -> Task<Msg> {
        if self.salvando.is_some() { self.status = tr("Ainda salvando o documento anterior…").into(); return Task::none(); }
        let Some(a) = &self.aberto else { return Task::none() };
        if !a.pdf.modificado() { self.status = tr("Nada para salvar.").into(); return Task::none(); }
        // Recuperado ao abrir: gravar por cima trocaria o original pelo que deu para ler dele.
        if a.pdf.reparado() { self.status = tr(REPARADO).into(); return self.escolher_destino(); }
        let (id, origem) = (a.id, a.pdf.origem().map(PathBuf::from));
        let Some(d) = origem else { return self.escolher_destino() };
        // Outro programa (ou outra janela) gravou o arquivo depois: gravar por cima apagaria o que ele fez.
        if self.datas.get(&id).is_some_and(|t| data_do_arquivo(&d).is_some_and(|agora| agora != *t)) {
            self.status = tr("O arquivo mudou no disco depois que foi aberto aqui (outro programa ou janela): salve com outro nome para não apagar essa mudança.").into();
            return self.escolher_destino();
        }
        if !ja { return self.gravar_em_segundo_plano(d, true); }
        if let Err((_, e)) = original_sem_assinatura(&d) { self.status = e; return self.escolher_destino(); }
        self.salvar_ja = true;
        let tarefa = self.update_interno(Msg::DestinoEscolhido(id, Some(d)));
        self.salvar_ja = false;
        tarefa
    }

    /// Grava o documento da frente em `destino` numa thread à parte: num PDF grande isso leva
    /// segundos. `conferir_assinatura`: é o próprio arquivo, e um original assinado pede "Salvar como".
    fn gravar_em_segundo_plano(&mut self, destino: PathBuf, conferir_assinatura: bool) -> Task<Msg> {
        if self.salvando.is_some() { self.status = tr("Ainda salvando o documento anterior…").into(); return Task::none(); }
        let Some(a) = &mut self.aberto else { return Task::none() };
        let (pdf, id) = (a.pdf.clone(), a.id);
        let assinado = a.pdf.modificado() && assinar::tem_assinatura(&a.pdf);
        a.pdf.comecar_a_salvar();
        self.salvando = Some(id);
        self.status = tr("Salvando…").into();
        let alvo = destino.clone();
        let gravar = move || -> Result<(), (bool, String)> {
            if conferir_assinatura { original_sem_assinatura(&alvo)?; }
            let mut pdf = pdf;
            featherpdf_io::salvar_como(&mut pdf, &alvo).map_err(|e| (false, e))
        };
        // Nos testes a tarefa não roda: grava na hora, pelo mesmo caminho.
        if cfg!(test) { let r = gravar(); return self.update_interno(Msg::Salvo(id, destino, assinado, r)); }
        Task::perform(async move { tokio::task::spawn_blocking(gravar).await.unwrap_or_else(|e| Err((false, e.to_string()))) },
            move |r| Msg::Salvo(id, destino.clone(), assinado, r))
    }

    /// O documento (da frente ou de outra aba) pelo id.
    fn documento_mut(&mut self, id: u64) -> Option<&mut DocumentoPdf> {
        if self.id_aberto() == Some(id) { return self.aberto.as_mut().map(|a| &mut a.pdf); }
        self.guias.iter_mut().flatten().find(|g| g.aberto.id == id).map(|g| &mut g.aberto.pdf)
    }

    /// O documento na frente, para conferir na volta de um diálogo.
    pub fn id_aberto(&self) -> Option<u64> { self.aberto.as_ref().map(|a| a.id) }

    fn escolher_destino(&self) -> Task<Msg> {
        let Some(id) = self.id_aberto() else { return Task::none() };
        let nome = self.nome_documento().unwrap_or_else(|| tr("documento.pdf").into());
        Task::perform(async move {
            rfd::AsyncFileDialog::new()
                .add_filter("PDF", &["pdf"]).set_file_name(nome).save_file().await
                .map(|h| h.path().to_path_buf())
        }, move |d| Msg::DestinoEscolhido(id, d))
    }

    fn atualizar(&mut self, msg: Msg) -> Task<Msg> {
        let (status_antes, trabalho_antes, inicio) = (self.status.clone(), self.trabalho_em_curso(), Instant::now());
        // Mensagem lenta vai para o console (F12) com o Debug: o texto de uma senha digitada fica de fora.
        let nome = match &msg {
            Msg::Senha(desbloquear::Sb::Texto(_)) | Msg::Prot(proteger::Pr::Campo(..))
            | Msg::Assin(assinar::As::Campo(assinar::Campo::Senha, _)) => "(senha)".to_string(),
            m => monitor::nome_curto(m),
        };
        // Só a chamada de fora anota: as de dentro (Salvar → Destino) já contam no tempo dela.
        self.monitor.profundidade += 1;
        let tarefa = self.update_interno(msg);
        self.monitor.profundidade -= 1;
        let tarefa = if self.monitor.profundidade > 0 { tarefa }
            else { Task::batch([tarefa, self.observar(&status_antes, trabalho_antes, inicio.elapsed(), &nome)]) };
        // Na página inicial, as capas dos recentes que ainda não foram desenhadas.
        let tarefa = if self.aberto.is_none() && self.monitor.profundidade == 0 { Task::batch([tarefa, self.pedir_capas()]) } else { tarefa };
        self.atualizar_texto();
        self.reler_campos();
        // Uma edição esvazia os objetos lidos: com a busca aberta, os achados são refeitos.
        // Sem termo não há achado a refazer: reler todas as páginas travava cada edição num PDF grande.
        if self.busca.aberta && !self.busca.termo.trim().is_empty() && self.aberto.is_some() && self.objetos.is_empty() {
            let atual = self.busca.atual;
            let total = self.total_paginas();
            self.ler_objetos_sempre(&(1..=total).collect::<Vec<_>>());
            self.update_busca_refazer(atual);
        }
        tarefa
    }

    /// Os módulos chamam `update` como no Iced.
    pub(crate) fn update(&mut self, msg: Msg) -> Task<Msg> { self.atualizar(msg) }

    /// Lê o texto da página atual só quando o painel "Texto da página" está aberto.
    fn atualizar_texto(&mut self) {
        let quer = self.painel == Some(Painel::Texto) || (self.leitura && self.leitura_corrida);
        if !quer || self.texto_da_pagina.0 == self.pagina { return; }
        let Some(a) = &self.aberto else { return };
        let texto = match a.pdf.texto_pagina(self.pagina) {
            Ok(t) if t.trim().is_empty() => tr("Esta página não tem texto: pode ser imagem ou texto em curvas.").into(),
            Ok(t) => t,
            Err(e) => e,
        };
        self.texto_da_pagina = (self.pagina, texto);
    }

    fn update_interno(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::NovoDaArea => {
                let novo = self.update(Msg::NovoA4);
                if self.aberto.is_none() { return novo; }
                return Task::batch([novo, self.update(Msg::Ins(inserir::Ins::Colar))]);
            }
            Msg::NovoA4 => {
                self.menu = false;
                match featherpdf_io::criar_a4().and_then(|pdf| Ok((Visualizador::novo(pdf.serializar()?)?, pdf))) {
                    Ok((vis, pdf)) => {
                        let t = self.nova_aba(pdf, vis);
                        self.em_branco = self.id_aberto();
                        self.status = tr("PDF A4 em branco.").into();
                        return t;
                    }
                    Err(e) => self.status = e,
                }
            }
            Msg::Abrir => {
                self.menu = false;
                return Task::perform(async {
                    rfd::AsyncFileDialog::new().add_filter("PDF", &["pdf", "PDF"]).add_filter(tr("Imagem (vira PDF)"), &juntar::EXTENSOES_PAGINAS).add_filter(tr("Texto (vira PDF)"), &["txt", "TXT"]).add_filter(tr("Todos os arquivos"), &["*"]).pick_files().await
                        .map(|hs| hs.iter().map(|h| h.path().to_path_buf()).collect())
                }, Msg::CaminhoEscolhido);
            }
            Msg::CaminhoEscolhido(Some(caminhos)) => return Task::batch(caminhos.into_iter().map(|c| Self::abrir_caminho(c, None))),
            Msg::DeOutraInstancia(caminho) => return Task::batch([self.update_interno(Msg::AbrirCaminho(caminho)), Task::window(WindowCmd::Focus)]),
            Msg::AbrirCaminho(caminho) => {
                self.status = trf!("Abrindo {}…", caminho.display());
                return Self::abrir_caminho(caminho, None);
            }
            Msg::CaminhoEscolhido(None) => self.depois_de_abrir = None,
            // Cancelou o "Salvar como" do fechar: a aba fica aberta e o próximo Ctrl+S não a fecha.
            Msg::DestinoEscolhido(_, None) => self.fechar_depois_de_salvar = None,
            Msg::Aberto(Ok((pdf, vis))) => {
                // Uma cópia de recuperação (sem origem) que chega no meio não conta como a da fila.
                let seguinte = match pdf.origem().map(PathBuf::from) { Some(c) => self.reabriu(Some(&c)), None => Task::none() };
                let entrar = self.entrar(pdf, vis);
                return match self.depois_de_abrir.take() { Some(m) => Task::batch([entrar, self.update_interno(m), seguinte]), None => Task::batch([entrar, seguinte]) };
            }
            Msg::Aberto(Err(e)) => {
                self.depois_de_abrir = None;
                self.status = e;
                // Com a senha da fila na tela, o erro é de outro arquivo: a fila continua esperando.
                if self.pedido_senha.as_ref().is_some_and(|p| self.reabrir_esperando.as_ref() == Some(&p.caminho)) { return Task::none(); }
                return self.reabriu(None);
            }
            Msg::Recuperar => {
                // Uma gravação por vez: duas escreveriam no mesmo .tmp (disco lento, PDF enorme).
                if self.recuperando { return Task::none(); }
                // Nada mudou desde a última cópia: clonar, serializar e gravar tudo de novo a cada minuto era à toa.
                let estado = (self.scripts.rodada, self.alterados().map(|(id, _)| id).collect::<Vec<_>>());
                if self.copiado.as_ref() == Some(&estado) { return Task::none(); }
                let docs: Vec<(u64, DocumentoPdf)> = self.alterados().map(|(id, p)| (id, p.clone())).collect();
                self.recuperando = true;
                return Task::perform(async move { tokio::task::spawn_blocking(move || recuperacao::gravar(docs)).await.unwrap_or(false) }, move |ok| Msg::RecuperacaoGravada(ok.then(|| estado.clone())));
            }
            Msg::GuardarAbas => {
                let (abas, ativa) = self.lista_de_abas();
                let texto = configuracoes::texto_abas(&abas, ativa.as_deref());
                if texto != self.abas_gravadas {
                    configuracoes::guardar_abas(&abas, ativa.as_deref());
                    self.abas_gravadas = texto;
                }
            }
            Msg::RecuperacaoGravada(estado) => {
                self.recuperando = false;
                let alterados: Vec<u64> = self.alterados().map(|(id, _)| id).collect();
                // Salvo ou fechado no meio: a cópia sai (abaixo) e não conta como feita.
                self.copiado = estado.filter(|(_, ids)| *ids == alterados);
                recuperacao::podar(&alterados);
            }
            Msg::Salvar => { self.menu = false; return self.salvar(false); }
            Msg::SalvarComo => { self.menu = false; return self.escolher_destino(); }
            Msg::VistaPronta(id, vez, tamanhos, r) => {
                if vez != self.vez_da_vista { return Task::none(); }
                let Some(a) = self.aberto.as_mut().filter(|a| a.id == id) else { return Task::none() };
                if let Err(e) = r { self.status = e; return Task::none(); }
                // Os tamanhos do documento são uma conta aproximada; valem os do desenhador.
                if !tamanhos.is_empty() && tamanhos != a.tamanhos {
                    a.tamanhos = tamanhos;
                    self.pagina = self.pagina.min(a.tamanhos.len() as u32).max(1);
                    return self.invalidar();
                }
            }
            Msg::Medir(m) => return self.update_medir(m),
            Msg::Prot(m) => return self.update_protecao(m),
            Msg::Assin(m) => return self.update_assinatura(m),
            Msg::Rub(m) => return self.update_rubrica(m),
            Msg::Tarja(m) => return self.update_tarja(m),
            Msg::EditadoFora(quando, _) if Some(quando) != self.id_aberto().map(|id| (id, self.scripts.rodada)) =>
                self.status = tr("O documento mudou enquanto a alteração era feita: nada foi aplicado. Tente de novo.").into(),
            Msg::EditadoFora(_, Err(e)) => self.status = e,
            Msg::EditadoFora(_, Ok((novo, aviso))) => {
                let tarefa = self.editar(move |pdf| { *pdf = *novo; Ok(aviso) });
                self.ler_navegacao();
                return tarefa;
            }
            Msg::Com(m) => return self.update_comentar(m),
            Msg::Form(m) => return self.update_formulario(m),
            Msg::Marca(m) => return self.update_marcas(m),
            Msg::Rev(m) => return self.update_revisao(m),
            Msg::Juntar(m) => return self.update_juntar(m),
            Msg::Sanitizar(m) => return self.update_sanitizar(m),
            Msg::Imagem(m) => return self.update_imagem(m),
            Msg::Cam(m) => return self.update_camadas(m),
            Msg::FormDados(m) => return self.update_form_dados(m),
            Msg::Ocr(m) => return self.update_ocr(m),
            Msg::Ctx(m) => return self.update_contexto(m),
            Msg::Senha(m) => {
                // PDF com senha na fila: ela espera a janela da senha (só cabe um pedido por vez). Abriu, o Aberto
                // segue a fila; senha errada pergunta de novo; Cancelar pula o arquivo.
                let cancelou = match &m { desbloquear::Sb::Fechar => self.pedido_senha.as_ref().map(|p| p.caminho.clone()), _ => None };
                let tarefa = self.update_desbloquear(m);
                return match cancelou { Some(c) => Task::batch([tarefa, self.reabriu(Some(&c))]), None => tarefa };
            }
            Msg::Prop(m) => return self.update_propriedades(m),
            Msg::Preflight(m) => return self.update_preflight(m),
            Msg::Copia(m) => return self.update_copias(m),
            Msg::Regras(m) => return self.update_regras(m),
            Msg::Versoes(m) => return self.update_versoes(m),
            Msg::Reconhecer(m) => return self.update_reconhecer(m),
            Msg::Fluxos(m) => return self.update_fluxos(m),
            Msg::Scripts(m) => return self.update_scripts(m),
            Msg::Equacao(m) => return self.update_equacao(m),
            Msg::Tabelas(m) => return self.update_tabelas_vivas(m),
            Msg::Comparar(m) => return self.update_comparar(m),
            Msg::Regiao(m) => return self.update_regiao(m),
            Msg::Achatar => return self.editar(|pdf| match pdf.achatar_anotacoes(true)? {
                0 => Err(tr("Não há comentários nem campos com aparência para achatar.").into()),
                n => Ok(trf!("{n} comentário(s) e campo(s) fundidos na página; não se editam mais. Ctrl+Z desfaz.")),
            }),
            Msg::Selecao(m) => return self.update_selecao(m),
            Msg::Imp(m) => return self.update_imprimir(m),
            Msg::ParaFeatherDocs => return self.para_featherdocs().map(|r| Msg::Status(r.unwrap_or_else(|e| e))),
            // O documento da frente mudou enquanto o diálogo estava aberto: não grava o documento errado.
            Msg::DestinoEscolhido(id, Some(_)) if Some(id) != self.id_aberto() => self.status = tr("O documento mudou: nada foi salvo. Salve de novo.").into(),
            // Por cima de um arquivo aberto noutra aba: o Ctrl+S daquela aba apagaria o que se grava aqui.
            Msg::DestinoEscolhido(_, Some(destino)) if self.aba_do_arquivo(&destino).is_some_and(|i| i != self.ativa) => {
                self.fechar_depois_de_salvar = None;
                self.status = tr("Esse arquivo está aberto em outra aba: feche-a ou salve com outro nome.").into();
            }
            // "Salvar como" escolhido: em segundo plano, a não ser antes de fechar a aba.
            // Por cima do próprio original confere a assinatura, como o Ctrl+S.
            Msg::DestinoEscolhido(id, Some(destino)) if !self.salvar_ja && self.fechar_depois_de_salvar != Some(id) => {
                let conferir = self.aberto.as_ref().and_then(|a| a.pdf.origem()) == Some(destino.as_path());
                return self.gravar_em_segundo_plano(destino, conferir);
            }
            Msg::DestinoEscolhido(_, Some(destino)) => if let Some(a) = &mut self.aberto {
                if a.pdf.origem() == Some(destino.as_path()) {
                    if let Err((_, m)) = original_sem_assinatura(&destino) {
                        self.fechar_depois_de_salvar = None;
                        self.status = m;
                        return Task::none();
                    }
                }
                let assinado = a.pdf.modificado() && assinar::tem_assinatura(&a.pdf);
                self.status = match featherpdf_io::salvar_como(&mut a.pdf, &destino) {
                    Ok(()) => {
                        if let Some(t) = data_do_arquivo(&destino) { self.datas.insert(a.id, t); }
                        // O arquivo salvo reabre girado como a aba está.
                        self.recentes.registrar(&destino, a.pdf.total_paginas());
                        self.recentes.lembrar_giro(&destino, a.giro_vista);
                        if self.fechar_depois_de_salvar.take() == Some(a.id) {
                            let i = self.ativa;
                            return self.fechar_aba(i);
                        }
                        if assinado { trf!("Salvo em {}. As assinaturas que o PDF tinha não valem nesta versão alterada.", destino.display()) }
                        else { trf!("Salvo em {}", destino.display()) }
                    }
                    Err(e) => { self.fechar_depois_de_salvar = None; e }
                };
            },
            Msg::Salvo(id, destino, assinado, r) => {
                self.salvando = None;
                let total = self.documento_mut(id).map_or(0, |p| p.total_paginas());
                match r {
                    Ok(()) => {
                        if let Some(p) = self.documento_mut(id) { p.gravado_em(destino.clone()); }
                        if let Some(t) = data_do_arquivo(&destino) { self.datas.insert(id, t); }
                        // A cópia sai: alterado de novo, precisa de outra mesmo sem edição nova (um Salvar como que falhe).
                        self.copiado = None;
                        // Editado durante a gravação: a cópia fica até o próximo tique trazer a nova.
                        if !self.documento_mut(id).is_some_and(|p| p.modificado()) { recuperacao::apagar(id); }
                        if !self.algum_alterado_alem(None) { recuperacao::apagar_recolhidas(); }
                        self.recentes.registrar(&destino, total);
                        let giro = self.aberto.as_ref().filter(|a| a.id == id).map(|a| a.giro_vista)
                            .or_else(|| self.guias.iter().flatten().find(|g| g.aberto.id == id).map(|g| g.aberto.giro_vista));
                        if let Some(g) = giro { self.recentes.lembrar_giro(&destino, g); }
                        self.status = if assinado { trf!("Salvo em {}. As assinaturas que o PDF tinha não valem nesta versão alterada.", destino.display()) }
                            else { trf!("Salvo em {}", destino.display()) };
                    }
                    Err((pedir_outro, e)) => {
                        // Não gravou: o documento volta a ter alterações por salvar.
                        if let Some(p) = self.documento_mut(id) { p.marcar_modificado(); }
                        self.status = e;
                        if pedir_outro && self.id_aberto() == Some(id) { return self.escolher_destino(); }
                    }
                }
            }
            Msg::IrInicio => return self.fechar_aba(self.ativa),
            Msg::AbrirPasta => match self.aberto.as_ref().and_then(|a| a.pdf.origem()).and_then(|c| c.parent()) {
                Some(pasta) => if let Err(e) = exportar::abrir_no_sistema(pasta) { self.status = trf!("Não consegui abrir {}: {e}", pasta.display()) },
                None => self.status = tr("O documento ainda não foi salvo num arquivo.").into(),
            },
            Msg::ReabrirFechada => {
                // Arquivo apagado ou movido depois de fechar: pula para o anterior.
                match std::iter::from_fn(|| self.fechadas.pop()).find(|c| c.is_file()) {
                    Some(c) => return self.update_interno(Msg::AbrirCaminho(c)),
                    None => self.status = tr("Nenhuma aba fechada para reabrir.").into(),
                }
            }
            Msg::Guia(i) => return self.ir_para_aba(i),
            Msg::FecharGuia(i) => return self.fechar_aba(i),
            Msg::ProximaGuia => return self.ir_para_aba((self.ativa + 1) % self.guias.len()),
            Msg::Soltou(caminho) => {
                let pdf = caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) || juntar::vira_pdf(&caminho);
                if self.aba == Aba::Paginas && self.aberto.is_some() && pdf {
                    let depois = self.alvo().last().copied().unwrap_or(self.total_paginas());
                    return self.juntar(vec![caminho], depois + 1);
                }
                return self.update_interno(Msg::AbrirCaminho(caminho));
            }
            Msg::Pag(m) => return self.update_paginas(m),
            Msg::Nav(m) => return self.update_nav(m),
            Msg::Exp(m) => return self.update_exportar(m),
            Msg::Obj(m) => return self.update_objetos(m),
            Msg::Ins(m) => return self.update_ins(m),
            Msg::Busca(m) => return self.update_busca(m),
            Msg::Desfazer => return self.voltar(true),
            Msg::Refazer => return self.voltar(false),
            Msg::Modificadores(m) => self.modificadores = m,
            // Um "clique" da roda = 10%.
            Msg::Roda(passos) => if self.aba != Aba::Paginas {
                return self.zoom_no_ponteiro(1.1f32.powf(passos));
            },
            Msg::RodaPagina(dy) => {
                // Página maior que a tela: a roda rola dentro dela e só troca de página na beira (fim desce, topo sobe).
                // A conta parte do alvo da rolagem suave: girar rápido soma os cliques em vez de perder os do meio.
                let (topo, _, h) = self.viewport.unwrap_or((0.0, 0.0, self.tamanho_mesa.get().height));
                let topo = self.rolagem_suave.unwrap_or(topo);
                let fim = (self.linhas_alturas() + VAO_PAGINAS - h).max(0.0);
                if if dy < 0.0 { topo < fim - 0.5 } else { topo > 0.5 } {
                    self.roda_somada = 0.0;
                    self.rolagem_suave = Some((topo - dy).clamp(0.0, fim));
                    return Task::none();
                }
                // Troca de sentido zera a soma; um passo (~um clique da roda) troca uma página.
                if dy * self.roda_somada < 0.0 { self.roda_somada = 0.0; }
                self.roda_somada += dy;
                if self.roda_somada.abs() >= PASSO_RODA {
                    let subir = self.roda_somada > 0.0;
                    let p = if subir { self.pagina.saturating_sub(1) } else { self.pagina + 1 };
                    self.roda_somada = 0.0;
                    let ir = self.update_interno(Msg::IrPagina(p));
                    // Subindo, a página de antes aparece pelo fim (continua a leitura de baixo para cima).
                    if subir && self.pagina == p { return Task::batch([ir, self.rolar_mesa(Point::new(self.rolagem_x, f32::INFINITY))]); }
                    return ir;
                }
            }
            Msg::BuscaRecentes(t) => self.busca_recentes = t,
            Msg::InicioMais => self.inicio_mais = !self.inicio_mais,
            Msg::AbrirSalvo(pasta) => if let Some((_, alvo)) = &self.salvo {
                let alvo = if pasta && !alvo.is_dir() { alvo.parent().map(PathBuf::from).unwrap_or_else(|| alvo.clone()) } else { alvo.clone() };
                if let Err(e) = exportar::abrir_no_sistema(&alvo) { self.status = trf!("Não consegui abrir {}: {e}", alvo.display()); }
            },
            Msg::FecharSalvo => self.salvo = None,
            Msg::Capa(caminho, quando, r) => {
                let img = r.ok().and_then(|r| Image::from_rgba(r.largura, r.altura, r.rgba));
                self.capas.insert(caminho, (quando, img));
            }
            Msg::AbrirDoComeco(caminho) => {
                self.recentes.lembrar(&caminho, 1);
                return self.update_interno(Msg::AbrirCaminho(caminho));
            }

            Msg::ZoomQuadro => return self.quadro_de_zoom(),
            Msg::FecharResposta(r) => return self.responder_fechar(r),
            Msg::AbrirPara(m) => { self.depois_de_abrir = Some(*m); return self.update_interno(Msg::Abrir); }
            Msg::Fundo(g, pagina, r) => if g == self.geracao_fundos {
                match r.ok().and_then(|r| Image::from_rgba(r.largura, r.altura, r.rgba)) {
                    Some(img) => { self.fundos.insert(pagina, img); }
                    None => { self.fundos_pedidos.remove(&pagina); }
                }
            },
            Msg::ZoomParou(g) => if g == self.geracao { self.zoom_esperando = false; return self.pedir_visiveis() },
            Msg::Desenhada { geracao, pagina, escala, trecho, resultado } => {
                if geracao != self.geracao { return Task::none(); }
                self.pedidas.remove(&pagina);
                if let Some(t) = self.inicio_render.remove(&pagina) {
                    self.monitor.desenhou(pagina, t.elapsed().as_millis());
                }
                match resultado.and_then(|r| {
                    let (l, a) = (r.largura, r.altura);
                    Image::from_rgba(l, a, r.rgba).map(|i| (i, l, a)).ok_or_else(|| tr("imagem inválida").to_string())
                }) {
                    Ok((imagem, largura, altura)) => {
                        self.desenhadas.insert(pagina, Desenho { imagem, largura, altura, geracao, escala, trecho });
                        alocador::devolver();
                        // A tela pode ter rolado enquanto o trecho era desenhado.
                        if trecho.is_some() { return self.pedir_visiveis(); }
                    }
                    // Sem pedir de novo: o mesmo pedido falharia de novo, sem fim.
                    Err(e) => self.status = trf!("Página {pagina}: {e}"),
                }
            }
            Msg::Rolou(vp) => {
                let mudou = self.viewport.is_none_or(|v| (v.1, v.2) != (vp.bounds.width, vp.bounds.height));
                self.viewport = Some((vp.offset.y, vp.bounds.width, vp.bounds.height));
                if mudou && self.apresentacao.is_some() {
                    let p = self.pagina;
                    return Task::batch([self.update_interno(Msg::AjustarPagina), self.update_interno(Msg::IrPagina(p))]);
                }
                self.rolagem_x = vp.offset.x;
                let antes = self.pagina;
                self.pagina = self.pagina_no_meio();
                if self.pagina != antes { self.voz.parar(); }
                self.soltar_longe();
                // No meio do zoom, desenho novo chegaria num zoom que já passou e trocaria a imagem esticada.
                if self.zoom_animado.is_some() || self.zoom_esperando { return Task::none(); }
                return Task::batch([self.pedir_visiveis(), self.pedir_miniaturas()]);
            }
            Msg::IrPagina(p) => if (1..=self.total_paginas()).contains(&p) {
                // A voz lia a página de antes.
                if p != self.pagina { self.voz.parar(); }
                // Salto (não a página vizinha): guarda de onde saiu para o Alt+←.
                if let Some(a) = self.aberto.as_mut().filter(|_| p.abs_diff(self.pagina) > 1) {
                    if a.voltar.len() >= 50 { a.voltar.remove(0); }
                    a.voltar.push(self.pagina);
                    a.avancar.clear();
                }
                self.pagina = p;
                self.campo_pagina = None;
                if self.leitura && self.leitura_corrida { return Task::scroll_to(ID_CORRIDO, Point::new(0.0, 0.0)); }
                return self.rolar_para(p);
            },
            Msg::Voltar(frente) => {
                let (total, atual) = (self.total_paginas(), self.pagina);
                let Some(a) = self.aberto.as_mut() else { return Task::none() };
                // Fora da aba durante o IrPagina: ir e voltar não contam como salto novo.
                let (mut voltar, mut avancar) = (std::mem::take(&mut a.voltar), std::mem::take(&mut a.avancar));
                let (de, para) = if frente { (&mut avancar, &mut voltar) } else { (&mut voltar, &mut avancar) };
                // Página que sumiu (excluída depois do salto) fica de fora.
                let alvo = std::iter::from_fn(|| de.pop()).find(|&p| p <= total);
                if alvo.is_some() { para.push(atual); }
                let tarefa = match alvo {
                    Some(p) => self.update_interno(Msg::IrPagina(p)),
                    None => {
                        self.status = tr(if frente { "Nenhum salto para refazer." } else { "Nenhum salto para voltar." }).into();
                        Task::none()
                    }
                };
                if let Some(a) = self.aberto.as_mut() { (a.voltar, a.avancar) = (voltar, avancar); }
                return tarefa;
            }
            Msg::Anterior => return self.update_interno(Msg::IrPagina(self.pagina.saturating_sub(1))),
            Msg::Proxima => return self.update_interno(Msg::IrPagina(self.pagina + 1)),
            // Número da página ou o nome dela na numeração lógica ("iv", "A-3").
            Msg::CampoPagina(t) => self.campo_pagina = Some(t.chars().filter(|c| !c.is_control()).take(24).collect()),
            Msg::ConfirmarPagina => {
                let t = self.campo_pagina.take().unwrap_or_default();
                let t = t.trim();
                // Número é a página física (a que o campo mostra); outro texto é o rótulo, sem diferenciar maiúsculas.
                let p = if t.is_empty() { self.pagina }
                    else if let Ok(n) = t.parse::<u32>() { n }
                    else {
                        let rotulos = self.aberto.as_ref().map(|a| a.pdf.rotulos_paginas()).unwrap_or_default();
                        let busca = t.to_lowercase();
                        match rotulos.iter().position(|r| r.trim().to_lowercase() == busca) {
                            Some(i) => i as u32 + 1,
                            None => { self.status = trf!("Nenhuma página se chama “{t}”."); return Task::none(); }
                        }
                    };
                return self.update_interno(Msg::IrPagina(p.clamp(1, self.total_paginas().max(1))));
            }
            Msg::CampoZoom(t) => self.campo_zoom = Some(t.chars().filter(char::is_ascii_digit).take(4).collect()),
            Msg::ConfirmarZoom => {
                let z = self.campo_zoom.take().and_then(|t| t.parse::<f32>().ok()).map_or(self.zoom, |p| p / 100.0);
                return self.mudar_zoom(z);
            }
            Msg::ZoomMais => return self.mudar_zoom((self.zoom * 1.25 * 20.0).round() / 20.0),
            Msg::ZoomMenos => return self.mudar_zoom((self.zoom / 1.25 * 20.0).round() / 20.0),
            Msg::Zoom(z) => return self.mudar_zoom(z),
            Msg::AjustarLargura => {
                let largura_pagina = self.aberto.as_ref()
                    .and_then(|a| a.tamanho_visto(self.pagina)).map_or(595.0, |t| t.0);
                let visivel = self.viewport.map_or(800.0, |v| v.1);
                let por_linha = if matches!(self.disposicao, Disposicao::DuasPaginas | Disposicao::DuasComCapa) { 2.0 } else { 1.0 };
                return self.mudar_zoom((visivel - 3.0 * VAO_PAGINAS - 12.0) / (largura_pagina * por_linha));
            }
            Msg::AjustarPagina => {
                let (l, a) = self.aberto.as_ref().and_then(|x| x.tamanho_visto(self.pagina)).unwrap_or((595.0, 842.0));
                let (_, largura, altura) = self.viewport.unwrap_or((0.0, 800.0, 600.0));
                let por_linha = if matches!(self.disposicao, Disposicao::DuasPaginas | Disposicao::DuasComCapa) { 2.0 } else { 1.0 };
                let zoom = ((largura - 3.0 * VAO_PAGINAS) / (l * por_linha)).min((altura - 2.0 * VAO_PAGINAS) / a);
                return self.mudar_zoom(zoom);
            }
            Msg::AjustarAltura => {
                let a = self.aberto.as_ref().and_then(|x| x.tamanho_visto(self.pagina)).map_or(842.0, |t| t.1);
                let (_, _, altura) = self.viewport.unwrap_or((0.0, 800.0, 600.0));
                return self.mudar_zoom((altura - 2.0 * VAO_PAGINAS) / a);
            }
            Msg::Disposicao(d) => {
                self.disposicao = d;
                // A mesa muda de altura: fica na página em que estava (saindo de página a página, a rolagem estava no topo).
                let tarefa = self.invalidar();
                return Task::batch([tarefa, self.rolar_para(self.pagina)]);
            }
            Msg::GirarVista(graus) => {
                let Some(a) = &mut self.aberto else { return Task::none() };
                a.giro_vista = (a.giro_vista + graus).rem_euclid(360);
                if let Some(c) = a.pdf.origem() { self.recentes.lembrar_giro(c, a.giro_vista); }
                // As caixas lidas (texto, busca, objetos) guardam o giro de antes.
                self.objetos.clear();
                self.selecao_texto = None;
                self.status = match a.giro_vista { 0 => tr("Vista em pé, como no arquivo.").into(), g => trf!("Vista girada {g}° (só na tela; o arquivo não muda).") };
                return Task::batch([self.invalidar(), self.rolar_para(self.pagina)]);
            }
            Msg::GirarEsquerda | Msg::GirarDireita | Msg::Girar(_) => {
                let graus = match msg { Msg::GirarDireita => 90, Msg::GirarEsquerda => -90, Msg::Girar(g) => g, _ => 0 };
                let alvo = self.alvo();
                return self.editar(|pdf| {
                    pdf.girar_paginas(&alvo, graus)?;
                    Ok(trf!("{} página(s) girada(s). Ctrl+Z desfaz.", alvo.len()))
                });
            }
            Msg::Excluir => {
                let alvo = self.alvo();
                if alvo.len() >= self.total_paginas() as usize {
                    self.status = tr("O PDF precisa de ao menos uma página.").into();
                    return Task::none();
                }
                let tarefa = self.editar(|pdf| {
                    pdf.excluir_paginas(&alvo)?;
                    Ok(trf!("{} página(s) excluída(s). Ctrl+Z desfaz.", alvo.len()))
                });
                let primeira = alvo[0].min(self.total_paginas()).max(1);
                self.org.selecao = std::collections::BTreeSet::from([primeira]);
                self.pagina = primeira;
                return tarefa;
            }
            Msg::ExcluirOutras => {
                let p = self.pagina;
                let outras: Vec<u32> = (1..=self.total_paginas()).filter(|&q| q != p).collect();
                if outras.is_empty() { return Task::none(); }
                let tarefa = self.editar(move |pdf| pdf.excluir_paginas(&outras).map(|_| trf!("Só a página {p} ficou. Ctrl+Z desfaz.")));
                self.org.selecao = std::collections::BTreeSet::from([1]);
                self.pagina = 1;
                return tarefa;
            }

            Msg::MudarAba(aba) => {
                self.aba = aba;
                self.menu = false;
                self.grupo_aberto = None;
                self.faixa_aberta = true;
                if aba == Aba::Paginas {
                    if self.org.selecao.is_empty() { self.org.selecao.insert(self.pagina); }
                    return self.pedir_miniaturas();
                }
                // Saindo da aba Páginas, as miniaturas dela saem da memória (sem o painel aberto).
                let soltar = self.pedir_miniaturas();
                return Task::batch([soltar, self.rolar_para(self.pagina)]);
            }
            Msg::AlternarFaixa => { self.faixa_aberta = !self.faixa_aberta; self.config.faixa = self.faixa_aberta; self.config.gravar(); }
            // A fala terminou sozinha na página que lia: vai para a próxima e continua (troca manual de página cala).
            Msg::VozTique => if !self.voz.falando() {
                let Some(p) = self.voz_pagina.take() else { return Task::none() };
                if p != self.pagina || p >= self.total_paginas() { return Task::none(); }
                let ir = self.update(Msg::IrPagina(p + 1));
                return Task::batch([ir, self.update(Msg::Voz(true))]);
            },
            Msg::Voz(falar) => {
                self.voz_pagina = None;
                if !falar { self.voz.parar(); return Task::none(); }
                let Some(a) = &self.aberto else { return Task::none() };
                // Em parágrafos: com as quebras de linha do PDF a voz parava no fim de cada linha.
                let texto = tela::texto_corrido(&a.pdf.texto_pagina(self.pagina).unwrap_or_default());
                match self.voz.falar(&texto, crate::idioma::atual()) {
                    Ok(()) => { self.voz_pagina = Some(self.pagina); self.status = trf!("Lendo a página {} em voz alta.", self.pagina) }
                    Err(e) => self.status = e,
                }
            }
            Msg::Leitura => {
                self.leitura = !self.leitura;
                self.campo_pagina = None;
                if !self.leitura { self.voz.parar(); self.voz_pagina = None; }
                // Saindo do texto corrido: a mesa vai para a página que estava sendo lida.
                if !self.leitura && self.leitura_corrida { return self.rolar_para(self.pagina); }
            }
            // De volta à página: a mesa ainda está onde estava antes do texto corrido; vai para a página lida.
            Msg::LeituraCorrida => {
                self.leitura_corrida = !self.leitura_corrida;
                self.texto_da_pagina.0 = 0;
                if !self.leitura_corrida { return self.rolar_para(self.pagina); }
            }
            Msg::RolagemAuto => {
                if self.rolagem_auto.take().is_some() { self.status = tr("Rolagem automática desligada.").into(); }
                // shortcut: o texto corrido não acompanha a posição da rolagem; rola na mão (roda, PageDown troca de página).
                else if self.leitura && self.leitura_corrida { self.status = tr("A rolagem automática é só na vista de página.").into(); }
                else if self.aberto.is_some() {
                    self.rolagem_auto = Some((ROLAGEM_PADRAO, Instant::now()));
                    self.status = tr("Rolagem automática: ↑ e ↓ mudam a velocidade, Esc para.").into();
                }
            }
            Msg::RolagemVelocidade(d) => if let Some((v, _)) = &mut self.rolagem_auto {
                *v = (*v + d).clamp(ROLAGEM_MIN, ROLAGEM_MAX);
                self.status = trf!("Rolagem automática: {:.0} px/s.", *v);
            },
            Msg::RodaQuadro => {
                let (Some(alvo), Some((topo, _, h))) = (self.rolagem_suave, self.viewport) else { self.rolagem_suave = None; return Task::none() };
                if self.disposicao != Disposicao::PaginaAPagina { self.rolagem_suave = None; return Task::none(); }
                let alvo = alvo.clamp(0.0, (self.linhas_alturas() + VAO_PAGINAS - h).max(0.0));
                // Um terço do que falta por quadro: um clique da roda assenta em ~100 ms.
                let falta = alvo - topo;
                let y = if falta.abs() < 1.0 { self.rolagem_suave = None; alvo } else { topo + falta / 3.0 };
                return self.rolar_mesa(Point::new(self.rolagem_x, y));
            }
            Msg::RolagemQuadro => {
                let (Some((v, antes)), Some((topo, _, altura))) = (self.rolagem_auto, self.viewport) else { return Task::none() };
                let agora = Instant::now();
                // Teto no passo: depois de a janela ficar parada (arrastada, minimizada) não dá um salto.
                let passo = v * agora.duration_since(antes).as_secs_f32().min(0.1);
                self.rolagem_auto = Some((v, agora));
                let fim = self.posicoes().last().map_or(0.0, |(_, r)| r.y + r.height) - altura;
                if topo >= fim - 0.5 {
                    self.rolagem_auto = None;
                    self.status = tr("Rolagem automática: fim do documento.").into();
                    return Task::none();
                }
                return Task::scroll_to(ID_MESA, Point::new(self.rolagem_x, (topo + passo).min(fim)));
            }
            Msg::Apresentar => {
                if self.aberto.is_none() { return Task::none(); }
                // shortcut: alterna a tela cheia; quem já estava em F11 sai dela ao começar.
                let tela = Task::window(WindowCmd::ToggleFullscreen);
                self.campo_pagina = None;
                return match self.apresentacao.take() {
                    Some((zoom, disposicao)) => {
                        self.leitura = false;
                        self.disposicao = disposicao;
                        Task::batch([tela, self.mudar_zoom(zoom)])
                    }
                    None => {
                        self.apresentacao = Some((self.zoom, self.disposicao));
                        self.leitura = true;
                        self.disposicao = Disposicao::UmaPagina;
                        // O encaixe na tela vem no Rolou, quando a janela já cresceu.
                        tela
                    }
                };
            }
            Msg::AlternarFerramentas => { self.ferramentas_abertas = !self.ferramentas_abertas; self.config.ferramentas = self.ferramentas_abertas; self.config.gravar(); }
            Msg::FiltroFerramentas(t) => { self.filtro_ferramentas = t; self.ferramentas_abertas = true; }
            Msg::BuscaComandos(t) => self.busca_comandos = t,
            Msg::Focar(id) => return Task::focus(id),
            Msg::Pesquisar => self.foco_pesquisa += 1,
            Msg::CopiarTexto => {
                self.status = trf!("Texto da página {} copiado.", self.texto_da_pagina.0);
                return Task::write_clipboard(self.texto_da_pagina.1.clone());
            }
            Msg::LarguraPainel(Some(x)) => {
                // O painel encosta no trilho: a largura é o que sobra à direita do cursor.
                let (jl, _) = inserir::janela();
                if self.arrastando_painel && jl > 0.0 { self.largura_painel = (jl - 74.0 - x).clamp(240.0, (jl * 0.6).max(240.0)); }
                self.arrastando_painel = true;
            }
            Msg::LarguraPainel(None) => self.arrastando_painel = false,
            Msg::AlternarPainel(p) => {
                self.painel = if self.painel == Some(p) { None } else { Some(p) };
                if matches!(self.painel, Some(Painel::Marcadores | Painel::Anexos)) { self.ler_navegacao(); }
                // Abrindo, pede as miniaturas; fechando (fora da aba Páginas), solta.
                return self.pedir_miniaturas();
            }
            Msg::Ferramenta(f) => {
                let concluir = self.concluir_medida();
                self.ferramenta = f;
                self.ins.texto = None;
                self.mao = None;
                if f == Ferramenta::Editar { return Task::batch([concluir, self.pedir_visiveis()]); }
                self.escolhidos = None;
                self.edicao = None;
                return concluir;
            }
            Msg::Menu => { self.menu = !self.menu; self.suspenso = None; }
            Msg::GrupoAbrir(i) => { self.grupo_aberto = i; self.suspenso = None; }
            Msg::DoGrupo(m) => {
                if !encaixe::fica_aberto(&m) { self.grupo_aberto = None; }
                return self.update_interno(*m);
            }
            Msg::DoSuspenso(m) => { self.suspenso = None; self.grupo_aberto = None; return self.update_interno(*m); }
            Msg::Comando(m) => { self.busca_comandos.clear(); return self.update_interno(*m); }
            Msg::Suspenso(qual) => self.suspenso = match qual {
                Some(q) if self.suspenso.map(|s| s.0) != Some(q) => {
                    let (x, y) = inserir::ponteiro();
                    Some((q, Point::new(x - 40.0, y + 16.0)))
                }
                _ => None,
            },
            Msg::Escape => { self.menu = false; self.suspenso = None; self.grupo_aberto = None; self.mao = None; }
            Msg::Status(t) => if !t.is_empty() { self.status = t },
            Msg::MaoApertou => if self.ferramenta == Ferramenta::Mao { self.mao = Some((None, Point::new(self.rolagem_x, self.viewport.map_or(0.0, |v| v.0)))) },
            Msg::MaoMoveu(p) => match &mut self.mao {
                Some((inicio @ None, _)) => *inicio = Some(p),
                Some((Some(inicio), rolagem)) => {
                    let alvo = Point::new((rolagem.x - (p.x - inicio.x)).max(0.0), (rolagem.y - (p.y - inicio.y)).max(0.0));
                    return Task::scroll_to(ID_MESA, alvo);
                }
                None => {}
            },
            Msg::MaoSoltou => self.mao = None,
            Msg::AbrirAjuda => return self.alternar_auxiliar(Auxiliar::Ajuda),
            Msg::AbrirConfiguracoes => return self.alternar_auxiliar(Auxiliar::Configuracoes),
            Msg::AbrirMonitor => {
                self.monitor.amostrar();
                self.monitor.insp.sujo = true;
                return self.alternar_auxiliar(Auxiliar::Monitor);
            }
            Msg::EmbutirFontes => return self.editar(|pdf| {
                let (feitas, faltaram) = featherpdf_io::embutir_fontes_do_sistema(pdf)?;
                if feitas.is_empty() && faltaram.is_empty() { return Err(tr("Todas as fontes já estão no arquivo (ou são de um tipo que não precisa).").into()); }
                let trocas: Vec<String> = feitas.iter().map(|(a, b)| if a.contains(b.split('-').next().unwrap_or(b)) { a.clone() } else { format!("{a} → {b}") }).collect();
                let mut aviso = trf!("{} fonte(s) embutida(s): {}.", feitas.len(), trocas.join(", "));
                if !faltaram.is_empty() { aviso += &trf!(" Sem nenhuma parecida no sistema: {}.", faltaram.join(", ")); }
                Ok(aviso + tr(" Ctrl+Z desfaz."))
            }),
            Msg::LimparCaderno => return self.editar(|pdf| {
                let paginas: Vec<u32> = (1..=pdf.total_paginas()).collect();
                match pdf.limpar_fundo(&paginas, &featherpdf_io::limpar_caderno_jpeg) {
                    0 => Err(tr("Nenhuma foto de página para limpar (só funciona em páginas escaneadas ou fotografadas).").into()),
                    n => Ok(trf!("{n} foto(s) limpas: sem sombra, pauta e quadriculado (Ctrl+Z desfaz).")),
                }
            }),
            Msg::TirarPontinhos => return self.editar_fora(tr("Procurando pontinhos…"), |pdf| {
                let paginas: Vec<u32> = (1..=pdf.total_paginas()).collect();
                match pdf.limpar_fundo(&paginas, &featherpdf_io::tirar_pontinhos_jpeg) {
                    0 => Err(tr("Nenhum pontinho solto para tirar (só funciona em páginas escaneadas).").into()),
                    n => Ok(trf!("Pontinhos soltos tirados de {n} imagem(ns) escaneada(s); ponto final e pingo do i ficam (Ctrl+Z desfaz).")),
                }
            }),
            Msg::EndireitarScan => return self.editar_fora(tr("Medindo a inclinação…"), |pdf| {
                let paginas: Vec<u32> = (1..=pdf.total_paginas()).collect();
                let feitas = pdf.endireitar(&paginas, &featherpdf_io::inclinacao)?;
                if feitas.is_empty() { return Err(tr("Nenhuma página escaneada torta (até 6°) para endireitar.").into()); }
                let lista: Vec<String> = feitas.iter().map(|(p, g)| format!("{p} ({:.1}°)", g)).collect();
                Ok(trf!("Endireitada(s): página {} (Ctrl+Z desfaz).", lista.join(", ")))
            }),
            Msg::ModoEscuro => { self.modo_escuro = !self.modo_escuro; return self.invalidar(); }
            Msg::AlternarTema => {
                let t = if self.tema_escuro { configuracoes::Tema::Claro } else { configuracoes::Tema::Escuro };
                return self.update_config(configuracoes::Cf::Tema(t));
            }
            Msg::Config(m) => return self.update_config(m),
            Msg::SecaoConfig(i) => self.config_secao = i,
            Msg::AjudaEvento(e) => self.ajuda.atualizar(e, ajuda_pdf::modelo()),
            Msg::AbrirOpiniao => return self.abrir_opiniao(),
            Msg::Opiniao(m) => return self.update_opiniao(m),

            Msg::EscalaTela(f) => if (f - self.escala_tela).abs() > 0.01 {
                self.escala_tela = f;
                return self.invalidar();
            },
            Msg::Arrastar(id) => return Task::window_of(id, WindowCmd::Drag),
            Msg::Puxar(d) => return Task::window(WindowCmd::DragResize(d)),
            Msg::PuxarJanela(id, d) => return Task::window_of(id, WindowCmd::DragResize(d)),
            Msg::Minimizar(id) => return Task::window_of(id, WindowCmd::Minimize),
            Msg::Maximizar(id) => return Task::window_of(id, WindowCmd::ToggleMaximize),
            Msg::TelaCheia => return Task::window(WindowCmd::ToggleFullscreen),
            Msg::FecharJanela(id) => {
                if id != WindowId::MAIN {
                    self.janelas.retirar(id);
                    return Task::window_of(id, WindowCmd::Close);
                }
                // Fechar no meio da gravação perderia o que estava sendo salvo.
                if self.salvando.is_some() { self.status = tr("Espere terminar de salvar para fechar.").into(); return Task::none(); }
                let alteradas = (0..self.guias.len()).filter(|&i| self.modificada(i)).count();
                if alteradas > 0 && self.fechar_pendente != Some(usize::MAX) {
                    self.perguntar_fechar = Some(usize::MAX);
                    return Task::none();
                }
                self.lembrar_pagina();
                if !instancia::outra_aberta() {
                    let (abas, ativa) = if self.config.reabrir_abas { self.lista_de_abas() } else { (Vec::new(), None) };
                    configuracoes::guardar_abas(&abas, ativa.as_deref());
                }
                recuperacao::apagar_tudo();
                instancia::parar();
                return Task::window(WindowCmd::Close);
            }
            Msg::Teclado(id, key, mods) => return self.tratar_tecla(id, key, mods),
            Msg::MonitorTick => self.monitor.amostrar(),
            Msg::MonitorEvento(e) => return self.monitor.tela.atualizar(e),
            Msg::Insp(m) => return self.update_inspetor(m),
        }
        Task::none()
    }

    pub(crate) fn alternar_auxiliar(&mut self, tipo: Auxiliar) -> Task<Msg> {
        let tamanho = match tipo {
            Auxiliar::Ajuda => Size::new(970.0, 700.0),
            Auxiliar::Monitor => Size::new(1000.0, 640.0),
            Auxiliar::Configuracoes => Size::new(920.0, 640.0),
            Auxiliar::Converter => Size::new(820.0, 520.0),
            Auxiliar::Ocr => Size::new(1160.0, 740.0),
            Auxiliar::Imprimir => Size::new(940.0, 700.0),
            Auxiliar::Fluxos => Size::new(1280.0, 800.0),
        };
        // Teste com o mouse: `FEATHERPDF_ROTEIRO_OCR=roteiro.txt` (o nome do tipo em maiúsculas) faz o cursor
        // do pelicano andar na janela que abriu.
        let roteiro = std::env::var(format!("FEATHERPDF_ROTEIRO_{}", format!("{tipo:?}").to_uppercase())).ok()
            .and_then(|arq| std::fs::read_to_string(arq).ok()).filter(|_| !self.janelas.aberta(tipo));
        let abrir = self.janelas.alternar(tipo, tamanho, true);
        match (roteiro, self.janelas.id(tipo)) {
            (Some(r), Some(id)) => Task::batch([abrir, Task::window_of(id, WindowCmd::Roteiro(r))]),
            _ => abrir,
        }
    }

    /// O mesmo atalho de painel logo depois de abrir ou fechar um: ignora. No Windows a janela que
    /// ganha o foco com a tecla ainda apertada recebe de novo o aperto (sintético), e segurar
    /// repete; o F12 abria o monitor, o monitor recebia o F12 e fechava, e assim seguia piscando.
    fn painel_cedo(&mut self) -> bool {
        let agora = std::time::Instant::now();
        if self.painel_alternado.is_some_and(|t| agora.duration_since(t) < Duration::from_millis(500)) { return true; }
        self.painel_alternado = Some(agora);
        false
    }

    fn tratar_tecla(&mut self, id: WindowId, key: Key, mods: Modifiers) -> Task<Msg> {
        if let Some(tipo) = self.janelas.tipo(id) {
            if tipo == Auxiliar::Fluxos && matches!(key, Key::Named(NamedKey::Delete)) { return self.update(Msg::Fluxos(fluxos::Fx::TirarEscolhido)); }
            let painel = match tipo {
                Auxiliar::Ajuda => atalhos::PainelGlobal::Ajuda,
                Auxiliar::Monitor => atalhos::PainelGlobal::Monitor,
                Auxiliar::Configuracoes | Auxiliar::Converter | Auxiliar::Ocr | Auxiliar::Imprimir | Auxiliar::Fluxos => atalhos::PainelGlobal::Configuracoes,
            };
            if atalhos::fechar_painel(painel, &key, mods) {
                if self.painel_cedo() { return Task::none(); }
                return self.update(Msg::FecharJanela(id));
            }
            return Task::none();
        }
        if let Some(acao) = atalhos::acao_global(&key, mods) {
            if acao != atalhos::AcaoGlobal::AlternarFaixa && self.painel_cedo() { return Task::none(); }
            return match acao {
                atalhos::AcaoGlobal::Ajuda => self.update(Msg::AbrirAjuda),
                atalhos::AcaoGlobal::Monitor => self.update(Msg::AbrirMonitor),
                atalhos::AcaoGlobal::AlternarFaixa => self.update(Msg::AlternarFaixa),
            };
        }
        // Por cima de tudo: um Delete ou Ctrl+Z não pode mexer no documento de trás.
        if self.opiniao.is_some() {
            return if key == Key::Named(NamedKey::Escape) { self.update(Msg::Opiniao(feather_ui::opiniao::Msg::Fechar)) } else { Task::none() };
        }
        let ctrl = mods.control_key();
        let shift = mods.shift_key();
        let organizando = self.aba == Aba::Paginas && self.aberto.is_some();
        let letra = match key.as_ref() { Key::Character(c) => c.to_lowercase(), _ => String::new() };
        let c = |k: &str| letra == k;
        let n = |k: NamedKey| key == Key::Named(k);
        use NamedKey as N;
        if mods.alt_key() && n(N::ArrowLeft) && self.aberto.is_some() { return self.update(Msg::Voltar(false)); }
        if mods.alt_key() && n(N::ArrowRight) && self.aberto.is_some() { return self.update(Msg::Voltar(true)); }
        if mods.alt_key() && (n(N::ArrowDown) || n(N::ArrowUp)) && self.aberto.is_some() { return self.update(Msg::Rev(revisao::Rv::Vizinho(n(N::ArrowDown)))); }
        if self.rolagem_auto.is_some() {
            if n(N::Escape) { return self.update(Msg::RolagemAuto); }
            if n(N::ArrowDown) { return self.update(Msg::RolagemVelocidade(ROLAGEM_PASSO)); }
            if n(N::ArrowUp) { return self.update(Msg::RolagemVelocidade(-ROLAGEM_PASSO)); }
        }
        if n(N::Escape) {
            return if self.menu || self.suspenso.is_some() || self.grupo_aberto.is_some() { self.update(Msg::Escape) }
            else if self.leitura && self.campo_pagina.is_some() { self.campo_pagina = None; Task::none() }
            else if self.apresentacao.is_some() { self.update(Msg::Apresentar) }
            else if self.leitura { self.update(Msg::Leitura) }
            else if self.protecao.is_some() { self.update(Msg::Prot(proteger::Pr::Fechar)) }
            else if self.assinatura.as_ref().is_some_and(|s| s.marcando()) { self.update(Msg::Assin(assinar::As::Marcar(false))) }
            else if matches!(self.painel, Some(Painel::Assinar | Painel::Assinaturas)) { self.update(Msg::Assin(assinar::As::Fechar)) }
            else if self.pedido_senha.is_some() { self.update(Msg::Senha(desbloquear::Sb::Fechar)) }
            else if self.propriedades.is_some() { self.update(Msg::Prop(propriedades::Pp::Fechar)) }
            else if self.contexto.is_some() { self.update(Msg::Ctx(contexto::Ct::Fechar)) }
            else if self.org.dialogo.is_some() { self.update(Msg::Pag(organizar::Pag::Fechar)) }
            else if self.ins.link.is_some() || self.ins.texto.is_some() || self.ins.menu.is_some() { self.update(Msg::Ins(inserir::Ins::Fechar)) }
            else if self.medidas.dialogo.is_some() { self.update(Msg::Medir(medir::Med::FecharEscala)) }
            else if self.medidas.atual.is_some() { self.update(Msg::Medir(medir::Med::Cancelar)) }
            else if self.form.criando.is_some() { self.update(Msg::Form(formularios::Fm::Fechar)) }
            else if self.comentarios.pendente.is_some() { self.update(Msg::Com(comentar::Cm::Fechar)) }
            else if self.busca.aberta { self.update(Msg::Busca(busca::Busca::Fechar)) }
            else if self.escolhidos.is_some() || self.edicao.is_some() { self.update(Msg::Obj(edicao::Obj::Cancelar)) }
            else if self.ferramenta != Ferramenta::Selecionar { self.update(Msg::Ferramenta(Ferramenta::Selecionar)) }
            else { Task::none() };
        }
        if self.apresentacao.is_some() {
            // Como no PowerPoint: digitar o número e Enter vai à página (o número aparece no canto; Backspace apaga, Esc desiste).
            if !ctrl && !letra.is_empty() && letra.chars().all(|c| c.is_ascii_digit()) {
                let t = self.campo_pagina.take().unwrap_or_default() + &letra;
                return self.update(Msg::CampoPagina(t));
            }
            if let Some(t) = self.campo_pagina.as_mut() {
                if n(N::Enter) { return self.update(Msg::ConfirmarPagina); }
                if n(N::Backspace) { t.pop(); return Task::none(); }
            }
            let msg = if n(N::ArrowRight) || n(N::ArrowDown) || n(N::Space) || n(N::PageDown) || n(N::Enter) { Msg::Proxima }
                else if n(N::ArrowLeft) || n(N::ArrowUp) || n(N::PageUp) || n(N::Backspace) { Msg::Anterior }
                else if n(N::Home) { Msg::IrPagina(1) }
                else if n(N::End) { Msg::IrPagina(self.total_paginas()) }
                else { return Task::none() };
            return self.update(msg);
        }
        if self.medidas.atual.is_some() {
            if n(N::Enter) { return self.update(Msg::Medir(medir::Med::Terminar)); }
            if n(N::Backspace) { return self.update(Msg::Medir(medir::Med::DesfazerPonto)); }
        }
        if ctrl && c("f") { return self.update(Msg::Busca(busca::Busca::Abrir(false))); }
        // Ir para a página: o número todo escolhido, digitar troca e Enter vai.
        if ctrl && c("g") && self.aberto.is_some() {
            // Leitura e apresentação não têm a barra de baixo: o campo aparece no canto, vazio (Enter vazio fica onde está).
            if self.leitura { self.campo_pagina = Some(String::new()); return focar(ID_CAMPO_PAGINA); }
            return Task::select_all(ID_CAMPO_PAGINA);
        }
        if ctrl && shift && c("h") { return self.update(Msg::RolagemAuto); }
        if ctrl && c("h") { return self.update(Msg::Busca(busca::Busca::Abrir(true))); }
        if (n(N::Delete) || n(N::Backspace)) && self.escolhidos.is_some() && self.editando_objetos() { return self.update(Msg::Obj(edicao::Obj::Excluir)); }
        if self.escolhidos.is_some() && self.editando_objetos() {
            let passo = if shift { 10.0 } else { 1.0 };
            let seta = if n(N::ArrowLeft) { Some((-passo, 0.0)) } else if n(N::ArrowRight) { Some((passo, 0.0)) }
                else if n(N::ArrowUp) { Some((0.0, -passo)) } else if n(N::ArrowDown) { Some((0.0, passo)) } else { None };
            if let Some((x, y)) = seta { return self.update(Msg::Obj(edicao::Obj::Seta(x, y))); }
        }
        let msg = if ctrl && shift && c("z") { Msg::Refazer }
            else if ctrl && c("z") { Msg::Desfazer }
            else if ctrl && c("y") { Msg::Refazer }
            else if n(N::Delete) && organizando { Msg::Excluir }
            else if ctrl && c("a") && organizando { Msg::Pag(organizar::Pag::SelecionarTudo) }
            else if n(N::PageDown) { Msg::Proxima }
            else if n(N::PageUp) { Msg::Anterior }
            // Vista de página inteira (página a página, duas lado a lado): ← e → viram a página, como num visualizador de imagens.
            else if (n(N::ArrowLeft) || n(N::ArrowRight)) && self.aberto.is_some() && !organizando && self.disposicao != Disposicao::UmaPagina {
                if n(N::ArrowRight) { Msg::Proxima } else { Msg::Anterior }
            }
            else if n(N::Home) && self.aberto.is_some() && !organizando { Msg::IrPagina(1) }
            else if n(N::End) && self.aberto.is_some() && !organizando { Msg::IrPagina(self.total_paginas()) }
            else if ctrl && c("c") && self.selecao_texto.is_some() { Msg::Selecao(selecao::Sel::Copiar) }
            else if ctrl && c("c") && self.escolhidos.is_some() && self.editando_objetos() { Msg::Obj(edicao::Obj::CopiarImagem) }
            else if ctrl && c("v") && !organizando { Msg::Ins(inserir::Ins::Colar) }
            else if ctrl && c("p") { Msg::Imp(imprimir::Im::Abrir) }
            else if ctrl && c("o") { Msg::Abrir }
            else if ctrl && shift && c("s") { Msg::SalvarComo }
            else if ctrl && c("s") { Msg::Salvar }
            else if ctrl && c("n") { Msg::NovoA4 }
            else if ctrl && c("j") { Msg::Juntar(juntar::Jt::Escolher(false)) }
            else if ctrl && c("d") && self.aberto.is_some() { Msg::Prop(propriedades::Pp::Abrir) }
            else if ctrl && c("k") { Msg::Pesquisar }
            else if ctrl && shift && (c("=") || c("+")) && self.aberto.is_some() { Msg::GirarVista(90) }
            else if ctrl && shift && (c("-") || c("_")) && self.aberto.is_some() { Msg::GirarVista(-90) }
            else if ctrl && (c("=") || c("+")) { Msg::ZoomMais }
            else if ctrl && c("-") { Msg::ZoomMenos }
            else if ctrl && c("0") { Msg::Zoom(1.0) }
            else if ctrl && c("w") { Msg::IrInicio }
            else if ctrl && shift && c("t") { Msg::ReabrirFechada }
            else if ctrl && shift && n(N::Tab) { Msg::Guia((self.ativa + self.guias.len() - 1) % self.guias.len()) }
            else if ctrl && n(N::Tab) { Msg::ProximaGuia }
            else if n(N::F11) { Msg::TelaCheia }
            else if n(N::F5) && self.aberto.is_some() { Msg::Apresentar }
            else { return Task::none() };
        self.update(msg)
    }

    pub fn acoes_janela(id: WindowId) -> cromo::AcoesJanela<Msg> {
        cromo::AcoesJanela {
            arrastar: Msg::Arrastar(id),
            minimizar: Msg::Minimizar(id),
            maximizar: Msg::Maximizar(id),
            fechar: Msg::FecharJanela(id),
        }
    }
}

fn interseccao(a: Rect, b: Rect) -> Option<Rect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = ((a.x + a.width).min(b.x + b.width), (a.y + a.height).min(b.y + b.height));
    (x1 > x0 && y1 > y0).then(|| Rect { x: x0, y: y0, width: x1 - x0, height: y1 - y0 })
}

/// Abre o arquivo no app da suíte; sem ele instalado, diz onde o arquivo ficou.
pub(crate) fn abrir_no(comando: &str, nome: &str, arquivo: &std::path::Path) -> Result<(), String> {
    match std::process::Command::new(comando).arg(arquivo).spawn() {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound =>
            Err(trf!("{nome} não está instalado. O arquivo ficou em {}.", arquivo.display())),
        Err(e) => Err(trf!("Não consegui abrir o {nome}: {e}")),
    }
}

impl pelicano::App for App {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) -> Task<Msg> { self.atualizar(msg) }

    fn view(&self) -> Element<'_, Msg> { tela::janela(self) }

    fn view_window(&self, id: WindowId) -> Element<'_, Msg> {
        let corpo = match self.janelas.tipo(id) {
            Some(Auxiliar::Ajuda) => cromo::painel_utilitario(
                tr("Ajuda · FeatherPDF"),
                ajuda_pdf::modelo().view(&self.ajuda).map(Msg::AjudaEvento),
                Msg::FecharJanela(id),
            ),
            Some(Auxiliar::Monitor) => self.view_monitor(id),
            Some(Auxiliar::Configuracoes) => self.view_configuracoes(id),
            Some(Auxiliar::Converter) => self.view_exportar(id),
            Some(Auxiliar::Ocr) => self.view_ocr(id),
            Some(Auxiliar::Imprimir) => self.view_imprimir(id),
            Some(Auxiliar::Fluxos) => self.view_fluxos(id),
            None => return tela::janela(self),
        };
        // A auxiliar é transparente (cantos arredondados): sem este fundo, o que a tela não pinta
        // (o vão entre os cartões do F12) ficava vazado.
        let corpo = container(corpo).width(Length::FILL).height(Length::FILL).clip(true)
            .style(|_| Style::default().background(tema::COR_FUNDO_JANELA()).border(Border::rounded(cromo::RAIO_JANELA).color(tema::COR_BORDA(), 1.0)));
        // Sem moldura do sistema, a auxiliar só muda de tamanho pelas bordas desenhadas aqui.
        pelicano::stack![corpo, tela::alcas(move |d| Msg::PuxarJanela(id, d))].into()
    }

    fn theme(&self) -> Theme { tema::tema() }

    fn subscription(&self) -> Subscription<Msg> {
        use pelicano::futures::StreamExt;
        let mut subs = vec![Subscription::run_with_id("instancia", instancia::recebidos().map(Msg::DeOutraInstancia))];
        if self.janelas.aberta(Auxiliar::Monitor) {
            subs.push(Subscription::every(Duration::from_secs(1)).map(|_| Msg::MonitorTick));
        }
        if self.comprimindo() {
            subs.push(Subscription::every(Duration::from_millis(50)).map(|_| Msg::Prot(proteger::Pr::Tique)));
        }
        if self.ocr.rodando() {
            subs.push(Subscription::every(Duration::from_secs(1)).map(|_| Msg::Ocr(ocr::Oc::Tique)));
        }
        // Quando a fala termina sozinha, o redesenho devolve o botão a "Ler em voz alta".
        if self.voz.falando() {
            subs.push(Subscription::every(Duration::from_secs(1)).map(|_| Msg::VozTique));
        }
        if self.zoom_animado.is_some() {
            subs.push(Subscription::every(Duration::from_millis(16)).map(|_| Msg::ZoomQuadro));
        }
        if (0..self.guias.len()).any(|i| self.modificada(i)) {
            subs.push(Subscription::every(Duration::from_secs(60)).map(|_| Msg::Recuperar));
        }
        // Também no meio da reabertura: `lista_de_abas` junta os que ainda não abriram.
        if self.config.reabrir_abas && !instancia::outra_aberta() {
            subs.push(Subscription::every(Duration::from_secs(60)).map(|_| Msg::GuardarAbas));
        }
        if self.rolagem_suave.is_some() {
            subs.push(Subscription::every(Duration::from_millis(16)).map(|_| Msg::RodaQuadro));
        }
        if self.rolagem_auto.is_some() {
            subs.push(Subscription::every(Duration::from_millis(16)).map(|_| Msg::RolagemQuadro));
        }
        Subscription::batch(subs)
    }

    fn on_event(&self, ev: &Event) -> Option<Msg> {
        inserir::observar(ev);
        match ev {
            Event::FileDropped(caminho) => Some(Msg::Soltou(caminho.clone())),
            Event::ScaleChanged(e) => Some(Msg::EscalaTela(*e)),
            Event::ModifiersChanged(m) => Some(Msg::Modificadores(*m)),
            Event::CursorMoved(p) if self.arrastando_painel => Some(Msg::LarguraPainel(Some(p.x))),
            Event::MouseReleased(MouseButton::Left) if self.arrastando_painel => Some(Msg::LarguraPainel(None)),
            Event::CloseRequested => Some(Msg::FecharJanela(WindowId::MAIN)),
            _ => None,
        }
    }

    fn on_window_event(&self, id: WindowId, ev: &Event) -> Option<Msg> {
        if id == WindowId::MAIN { return self.on_event(ev); }
        // Fluxos: arrastar blocos dentro da janela e soltar pasta ou arquivos vindos de fora.
        if self.janelas.tipo(id) == Some(Auxiliar::Fluxos) {
            match ev {
                Event::FileDropped(p) => return Some(Msg::Fluxos(fluxos::Fx::Solto(p.clone()))),
                Event::CursorMoved(p) if self.fluxos.arrastando() => return Some(Msg::Fluxos(fluxos::Fx::Cursor(*p))),
                Event::MouseReleased(MouseButton::Left) if self.fluxos.arrastando() => return Some(Msg::Fluxos(fluxos::Fx::Largar)),
                _ => {}
            }
        }
        match ev {
            Event::CloseRequested => Some(Msg::FecharJanela(id)),
            _ => None,
        }
    }

    fn on_unhandled_event(&self, id: WindowId, ev: &Event) -> Option<Msg> {
        match ev {
            Event::Key { key, modifiers, pressed: true, .. } => Some(Msg::Teclado(id, key.clone(), *modifiers)),
            _ => None,
        }
    }
}

/// O glibc guarda a memória liberada para reaproveitar e não devolve ao sistema: cada desenho de página
/// em zoom alto (dezenas de MB) deixava o RSS em 2–3 GB com só ~100 MB em uso de verdade.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod alocador {
    extern "C" {
        fn mallopt(param: i32, valor: i32) -> i32;
        fn malloc_trim(pad: usize) -> i32;
        fn setpriority(qual: i32, quem: u32, prioridade: i32) -> i32;
        fn gettid() -> i32;
    }
    /// Blocos de 1 MB para cima vão direto para mmap (voltam ao sistema no free) e no máximo 2 arenas.
    pub fn configurar() {
        // SAFETY: funções do glibc sem pré-condições; chamadas antes de qualquer thread.
        unsafe { mallopt(-3 /* M_MMAP_THRESHOLD */, 1 << 20); mallopt(-8 /* M_ARENA_MAX */, 2); }
    }
    pub fn devolver() {
        // SAFETY: idem.
        unsafe { malloc_trim(0); }
    }
    /// A thread atual cede a vez ao resto do sistema (nice 10): desenhar a planta não trava o PC.
    pub fn prioridade_baixa() {
        // SAFETY: idem; no Linux, PRIO_PROCESS com o tid vale só para esta thread.
        unsafe { setpriority(0, gettid() as u32, 10); }
    }
}
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
mod alocador { pub fn configurar() {} pub fn devolver() {} pub fn prioridade_baixa() {} }

#[derive(Debug, Clone, Copy)]
pub struct ZoomAnimado {
    pub alvo: f32,
    /// Página, ponto dentro dela (fração) e onde ele fica na mesa.
    pub ancora: (u32, f32, f32, Point),
}

/// Desenhos de página ao mesmo tempo: cada um usa um núcleo inteiro e, sem teto, o zoom numa planta
/// ocupava todos e a interface travava.
pub static DESENHOS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
/// A geração dos desenhos que ainda valem (a mesma de `App::geracao`), para as tarefas na fila.
static GERACAO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn main() -> Result<(), Error> {
    alocador::configurar();
    if std::env::args_os().nth(1).is_some_and(|a| a == scripts::ARG_SCRIPT) { std::process::exit(scripts::processo_do_script()); }
    // Já aberto: o PDF vira aba lá, e este processo nem abre janela.
    if std::env::args_os().nth(1).is_some_and(|c| instancia::mandar_para_aberta(std::path::Path::new(&c))) { return Ok(()); }
    instancia::escutar();
    // shortcut: o winit 0.30 não entrega arquivo solto no Wayland (só X11), então roda pelo XWayland;
    // tirar quando o pelicano tratar wl_data_device. Sem DISPLAY (sem XWayland) fica no Wayland mesmo.
    if std::env::var_os("DISPLAY").is_some() && std::env::var_os("FEATHER_WAYLAND").is_none() {
        std::env::remove_var("WAYLAND_DISPLAY");
    }
    // A marca antes da janela: o app_id ("featherpdf") e o ícone saem dela; depois seria o padrão (FeatherSheet).
    marca::definir_marca(marca::Produto::FeatherPDF, false);
    let resultado = pelicano::run(
        marca::preparar_janela(Settings {
            title: "FeatherPDF".into(),
            size: Size::new(1280.0, 820.0),
            min_size: Some(Size::new(760.0, 480.0)),
            decorations: false,
            close_on_request: false,
            ..Default::default()
        }),
        App::novo,
    );
    instancia::parar();
    resultado
}

/// O cache de imagens do desenho é comum a todas as abas e chega a 256 MB: ao fechar uma aba ele é esvaziado
/// (o das outras volta a encher só com o que for desenhado de novo) e a memória vai de volta ao sistema.
fn soltar_imagens() {
    Visualizador::liberar_imagens();
    alocador::devolver();
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn edicao_fora_da_janela_nao_apaga_o_que_mudou_no_meio() {
        let mut app = com_a4();
        let quando = (app.id_aberto().unwrap(), app.scripts.rodada);
        let mut copia = app.aberto.as_ref().unwrap().pdf.clone();
        copia.anexar("a.txt", b"x".to_vec()).unwrap();
        // Uma edição chega antes da cópia: a cópia, de antes dela, é jogada fora.
        let _ = app.update(Msg::Girar(90));
        let passos = app.historico.len();
        let _ = app.update(Msg::EditadoFora(quando, Ok((Box::new(copia.clone()), "anexado".into()))));
        assert_eq!(app.historico.len(), passos);
        assert!(app.aberto.as_ref().unwrap().pdf.anexos().is_empty());
        // Sem mudança no meio, entra como uma edição comum (com Ctrl+Z).
        let mut copia = app.aberto.as_ref().unwrap().pdf.clone();
        copia.anexar("a.txt", b"x".to_vec()).unwrap();
        let quando = (app.id_aberto().unwrap(), app.scripts.rodada);
        let _ = app.update(Msg::EditadoFora(quando, Ok((Box::new(copia), "anexado".into()))));
        assert_eq!((app.historico.len(), app.aberto.as_ref().unwrap().pdf.anexos().len()), (passos + 1, 1));
        // A cópia feita antes de um "Salvar como" não traz de volta o arquivo antigo.
        let mut copia = app.aberto.as_ref().unwrap().pdf.clone();
        copia.gravado_em(PathBuf::from("/tmp/antigo.pdf"));
        app.aberto.as_mut().unwrap().pdf.gravado_em(PathBuf::from("/tmp/novo.pdf"));
        let quando = (app.id_aberto().unwrap(), app.scripts.rodada);
        let _ = app.update(Msg::EditadoFora(quando, Ok((Box::new(copia), "anexado".into()))));
        assert_eq!(app.aberto.as_ref().unwrap().pdf.origem(), Some(std::path::Path::new("/tmp/novo.pdf")));
    }

    #[test]
    fn rolagem_automatica_liga_acelera_e_para_no_fim() {
        let mut app = com_a4();
        let _ = app.update(Msg::RolagemAuto);
        assert_eq!(app.rolagem_auto.map(|r| r.0), Some(ROLAGEM_PADRAO));
        for _ in 0..100 { let _ = app.update(Msg::RolagemVelocidade(ROLAGEM_PASSO)); }
        assert_eq!(app.rolagem_auto.map(|r| r.0), Some(ROLAGEM_MAX));
        // Já no fim (a página inteira cabe na tela): o quadro desliga.
        app.viewport = Some((0.0, 1200.0, 5000.0));
        let _ = app.update(Msg::RolagemQuadro);
        assert!(app.rolagem_auto.is_none());
        let _ = app.update(Msg::RolagemAuto);
        let _ = app.update(Msg::RolagemAuto);
        assert!(app.rolagem_auto.is_none(), "o segundo Ctrl+Shift+H desliga");
    }

    /// O app como fica depois de "PDF em branco" na página inicial.
    fn com_a4() -> App {
        let (mut app, _) = App::novo();
        let _ = app.update(Msg::NovoA4);
        app
    }

    #[test]
    fn abas_abrem_trocam_e_pedem_confirmacao_para_fechar() {
        let mut app = com_a4();
        let _ = app.update(Msg::NovoA4);
        assert_eq!((app.guias.len(), app.ativa), (2, 1));
        // A aba nova ganha uma página a mais; a primeira continua com uma.
        let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco));
        assert_eq!(app.total_paginas(), 2);
        let _ = app.update(Msg::Guia(0));
        assert_eq!((app.ativa, app.total_paginas()), (0, 1));
        let _ = app.update(Msg::Guia(1));
        assert_eq!(app.total_paginas(), 2);
        // O Ctrl+Z da aba volta com ela.
        assert!(app.pode_desfazer());
        // Com alterações, o × pergunta se salva; Cancelar deixa como está.
        let _ = app.update(Msg::FecharGuia(1));
        assert_eq!((app.guias.len(), app.perguntar_fechar), (2, Some(1)));
        let _ = app.update(Msg::FecharResposta(None));
        assert_eq!((app.guias.len(), app.perguntar_fechar), (2, None));
        // "Não salvar" fecha e a outra aba vem para a frente.
        let _ = app.update(Msg::FecharGuia(1));
        let _ = app.update(Msg::FecharResposta(Some(false)));
        assert_eq!((app.guias.len(), app.ativa, app.total_paginas()), (1, 0, 1));
        // Fechar a última aba (PDF sem arquivo também pergunta) volta para a página inicial.
        let _ = app.update(Msg::FecharGuia(0));
        let _ = app.update(Msg::FecharResposta(Some(false)));
        assert_eq!(app.guias.len(), 1);
        assert!(app.aberto.is_none());
        // Dali, "PDF em branco" usa a mesma aba.
        let _ = app.update(Msg::NovoA4);
        assert_eq!((app.guias.len(), app.total_paginas()), (1, 1));
    }

    #[test]
    fn abrir_no_comeco_usa_a_aba_em_branco() {
        let (mut app, _) = App::novo();
        let bytes = featherpdf_io::criar_a4().unwrap().serializar().unwrap();
        let pdf = DocumentoPdf::de_bytes(&bytes, Some(PathBuf::from("/tmp/x.pdf"))).unwrap();
        let vis = Visualizador::novo(bytes.clone()).unwrap();
        let _ = app.update(Msg::Aberto(Ok((pdf, vis))));
        assert_eq!(app.guias.len(), 1);
        // A foto aberta (sem arquivo, sem Ctrl+Z) não é a aba em branco: o próximo vai para outra aba.
        let foto = featherpdf_io::criar_a4().unwrap();
        let vis = Visualizador::novo(foto.serializar().unwrap()).unwrap();
        let _ = app.update(Msg::Aberto(Ok((foto, vis))));
        let outro = DocumentoPdf::de_bytes(&bytes, Some(PathBuf::from("/tmp/y.pdf"))).unwrap();
        let _ = app.update(Msg::Aberto(Ok((outro, Visualizador::novo(bytes.clone()).unwrap()))));
        assert_eq!(app.guias.len(), 3);
        // O Ctrl+N intocado é trocado pelo arquivo aberto.
        let _ = app.update(Msg::NovoA4);
        let _ = app.update(Msg::Aberto(Ok((DocumentoPdf::de_bytes(&bytes, Some(PathBuf::from("/tmp/z.pdf"))).unwrap(), Visualizador::novo(bytes).unwrap()))));
        assert_eq!(app.guias.len(), 4);
    }

    #[test]
    fn desfazer_e_refazer_voltam_a_estrutura() {
        let mut app = com_a4();
        let _ = app.update(Msg::Pag(organizar::Pag::Duplicar));
        assert_eq!(app.total_paginas(), 2);
        let _ = app.update(Msg::Desfazer);
        assert_eq!(app.total_paginas(), 1);
        let _ = app.update(Msg::Refazer);
        assert_eq!(app.total_paginas(), 2);
    }

    fn abrir_de(app: &mut App, origem: &std::path::Path) {
        let bytes = featherpdf_io::criar_a4().unwrap().serializar().unwrap();
        let pdf = DocumentoPdf::de_bytes(&bytes, Some(origem.to_path_buf())).unwrap();
        let _ = app.update(Msg::Aberto(Ok((pdf, Visualizador::novo(bytes).unwrap()))));
    }

    fn temporario(nome: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("featherpdf-teste-{}-{nome}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&c);
        c
    }

    #[test]
    fn salvar_sem_alteracao_nao_grava() {
        let (mut app, _) = App::novo();
        let c = temporario("intocado");
        abrir_de(&mut app, &c);
        let _ = app.update(Msg::Salvar);
        assert!(!c.exists());
        assert_eq!(app.status, "Nada para salvar.");
    }

    #[test]
    fn salvar_como_por_cima_de_outra_aba_recusa() {
        let (mut app, _) = App::novo();
        let (a, b) = (temporario("outra-aba-a"), temporario("outra-aba-b"));
        abrir_de(&mut app, &a);
        abrir_de(&mut app, &b);
        assert_eq!(app.guias.len(), 2, "duas abas");
        let id = app.id_aberto().unwrap();
        app.fechar_depois_de_salvar = Some(id);
        let _ = app.update(Msg::DestinoEscolhido(id, Some(a.clone())));
        assert!(!a.exists(), "não grava por cima do arquivo da outra aba");
        assert!(app.fechar_depois_de_salvar.is_none() && app.salvando.is_none());
        assert_eq!(app.status, "Esse arquivo está aberto em outra aba: feche-a ou salve com outro nome.");
    }

    #[test]
    fn pagina_a_pagina_mostra_so_a_atual_e_rolar_nao_troca() {
        let mut app = com_a4();
        for _ in 0..4 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        let _ = app.update(Msg::IrPagina(3));
        let _ = app.update(Msg::Disposicao(Disposicao::PaginaAPagina));
        assert_eq!(app.posicoes().iter().map(|p| p.0).collect::<Vec<_>>(), [3]);
        let _ = app.update(Msg::Proxima);
        assert_eq!((app.pagina, app.posicoes()[0].0), (4, 4));
        // Rolar dentro da página (viewport longe do topo) não troca de página.
        app.viewport = Some((5000.0, 800.0, 600.0));
        assert_eq!(app.pagina_no_meio(), 4);
        // Roda com a página inteira na tela: um clique (48 px) troca uma página; pedacinhos do touchpad somam; virar o sentido zera.
        app.viewport = Some((0.0, 800.0, 1200.0));
        let _ = app.update(Msg::RodaPagina(-48.0));
        assert_eq!(app.pagina, 5);
        let _ = app.update(Msg::RodaPagina(-48.0));
        assert_eq!(app.pagina, 5, "depois da última fica");
        for _ in 0..2 { let _ = app.update(Msg::RodaPagina(20.0)); }
        assert_eq!(app.pagina, 4);
        let _ = app.update(Msg::RodaPagina(-30.0));
        let _ = app.update(Msg::RodaPagina(30.0));
        assert_eq!(app.pagina, 4, "ida e volta pequenas não trocam");
        // Página maior que a tela: a roda rola dentro dela; só na beira troca (descendo cai no topo, subindo no fim).
        app.zoom = 2.0;
        let _ = app.update(Msg::IrPagina(3));
        app.viewport = Some((0.0, 800.0, 600.0));
        let fim = app.linhas_alturas() + VAO_PAGINAS - 600.0;
        let _ = app.update(Msg::RodaPagina(-48.0));
        let _ = app.update(Msg::RodaPagina(-48.0));
        assert_eq!(app.viewport.unwrap().0, 0.0, "a rolagem suave anda nos quadros, não de uma vez");
        let mut quadros = 0;
        while app.rolagem_suave.is_some() {
            let antes = app.viewport.unwrap().0;
            let _ = app.update(Msg::RodaQuadro);
            assert!(app.viewport.unwrap().0 - antes <= 33.0, "passos pequenos");
            quadros += 1;
            assert!(quadros < 30);
        }
        assert!(quadros > 3);
        assert_eq!((app.pagina, app.viewport.unwrap().0), (3, 96.0), "dois cliques somam");
        for _ in 0..2 { let _ = app.update(Msg::RodaPagina(48.0)); }
        while app.rolagem_suave.is_some() { let _ = app.update(Msg::RodaQuadro); }
        assert_eq!((app.pagina, app.viewport.unwrap().0), (3, 0.0), "volta ao topo sem trocar");
        let _ = app.update(Msg::RodaPagina(48.0));
        assert_eq!((app.pagina, app.viewport.unwrap().0), (2, fim), "subindo, a página de antes aparece pelo fim");
        let _ = app.update(Msg::RodaPagina(-48.0));
        assert_eq!((app.pagina, app.viewport.unwrap().0), (3, 0.0), "descendo do fim, a seguinte aparece pelo topo");
        let _ = app.update(Msg::Disposicao(Disposicao::UmaPagina));
        assert_eq!(app.posicoes().len(), 5);
    }

    #[test]
    fn ctrl_g_na_leitura_e_home_end() {
        let mut app = com_a4();
        for _ in 0..4 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        let tecla = |app: &mut App, k: Key, m: Modifiers| { let _ = app.update(Msg::Teclado(WindowId::MAIN, k, m)); };
        tecla(&mut app, Key::Named(NamedKey::End), Modifiers::empty());
        assert_eq!(app.pagina, 5);
        tecla(&mut app, Key::Named(NamedKey::Home), Modifiers::empty());
        assert_eq!(app.pagina, 1);
        // ← e → viram a página fora da vista contínua; nela, não.
        tecla(&mut app, Key::Named(NamedKey::ArrowRight), Modifiers::empty());
        assert_eq!(app.pagina, 1, "vista contínua: a seta não vira");
        let _ = app.update(Msg::Disposicao(Disposicao::PaginaAPagina));
        tecla(&mut app, Key::Named(NamedKey::ArrowRight), Modifiers::empty());
        tecla(&mut app, Key::Named(NamedKey::ArrowRight), Modifiers::empty());
        tecla(&mut app, Key::Named(NamedKey::ArrowLeft), Modifiers::empty());
        assert_eq!(app.pagina, 2);
        let _ = app.update(Msg::Disposicao(Disposicao::UmaPagina));
        let _ = app.update(Msg::IrPagina(1));
        let _ = app.update(Msg::Leitura);
        tecla(&mut app, Key::Character("g".into()), Modifiers::CONTROL);
        assert_eq!(app.campo_pagina.as_deref(), Some(""), "o campo aparece vazio no canto");
        let _ = app.update(Msg::CampoPagina("4".into()));
        let _ = app.update(Msg::ConfirmarPagina);
        assert_eq!((app.pagina, app.campo_pagina.is_none()), (4, true));
        // Esc fecha só o campo; o segundo sai da leitura.
        tecla(&mut app, Key::Character("g".into()), Modifiers::CONTROL);
        tecla(&mut app, Key::Named(NamedKey::Escape), Modifiers::empty());
        assert!(app.campo_pagina.is_none() && app.leitura);
        tecla(&mut app, Key::Named(NamedKey::Escape), Modifiers::empty());
        assert!(!app.leitura);
    }

    #[test]
    fn apresentacao_digitar_numero_e_enter_vai_a_pagina() {
        let mut app = com_a4();
        for _ in 0..11 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        let _ = app.update(Msg::IrPagina(1));
        let _ = app.update(Msg::Apresentar);
        let tecla = |app: &mut App, k: Key| { let _ = app.update(Msg::Teclado(WindowId::MAIN, k, Modifiers::empty())); };
        for d in ["1", "2", "9"] { tecla(&mut app, Key::Character(d.into())); }
        tecla(&mut app, Key::Named(NamedKey::Backspace));
        assert_eq!((app.campo_pagina.as_deref(), app.pagina), (Some("12"), 1), "Backspace apaga o dígito, não volta a página");
        tecla(&mut app, Key::Named(NamedKey::Enter));
        assert_eq!((app.pagina, app.campo_pagina.is_none()), (12, true));
        // Sem número digitado, Enter e Backspace seguem trocando de página.
        tecla(&mut app, Key::Named(NamedKey::Backspace));
        assert_eq!(app.pagina, 11);
        tecla(&mut app, Key::Character("5".into()));
        tecla(&mut app, Key::Named(NamedKey::Escape));
        assert!(app.campo_pagina.is_none() && app.apresentacao.is_some(), "Esc desiste do número sem sair");
    }

    #[test]
    fn miniaturas_saem_da_memoria_fora_da_aba_paginas() {
        let mut app = com_a4();
        let _ = app.update(Msg::MudarAba(Aba::Paginas));
        assert!(app.org.pedidas.contains(&1));
        let _ = app.update(Msg::MudarAba(Aba::Inicio));
        assert!(app.org.miniaturas.is_empty() && app.org.pedidas.is_empty());
        // O desenho pedido antes de sair chega depois: não volta para a memória.
        let resultado = app.aberto.as_ref().unwrap().vis.desenhar(1, 0.2);
        let geracao = app.geracao_fundos;
        let _ = app.update(Msg::Pag(organizar::Pag::Miniatura { geracao, pagina: 1, resultado }));
        assert!(app.org.miniaturas.is_empty());
        // O painel Miniaturas pede; fechá-lo solta.
        let _ = app.update(Msg::AlternarPainel(Painel::Miniaturas));
        assert!(app.org.pedidas.contains(&1));
        let _ = app.update(Msg::AlternarPainel(Painel::Miniaturas));
        assert!(app.org.pedidas.is_empty());
    }

    #[test]
    fn ir_para_a_pagina_aceita_o_rotulo_logico() {
        let mut app = com_a4();
        for _ in 0..4 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        app.aberto.as_mut().unwrap().pdf.numerar_logico(1, 2, featherpdf_core::EstiloRotulo::RomanoMinusculo, "", 1).unwrap();
        let ir = |app: &mut App, t: &str| { let _ = app.update(Msg::CampoPagina(t.into())); let _ = app.update(Msg::ConfirmarPagina); app.pagina };
        assert_eq!(ir(&mut app, " II "), 2, "rótulo sem diferenciar maiúsculas");
        assert_eq!(ir(&mut app, "4"), 4, "número é a página física");
        assert_eq!(ir(&mut app, "xyz"), 4, "nome que não existe não mexe");
        assert!(app.status.contains("xyz"));
        assert_eq!(ir(&mut app, "i"), 1);
    }

    /// PDF de uma página com a tabela xref 7 bytes adiante de cada objeto: só abre refazendo a tabela.
    pub(crate) fn pdf_com_xref_errado() -> Vec<u8> {
        let objs = ["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>"];
        let mut b = b"%PDF-1.4\n".to_vec();
        let mut tabela = String::from("xref\n0 4\n0000000000 65535 f \n");
        for (i, o) in objs.iter().enumerate() {
            tabela += &format!("{:010} 00000 n \n", b.len() + 7);
            b.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
        }
        let xref = b.len();
        b.extend(format!("{tabela}trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").bytes());
        b
    }

    #[test]
    fn pdf_recuperado_ao_abrir_nao_grava_por_cima_do_original() {
        let b = pdf_com_xref_errado();
        let cortado = &b[..];
        let caminho = std::env::temp_dir().join(format!("featherpdf-recuperado-{}.pdf", std::process::id()));
        std::fs::write(&caminho, cortado).unwrap();
        let pdf = featherpdf_io::abrir(&caminho).unwrap();
        assert!(pdf.reparado());
        let vis = Visualizador::novo(pdf.serializar().unwrap()).unwrap();
        let (mut app, _) = App::novo();
        let _ = app.update(Msg::Aberto(Ok((pdf, vis))));
        assert_eq!(app.status, REPARADO, "avisa ao abrir");
        app.aberto.as_mut().unwrap().pdf.marcar_modificado();
        let _ = app.update(Msg::Salvar);
        assert_eq!(app.status, REPARADO, "Ctrl+S pede outro nome");
        assert_eq!(std::fs::read(&caminho).unwrap(), cortado, "o original fica como estava");
        let _ = std::fs::remove_file(&caminho);
    }

    #[test]
    fn marcador_com_altura_rola_ate_o_titulo() {
        let mut app = com_a4();
        app.zoom = 2.0;
        // A4 (842 de altura): o título a 700 fica 142 pt abaixo do topo, 284 px no zoom 2, menos a folga de 12.
        assert_eq!(app.deslocamento_do_topo(1, 700.0), Some(272.0));
        // Acima da página (topo maior que a altura): o topo da página.
        assert_eq!(app.deslocamento_do_topo(1, 900.0), Some(0.0));
        // Abaixo da página: no máximo o pé dela (842 × 2 − 12), não a página seguinte.
        assert_eq!(app.deslocamento_do_topo(1, -300.0), Some(1672.0));
    }

    #[test]
    fn reabrir_abas_vai_uma_por_vez_na_ordem() {
        let (mut app, _) = App::novo();
        let [a, b, c] = ["/x/a.pdf", "/x/b.pdf", "/x/c.pdf"].map(PathBuf::from);
        app.reabrir = vec![c.clone(), b.clone(), a.clone()];
        let _ = app.reabrir_proxima();
        assert_eq!(app.reabrir_esperando.as_ref(), Some(&a));
        // Erro ao abrir não trava a fila.
        let _ = app.update(Msg::Aberto(Err("estragado".into())));
        assert_eq!(app.reabrir_esperando.as_ref(), Some(&b));
        // b pede senha: a fila espera (um pedido por vez), também com senha errada; Cancelar pula para c.
        let _ = app.update(Msg::Senha(desbloquear::Sb::Pedir(b.clone(), None)));
        let _ = app.update(Msg::Senha(desbloquear::Sb::Pedir(b.clone(), Some("errada".into()))));
        assert_eq!(app.reabrir_esperando.as_ref(), Some(&b));
        // Fechar a janela agora não perde b nem c (vão para o fim da lista gravada).
        assert_eq!(app.lista_de_abas().0, [b.clone(), c.clone()]);
        // Enter com o campo vazio não some com a caixa; outro PDF com senha não troca o pedido; erro de outro arquivo não anda a fila.
        let _ = app.update(Msg::Senha(desbloquear::Sb::Abrir));
        let _ = app.update(Msg::Senha(desbloquear::Sb::Pedir(PathBuf::from("/y/outro.pdf"), None)));
        let _ = app.update(Msg::Aberto(Err("de outro".into())));
        assert_eq!(app.pedido_senha.as_ref().map(|p| p.caminho.clone()), Some(b.clone()));
        assert_eq!(app.reabrir_esperando.as_ref(), Some(&b));
        let _ = app.update(Msg::Senha(desbloquear::Sb::Fechar));
        assert_eq!(app.reabrir_esperando.as_ref(), Some(&c));
        let _ = app.update(Msg::Aberto(Err("sumiu".into())));
        assert!(app.reabrir_esperando.is_none() && app.reabrir.is_empty());
    }

    #[test]
    fn copia_de_recuperacao_so_quando_mudou() {
        let mut app = com_a4();
        // Devolve se o tique copiou, e termina a gravação (com sucesso ou não).
        let tique = |app: &mut App, ok: bool| {
            let _ = app.update(Msg::Recuperar);
            let copiou = app.recuperando;
            let estado = (app.scripts.rodada, app.alterados().map(|(id, _)| id).collect());
            if copiou { let _ = app.update(Msg::RecuperacaoGravada(ok.then_some(estado))); }
            copiou
        };
        assert!(tique(&mut app, false));
        assert!(tique(&mut app, true), "a cópia que falhou é tentada de novo");
        assert!(!tique(&mut app, true), "nada mudou: não copia");
        let _ = app.update(Msg::Girar(90));
        assert!(tique(&mut app, true) && !tique(&mut app, true), "uma edição, uma cópia");
        let _ = app.update(Msg::Desfazer);
        assert!(tique(&mut app, true), "desfazer também muda");
        // Cada tecla num campo muda o documento sem passo novo de Ctrl+Z.
        let motor = tokio::runtime::Runtime::new().unwrap();
        let _dentro = motor.enter(); // o campo agenda o "parou de digitar" com o relógio do tokio
        let _ = app.editar(|p| p.criar_campo(1, [100.0, 700.0, 250.0, 720.0], &featherpdf_core::CampoNovo::Texto, "Nome").map(|_| String::new()));
        for t in ["A", "An"] {
            let _ = app.update(Msg::Form(formularios::Fm::Valor(0, t.into())));
            assert!(tique(&mut app, true), "a tecla de {t:?} ficou sem cópia");
        }
        let _ = app.update(Msg::NovoA4);
        let _ = app.update(Msg::Girar(90));
        assert!(tique(&mut app, true) && !tique(&mut app, true), "outra aba");
        // Salvo, a cópia é apagada: se voltar a ficar por salvar sem edição, copia de novo.
        let id = app.id_aberto().unwrap();
        let destino = std::env::temp_dir().join(format!("featherpdf-copia-{}.pdf", std::process::id()));
        let _ = app.update(Msg::DestinoEscolhido(id, Some(destino.clone())));
        app.aberto.as_mut().unwrap().pdf.marcar_modificado();
        assert!(tique(&mut app, true));
        let _ = std::fs::remove_file(destino);
    }

    /// A página inicial desenhava só ela mesma: o PDF com senha aberto dali não mostrava pedido nenhum.
    #[test]
    fn pedido_de_senha_aparece_na_pagina_inicial() {
        use pelicano::App as _;
        let (mut app, _) = App::novo();
        let foto = |app: &App| capture(&app.view(), Size::new(900.0, 600.0), 1.0, &app.theme(), &mut Renderer::new(), None);
        let antes = foto(&app);
        let _ = app.update(Msg::Senha(desbloquear::Sb::Pedir(PathBuf::from("/x/a.pdf"), None)));
        assert!(app.aberto.is_none() && foto(&app) != antes, "a caixa da senha não apareceu");
    }

    #[test]
    fn a_pagina_inicial_redimensiona_pelas_bordas() {
        use pelicano::App as _;
        let (app, _) = App::novo();
        let tela = app.view();
        let (mut r, mut st) = (Renderer::new(), pelicano::States::default());
        let (tema, janela) = (app.theme(), Size::new(900.0, 600.0));
        r.begin(janela, 1.0, tema.background);
        let no = pelicano::layout(&tela, janela, &mut r, &st, &tema);
        let mut puxa = |x: f32, y: f32| {
            let (mut msgs, mut cmds, mut area) = (Vec::new(), Vec::new(), pelicano::MemoryClipboard::default());
            let mut cx = pelicano::EventCx { renderer: &mut r, states: &mut st, cursor: Some(Point::new(x, y)), messages: &mut msgs,
                window: &mut cmds, redraw: false, clipboard: &mut area };
            pelicano::dispatch(&tela, &no, &pelicano::Event::MousePressed(pelicano::MouseButton::Left), &mut cx);
            msgs.iter().any(|m| matches!(m, Msg::Puxar(_)))
        };
        assert!(puxa(898.0, 300.0) && puxa(1.0, 300.0) && puxa(450.0, 598.0) && puxa(895.0, 595.0));
        assert!(!puxa(450.0, 300.0), "o meio da tela não é borda");
    }

    #[test]
    fn ctrl_shift_t_lembra_a_aba_fechada_e_pula_arquivo_sumido() {
        let mut app = com_a4();
        let _ = app.update(Msg::AbrirPasta);
        assert_eq!(app.status, "O documento ainda não foi salvo num arquivo.");
        let _ = app.update(Msg::NovoA4);
        let sumido = std::env::temp_dir().join("featherpdf-teste-nao-existe.pdf");
        app.aberto.as_mut().unwrap().pdf.confirmar_salvo(sumido.clone());
        let _ = app.update(Msg::FecharGuia(app.ativa));
        assert_eq!(app.fechadas, [sumido], "{}", app.status);
        let _ = app.update(Msg::ReabrirFechada);
        assert!(app.fechadas.is_empty());
        assert_eq!(app.status, "Nenhuma aba fechada para reabrir.");
    }

    #[test]
    fn voz_que_termina_sozinha_segue_para_a_proxima_pagina() {
        let mut app = com_a4();
        for _ in 0..2 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        let _ = app.update(Msg::IrPagina(1));
        // A voz acabou a página 1: vai para a 2 (em branco: sem texto, não fala e não segue mais).
        app.voz_pagina = Some(1);
        let _ = app.update(Msg::VozTique);
        assert_eq!(app.pagina, 2);
        assert_eq!(app.voz_pagina, None);
        // O usuário trocou de página no meio: não pula para outra.
        app.voz_pagina = Some(1);
        let _ = app.update(Msg::VozTique);
        assert_eq!(app.pagina, 2);
    }

    #[test]
    fn alt_seta_baixo_vai_de_comentario_em_comentario() {
        let mut app = com_a4();
        for _ in 0..4 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        for p in [2, 4] {
            let nota = featherpdf_core::AnotacaoNova::Nota { ponto: (100.0, 100.0), texto: "ver".into() };
            app.aberto.as_mut().unwrap().pdf.anotar(p, &nota, "Ana").unwrap();
        }
        let _ = app.update(Msg::IrPagina(1));
        let _ = app.update(Msg::Rev(revisao::Rv::Vizinho(true)));
        assert_eq!(app.pagina, 2);
        let _ = app.update(Msg::Rev(revisao::Rv::Vizinho(true)));
        assert_eq!(app.pagina, 4);
        let _ = app.update(Msg::Rev(revisao::Rv::Vizinho(true)));
        assert_eq!((app.pagina, app.status.as_str()), (4, "Nenhum comentário depois desta página."));
        let _ = app.update(Msg::Rev(revisao::Rv::Vizinho(false)));
        assert_eq!(app.pagina, 2);
    }

    #[test]
    fn duas_com_capa_deixa_a_primeira_sozinha() {
        let mut app = com_a4();
        for _ in 0..4 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        let grupos = |app: &App| app.linhas().into_iter().map(|l| l.0).collect::<Vec<_>>();
        let _ = app.update(Msg::Disposicao(Disposicao::DuasComCapa));
        assert_eq!(grupos(&app), [vec![1], vec![2, 3], vec![4, 5]]);
        let _ = app.update(Msg::Disposicao(Disposicao::DuasPaginas));
        assert_eq!(grupos(&app), [vec![1, 2], vec![3, 4], vec![5]]);
    }

    #[test]
    fn alt_seta_sobrevive_a_troca_de_aba() {
        let mut app = com_a4();
        for _ in 0..4 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        let _ = app.update(Msg::IrPagina(1));
        let _ = app.update(Msg::IrPagina(5));
        let _ = app.update(Msg::NovoA4);
        let _ = app.update(Msg::Guia(0));
        let _ = app.update(Msg::Voltar(false));
        assert_eq!(app.pagina, 1, "{}", app.status);
    }

    #[test]
    fn alt_seta_volta_do_salto_e_nao_da_pagina_vizinha() {
        let mut app = com_a4();
        for _ in 0..4 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        assert_eq!(app.total_paginas(), 5);
        let _ = app.update(Msg::IrPagina(1));
        app.aberto.as_mut().unwrap().voltar.clear();
        let _ = app.update(Msg::IrPagina(5));
        let _ = app.update(Msg::Anterior);
        assert_eq!(app.pagina, 4);
        assert_eq!(app.aberto.as_ref().unwrap().voltar, [1], "só o salto conta, não a vizinha");
        let _ = app.update(Msg::Voltar(false));
        assert_eq!(app.pagina, 1, "volta para antes do salto, não para a vizinha");
        assert!(app.aberto.as_ref().unwrap().voltar.is_empty(), "voltar não vira salto novo");
        let _ = app.update(Msg::Voltar(false));
        assert_eq!((app.pagina, app.status.as_str()), (1, "Nenhum salto para voltar."));
        // Alt+→ desfaz o voltar, e o Alt+← volta de novo.
        let _ = app.update(Msg::Voltar(true));
        assert_eq!(app.pagina, 4);
        let _ = app.update(Msg::Voltar(false));
        assert_eq!(app.pagina, 1);
        // Salto novo apaga o caminho para a frente.
        let _ = app.update(Msg::IrPagina(5));
        let _ = app.update(Msg::Voltar(true));
        assert_eq!((app.pagina, app.status.as_str()), (5, "Nenhum salto para refazer."));
        // Página excluída depois do salto: pulada.
        app.aberto.as_mut().unwrap().voltar = vec![3, 9];
        let _ = app.update(Msg::Voltar(false));
        assert_eq!(app.pagina, 3);
    }

    #[test]
    fn marca_rapida_poe_varias_e_a_ferramenta_fica() {
        let mut app = com_a4();
        let marca = Ferramenta::Inserir(inserir::Insercao::Marca("•"));
        let _ = app.update(Msg::Ins(inserir::Ins::Ferramenta(inserir::Insercao::Marca("•"))));
        for x in [100.0, 200.0] {
            let p = Point::new(x, 150.0);
            let _ = app.update(Msg::Ins(inserir::Ins::Colocar { pagina: 1, a: p, b: p }));
            assert_eq!(app.ferramenta, marca, "continua marcando: {}", app.status);
        }
        let _ = app.update(Msg::Ins(inserir::Ins::Ferramenta(inserir::Insercao::Marca("data"))));
        let p = Point::new(100.0, 300.0);
        let _ = app.update(Msg::Ins(inserir::Ins::Colocar { pagina: 1, a: p, b: p }));
        let textos: Vec<String> = app.aberto.as_ref().unwrap().pdf.objetos(1).unwrap().into_iter()
            .filter_map(|o| match o.tipo { featherpdf_core::TipoObjeto::Texto { texto, .. } => Some(texto.trim().to_string()), _ => None }).collect();
        assert_eq!(textos.iter().filter(|t| *t == "•").count(), 2, "{textos:?}");
        assert!(textos.contains(&featherpdf_core::hoje()), "{textos:?}");
        assert!(app.ins.texto.is_none(), "sem caixa de texto aberta");
    }

    #[test]
    fn link_para_outro_arquivo_so_abre_pdf_que_existe() {
        let mut app = com_a4();
        let _ = app.update(Msg::Nav(navegar::Nv::Arquivo("/nao/existe/x.pdf".into(), 2)));
        assert!(app.status.starts_with("Não achei"), "{}", app.status);
        let _ = app.update(Msg::Nav(navegar::Nv::Arquivo("/usr/bin/sh".into(), 1)));
        assert!(app.status.contains("não é PDF"), "{}", app.status);
        assert!(app.depois_de_abrir.is_none());
    }

    #[test]
    fn link_para_destino_com_nome_em_outro_pdf() {
        use featherpdf_core::Destino as D;
        assert_eq!(navegar::destino_do_texto("a/b.pdf#Capítulo 2"), D::ArquivoNomeado("a/b.pdf".into(), "Capítulo 2".into()));
        assert_eq!(navegar::destino_do_texto("b.PDF#7"), D::Arquivo("b.PDF".into(), 7));
        assert_eq!(navegar::destino_do_texto("b.pdf#"), D::Arquivo("b.pdf".into(), 1));
        assert!(matches!(navegar::destino_do_texto("https://x.com/a.pdf#p"), D::Endereco(_)));
        // Aberto o outro arquivo, vai à página do nome; com outro arquivo na frente, nada acontece.
        let (mut app, _) = App::novo();
        let c = temporario("destino-nomeado");
        let mut pdf = featherpdf_io::criar_a4().unwrap();
        pdf.inserir_em_branco(2).unwrap();
        pdf.criar_destino_nomeado("fim", 2).unwrap();
        let bytes = pdf.serializar().unwrap();
        let pdf = DocumentoPdf::de_bytes(&bytes, Some(c.clone())).unwrap();
        let _ = app.update(Msg::Aberto(Ok((pdf, Visualizador::novo(bytes).unwrap()))));
        let _ = app.update(Msg::Nav(navegar::Nv::IrDestinoEm(PathBuf::from("/outro.pdf"), "fim".into())));
        assert_eq!(app.pagina, 1);
        let _ = app.update(Msg::Nav(navegar::Nv::IrDestinoEm(c.clone(), "fim".into())));
        assert_eq!(app.pagina, 2);
        let _ = app.update(Msg::Nav(navegar::Nv::IrDestinoEm(c, "sumiu".into())));
        assert!(app.status.contains("sumiu"), "{}", app.status);
    }

    #[test]
    fn resposta_de_busca_na_pasta_fechada_nao_volta() {
        let mut app = com_a4();
        let _ = app.update(Msg::Busca(busca::Busca::Abrir(false)));
        let _ = app.update(Msg::Busca(busca::Busca::Termo("x".into())));
        let pasta = std::env::temp_dir();
        let _ = app.update(Msg::Busca(busca::Busca::PastaEscolhida(Some(pasta.clone()))));
        let primeira = app.busca.pasta.as_ref().unwrap().pedido;
        let _ = app.update(Msg::Busca(busca::Busca::FecharPasta));
        let _ = app.update(Msg::Busca(busca::Busca::PastaEscolhida(Some(pasta))));
        let _ = app.update(Msg::Busca(busca::Busca::PastaLida(primeira, Default::default())));
        assert!(app.busca.pasta.as_ref().unwrap().resultado.is_none(), "a resposta da busca fechada não entra na nova");
    }

    #[test]
    fn giro_da_vista_volta_ao_reabrir() {
        let (mut app, _) = App::novo();
        let c = temporario("giro-lembrado");
        abrir_de(&mut app, &c);
        let _ = app.update(Msg::GirarVista(90));
        let _ = app.update(Msg::FecharGuia(app.ativa));
        assert!(app.aberto.is_none());
        abrir_de(&mut app, &c);
        assert_eq!(app.aberto.as_ref().unwrap().giro_vista, 90, "reabre deitado como foi deixado");
        assert_eq!(app.recentes.giro(&c), 90);
        // Trocar de aba e voltar mantém o giro.
        let _ = app.update(Msg::NovoA4);
        let _ = app.update(Msg::Guia(0));
        assert_eq!(app.aberto.as_ref().unwrap().giro_vista, 90, "a aba volta girada");
        // "Salvar como" leva o giro para o arquivo novo.
        let copia = temporario("giro-copia");
        let id = app.id_aberto().unwrap();
        let _ = app.update(Msg::Salvo(id, copia.clone(), false, Ok(())));
        assert_eq!(app.recentes.giro(&copia), 90);
    }

    #[test]
    fn fechar_e_salvar_grava_e_fecha() {
        let (mut app, _) = App::novo();
        let c = temporario("fechar-salvar");
        abrir_de(&mut app, &c);
        let _ = app.update(Msg::Pag(organizar::Pag::Duplicar));
        let _ = app.update(Msg::FecharGuia(app.ativa));
        let _ = app.update(Msg::FecharResposta(Some(true)));
        assert!(c.exists(), "gravou antes de fechar");
        assert!(app.aberto.is_none() && app.perguntar_fechar.is_none());
        let _ = std::fs::remove_file(&c);
    }

    #[test]
    fn comprimir_por_cima_maior_deixa_o_original() {
        let (mut app, _) = App::novo();
        let c = temporario("comprimir-maior");
        abrir_de(&mut app, &c);
        std::fs::write(&c, featherpdf_io::criar_a4().unwrap().serializar().unwrap()).unwrap();
        let antes = std::fs::read(&c).unwrap();
        let _ = app.update(Msg::Prot(proteger::Pr::AbrirComprimir));
        let maior = [antes.clone(), vec![b' '; 100]].concat();
        let _ = app.update(Msg::Prot(proteger::Pr::Pronto(Ok(maior), Some(c.clone()), "comprimido", None)));
        assert_eq!(std::fs::read(&c).unwrap(), antes);
        assert!(app.status.starts_with("Comprimido não ficou menor"), "{}", app.status);
        let _ = std::fs::remove_file(&c);
    }

    #[test]
    fn ctrl_s_nao_grava_por_cima_de_arquivo_mudado_por_fora() {
        let (mut app, _) = App::novo();
        let c = temporario("mudado-por-fora");
        abrir_de(&mut app, &c);
        // Dois Ctrl+S seguidos: a data gravada pelo próprio app não conta como mudança.
        for _ in 0..2 {
            let _ = app.update(Msg::Pag(organizar::Pag::Duplicar));
            let _ = app.update(Msg::Salvar);
            assert!(!app.aberto.as_ref().unwrap().pdf.modificado(), "{}", app.status);
        }
        // Outro programa grava o arquivo (com outra data).
        let de_fora = std::fs::read(&c).unwrap();
        std::fs::write(&c, &de_fora).unwrap();
        std::fs::File::options().write(true).open(&c).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(5)).unwrap();
        let _ = app.update(Msg::Pag(organizar::Pag::Duplicar));
        let _ = app.update(Msg::Salvar);
        assert!(app.status.starts_with("O arquivo mudou no disco"), "{}", app.status);
        assert!(app.aberto.as_ref().unwrap().pdf.modificado());
        assert_eq!(std::fs::read(&c).unwrap(), de_fora, "não gravou por cima");
        let _ = std::fs::remove_file(&c);
    }

    #[test]
    fn salvar_em_segundo_plano_nao_perde_edicao() {
        let (mut app, _) = App::novo();
        let c = temporario("segundo-plano");
        abrir_de(&mut app, &c);
        let _ = app.update(Msg::Pag(organizar::Pag::Duplicar));
        // Gravação em andamento (como a tarefa de verdade faria) e uma edição no meio dela.
        let id = app.id_aberto().unwrap();
        app.aberto.as_mut().unwrap().pdf.comecar_a_salvar();
        app.salvando = Some(id);
        let _ = app.update(Msg::FecharGuia(app.ativa));
        assert!(app.aberto.is_some() && app.perguntar_fechar.is_none(), "não fecha no meio da gravação");
        let _ = app.update(Msg::Pag(organizar::Pag::Duplicar));
        let _ = app.update(Msg::Salvo(id, c.clone(), false, Ok(())));
        let pdf = &app.aberto.as_ref().unwrap().pdf;
        assert!(pdf.modificado(), "a edição feita durante a gravação continua por salvar");
        assert_eq!(pdf.origem(), Some(c.as_path()));
        // Falhou: volta a ter alterações por salvar.
        app.aberto.as_mut().unwrap().pdf.comecar_a_salvar();
        app.salvando = Some(id);
        let _ = app.update(Msg::Salvo(id, c.clone(), false, Err((false, "disco cheio".into()))));
        assert!(app.aberto.as_ref().unwrap().pdf.modificado() && app.salvando.is_none());
        assert_eq!(app.status, "disco cheio");
    }

    #[test]
    fn desfazer_depois_de_salvar_continua_modificado() {
        let (mut app, _) = App::novo();
        let c = temporario("desfazer");
        abrir_de(&mut app, &c);
        let _ = app.update(Msg::Pag(organizar::Pag::Duplicar));
        let _ = app.update(Msg::Salvar);
        assert!(c.exists());
        assert!(!app.aberto.as_ref().unwrap().pdf.modificado());
        let _ = app.update(Msg::Desfazer);
        assert!(app.aberto.as_ref().unwrap().pdf.modificado());
        let _ = std::fs::remove_file(&c);
    }

    #[test]
    fn desfazer_tem_teto_de_passos_e_passo_sem_mudanca_nao_pesa() {
        let pdf = com_a4().aberto.unwrap().pdf;
        let mut app = com_a4();
        for _ in 0..LIMITE_DESFAZER + 3 { app.guardar_desfazer(pdf.clone()); }
        assert_eq!(app.historico.len(), LIMITE_DESFAZER);
        assert!(app.historico.peso() < pdf.peso_na_memoria() * 2, "passo igual ao seguinte não pesa");
    }

    #[test]
    fn desfazer_depois_de_salvar_como_nao_volta_ao_original() {
        let (mut app, _) = App::novo();
        let (original, copia) = (temporario("original"), temporario("copia"));
        abrir_de(&mut app, &original);
        let _ = app.update(Msg::Pag(organizar::Pag::Duplicar));
        let id = app.id_aberto().unwrap();
        let _ = app.update(Msg::DestinoEscolhido(id, Some(copia.clone())));
        let _ = app.update(Msg::Desfazer);
        assert_eq!(app.aberto.as_ref().unwrap().pdf.origem(), Some(copia.as_path()), "o Ctrl+S seguinte grava na cópia");
        let _ = std::fs::remove_file(&copia);
    }

    #[test]
    fn capa_do_recente_e_a_pagina_um_na_altura_pedida() {
        let pasta = std::env::temp_dir().join(format!("featherpdf-capa-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("a.pdf");
        std::fs::write(&arquivo, featherpdf_io::criar_a4().unwrap().serializar().unwrap()).unwrap();
        let r = inicio::capa(&arquivo, 1, 150.0).unwrap();
        assert!((149..=151).contains(&r.altura) && r.largura < r.altura, "{}x{}", r.largura, r.altura);
        assert!(inicio::capa(&pasta.join("nao-existe.pdf"), 1, 150.0).is_err());
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn apresentacao_entra_passa_pagina_e_volta_como_estava() {
        let mut app = com_a4();
        let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco));
        app.disposicao = Disposicao::DuasPaginas;
        let zoom = app.zoom;
        let _ = app.update(Msg::Apresentar);
        assert!(app.leitura && app.disposicao == Disposicao::UmaPagina);
        let _ = app.update(Msg::IrPagina(1));
        let _ = app.update(Msg::Proxima);
        assert_eq!(app.pagina, 2);
        let _ = app.update(Msg::Apresentar);
        assert!(app.apresentacao.is_none() && !app.leitura);
        assert_eq!((app.zoom, app.disposicao), (zoom, Disposicao::DuasPaginas));
    }

    #[test]
    fn mesmo_arquivo_nao_abre_em_duas_abas() {
        let (mut app, _) = App::novo();
        let c = temporario("duas-abas");
        abrir_de(&mut app, &c);
        let _ = app.update(Msg::NovoA4);
        assert_eq!(app.guias.len(), 2);
        abrir_de(&mut app, &c);
        assert_eq!(app.guias.len(), 2, "não abre aba nova");
        assert_eq!(app.aberto.as_ref().unwrap().pdf.origem(), Some(c.as_path()), "vai para a aba que já tinha o arquivo");
    }

    #[test]
    fn area_pesquisavel_duas_vezes_grava_uma_camada() {
        let mut app = com_a4();
        app.regiao.lida = Some((1, vec![("Certidão".into(), [0.1, 0.1, 0.4, 0.13])], 0));
        app.regiao.quando = (app.id_aberto().unwrap(), app.scripts.rodada);
        let _ = app.update(Msg::Regiao(regiao::Rr::Pesquisavel));
        let _ = app.update(Msg::Regiao(regiao::Rr::Pesquisavel));
        assert_eq!(app.historico.len(), 1, "o segundo clique não soma outra camada");
        let _ = app.update(Msg::Desfazer);
        assert!(!app.regiao.pesquisavel, "depois do Ctrl+Z dá para tornar pesquisável de novo");
    }

    #[test]
    fn area_lida_em_outro_documento_nao_vira_texto() {
        let mut app = com_a4();
        app.regiao.lida = Some((1, vec![("Certidão".into(), [0.1, 0.1, 0.4, 0.13])], 0));
        app.regiao.quando = (app.id_aberto().unwrap() + 1, app.scripts.rodada);
        let _ = app.update(Msg::Regiao(regiao::Rr::Pesquisavel));
        assert!(app.historico.is_empty(), "leitura de outra aba não entra neste documento");
    }

    #[test]
    fn tirar_senha_entra_no_desfazer() {
        let mut app = com_a4();
        let _ = app.update(Msg::Prot(proteger::Pr::TirarSenha));
        assert_eq!(app.historico.len(), 1);
    }

    #[test]
    fn tirar_restricoes_pede_a_senha_do_dono() {
        let mut app = com_a4();
        let perm = featherpdf_core::Permissoes { imprimir: false, alta_qualidade: false, copiar: false, preencher: false, comentar: false, editar: false, montar: false, leitor_de_tela: true };
        let p = featherpdf_core::Protecao { senha_abrir: String::new(), limitar: Some((perm, "dono".into())), aes256: true };
        let bytes = app.aberto.as_ref().unwrap().pdf.protegido(&p).unwrap();
        app.aberto.as_mut().unwrap().pdf = DocumentoPdf::de_bytes(&bytes, None).unwrap();
        let _ = app.update(Msg::Prot(proteger::Pr::AbrirSenha));
        let _ = app.update(Msg::Prot(proteger::Pr::TirarSenha));
        assert!(app.historico.is_empty() && app.aberto.as_ref().unwrap().pdf.tem_senha(), "sem a senha do dono nada sai");
        let _ = app.update(Msg::Prot(proteger::Pr::Campo(proteger::Campo::DonoAtual, "dono".into())));
        let _ = app.update(Msg::Prot(proteger::Pr::TirarSenha));
        assert!(!app.aberto.as_ref().unwrap().pdf.tem_senha());
    }

    #[test]
    fn destino_de_outra_aba_e_ignorado() {
        let mut app = com_a4();
        let primeiro = app.id_aberto().unwrap();
        let _ = app.update(Msg::NovoA4);
        let c = temporario("outra-aba");
        let _ = app.update(Msg::DestinoEscolhido(primeiro, Some(c.clone())));
        assert!(!c.exists());
        let _ = app.update(Msg::DestinoEscolhido(app.id_aberto().unwrap(), Some(c.clone())));
        assert!(c.exists());
        let _ = std::fs::remove_file(&c);
    }

    #[test]
    fn fechar_a_ultima_aba_solta_o_que_era_do_documento() {
        let mut app = com_a4();
        app.ler_objetos_sempre(&[1]);
        app.org.miniaturas.insert(1, Image::from_rgba(1, 1, vec![0; 4]).unwrap());
        app.fundos.insert(1, Image::from_rgba(1, 1, vec![0; 4]).unwrap());
        app.fechar_pendente = Some(0); // o A4 novo conta como não salvo: fecha sem perguntar
        let _ = app.update(Msg::FecharGuia(0));
        assert!(app.aberto.is_none());
        assert!(app.objetos.is_empty() && app.org.miniaturas.is_empty() && app.fundos.is_empty() && app.desenhadas.is_empty());
    }

    #[test]
    fn rolar_nao_joga_fora_a_pagina_da_folga() {
        let mut app = com_a4();
        for _ in 0..4 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        app.viewport = Some((0.0, 1000.0, 900.0));
        app.pagina = 1;
        let perto: Vec<u32> = app.perto_da_tela().iter().map(|p| p.0).collect();
        assert!(perto.contains(&3) && !perto.contains(&5), "{perto:?}");
        for p in 1..=5 {
            let d = Desenho { imagem: Image::from_rgba(1, 1, vec![0; 4]).unwrap(), largura: 1, altura: 1, geracao: app.geracao, escala: 1.0, trecho: None };
            app.desenhadas.insert(p, d);
        }
        app.soltar_longe();
        let mut ficou: Vec<u32> = app.desenhadas.keys().copied().collect();
        ficou.sort();
        assert_eq!(ficou, perto);
    }

    #[test]
    fn alteracao_nova_rearma_o_aviso_de_fechar() {
        let mut app = com_a4();
        let _ = app.update(Msg::NovoA4);
        let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco));
        let _ = app.update(Msg::FecharGuia(1));
        let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco));
        // Depois da alteração, o segundo × volta a só avisar.
        let _ = app.update(Msg::FecharGuia(1));
        assert_eq!(app.guias.len(), 2);
    }

    /// Campo de /proc/self/status ("VmRSS:", "VmHWM:") em MB.
    fn mb_do_processo(nome: &str) -> u64 {
        std::fs::read_to_string("/proc/self/status").ok()
            .and_then(|s| s.lines().find(|l| l.starts_with(nome)).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()))
            .unwrap_or(0) / 1024
    }

    /// Rola de cima a baixo em passos de meia tela, desenhando o que o app pediria.
    fn rolar_desenhando(app: &mut App) {
        let fim = app.posicoes().last().map_or(0.0, |(_, r)| r.y + r.height);
        let mut topo = 0.0;
        while topo < fim {
            app.viewport = Some((topo, 1000.0, 900.0));
            app.soltar_longe();
            let escala = (app.zoom * app.escala_tela).clamp(0.1, 16.0);
            for (p, _) in app.perto_da_tela() {
                if app.desenhadas.contains_key(&p) { continue; }
                let a = app.aberto.as_ref().unwrap();
                let (l, h) = a.tamanhos[p as usize - 1];
                if l * escala * h * escala > LIMITE_INTEIRA { continue; }
                let resultado = a.vis.desenhar(p, escala);
                let geracao = app.geracao;
                let _ = app.update(Msg::Desenhada { geracao, pagina: p, escala, trecho: None, resultado });
            }
            topo += 450.0;
        }
    }

    /// 300 páginas com 30 linhas de texto e uma foto em cada.
    fn pdf_de_300_paginas() -> DocumentoPdf {
        // Cada linha é uma caixa de texto (`inserir_texto`): antes de 16/12 cada uma criava a sua fonte.
        let mut pdf = featherpdf_io::criar_a4().unwrap();
        for p in 1..=300u32 {
            if p > 1 { pdf.inserir_em_branco(p).unwrap(); }
            for l in 0..30 {
                pdf.inserir_texto(p, 60.0, 780.0 - 14.0 * l as f32, &format!("Página {p}, linha {l}: texto de contrato com cláusulas e valores."), 10.0, false, [0.0; 3]).unwrap();
            }
            // Foto 320×240 diferente em cada página, em faixas (comprime bem: o arquivo fica pequeno no disco).
            let rgb: Vec<u8> = (0..240u32).flat_map(|y| (0..320u32).flat_map(move |x| [(x / 40 * 30 + p) as u8, (y / 30 * 30) as u8, (p * 7) as u8])).collect();
            pdf.inserir_imagem(p, [60.0, 60.0, 380.0, 300.0], featherpdf_core::ImagemNova::Pixels { largura: 320, altura: 240, rgb, alfa: None }).unwrap();
        }
        pdf
    }

    /// `cargo test --profile medir -p featherpdf-pelicano medir_paineis -- --ignored --nocapture`: quanto custa um quadro
    /// com 20 e com 1000 páginas, em cada painel que tem uma linha por página ou marcador. `FEATHERPDF_FOTOS=pasta` guarda as telas.
    #[test]
    #[ignore]
    fn medir_paineis() {
        use pelicano::App as _;
        for paginas in [20u32, 1000] {
            let (mut app, _) = App::novo();
            let mut pdf = featherpdf_io::criar_a4().unwrap();
            for n in 2..=paginas { pdf.inserir_em_branco(n).unwrap(); }
            let vis = Visualizador::novo(pdf.serializar().unwrap()).unwrap();
            let _ = app.update(Msg::Aberto(Ok((pdf, vis))));
            app.navegacao.marcadores = (0..paginas * 2).map(|i| featherpdf_core::Marcador {
                nivel: 1 + (i % 3) as usize, titulo: format!("Capítulo {i} com um título de tamanho normal"), pagina: i / 2 + 1, topo: None }).collect();
            let mut desenho = Renderer::new();
            let mut medir = |app: &App, nome: &str| {
                let mut tempos: Vec<f64> = (0..7).map(|i| {
                    let t = Instant::now();
                    let png = capture(&app.view(), Size::new(1400.0, 850.0), 1.0, &app.theme(), &mut desenho, None);
                    let gasto = t.elapsed().as_secs_f64() * 1e3;
                    if let (0, Ok(d)) = (i, std::env::var("FEATHERPDF_FOTOS")) { std::fs::write(format!("{d}/{paginas} {nome}.png"), png).unwrap(); }
                    gasto
                }).collect();
                tempos.sort_by(f64::total_cmp);
                println!("{paginas} páginas: {nome}: {:.1} ms", tempos[3]);
            };
            app.painel = None;
            medir(&app, "sem painel");
            for (nome, p) in [("miniaturas", Painel::Miniaturas), ("marcadores", Painel::Marcadores)] {
                app.painel = Some(p);
                medir(&app, nome);
            }
            app.painel = None;
            app.aba = Aba::Paginas;
            medir(&app, "organizador");
        }
    }

    /// O tamanho da janela (`inserir::observar`) é um só para o processo: um teste por vez mexe nele.
    static JANELA_DE_TESTE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn os_botoes_dos_dialogos_cabem_na_janela_minima() {
        use pelicano::App as _;
        let _vez = JANELA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        let janela = Size::new(760.0, 480.0);
        inserir::observar(&pelicano::Event::Resized(janela));
        for (msg, botao) in [(Msg::Prop(propriedades::Pp::Abrir), "Gravar"), (Msg::Prot(proteger::Pr::AbrirSenha), "Proteger e salvar cópia"),
            (Msg::Prot(proteger::Pr::AbrirComprimir), "Comprimir")] {
            let mut app = com_a4();
            let _ = app.update(msg);
            let (mut r, st, tema) = (Renderer::new(), pelicano::States::default(), app.theme());
            r.begin(janela, 1.0, tema.background);
            let el = app.view();
            let no = pelicano::layout(&el, janela, &mut r, &st, &tema);
            let arvore = pelicano::access_tree(&el, &no, &mut r, &st, &tema, "");
            // O último com esse nome é o do diálogo (a faixa atrás também tem um "Comprimir").
            let b = arvore.nodes.iter().rev().find(|(_, n)| n.label() == Some(tr(botao))).and_then(|(_, n)| n.bounds()).expect(botao);
            assert!(b.y1 <= 480.0, "{botao}: {b:?}");
        }
        inserir::observar(&pelicano::Event::Resized(Size::new(0.0, 0.0)));
    }

    #[test]
    fn grupo_recolhido_fecha_depois_da_acao_e_fica_no_ajuste() {
        let mut app = com_a4();
        let _ = app.update(Msg::GrupoAbrir(Some(2)));
        let _ = app.update(Msg::DoGrupo(Box::new(Msg::ZoomMais)));
        assert_eq!(app.grupo_aberto, Some(2));
        let _ = app.update(Msg::DoGrupo(Box::new(Msg::AjustarLargura)));
        assert_eq!(app.grupo_aberto, None);
        let _ = app.update(Msg::GrupoAbrir(Some(2)));
        let _ = app.update(Msg::Escape);
        assert_eq!(app.grupo_aberto, None);
    }

    /// Na janela mínima nada das abas da faixa e dos painéis sai pelos lados. `FEATHERPDF_FOTOS=pasta` guarda as telas.
    #[test]
    fn abas_e_paineis_cabem_na_janela_minima() {
        use pelicano::App as _;
        use Painel::*;
        let janela = Size::new(760.0, 480.0);
        let abas = [Aba::Inicio, Aba::Paginas, Aba::Editar, Aba::Comentar, Aba::Formularios, Aba::Medir, Aba::Proteger, Aba::Converter, Aba::Exibir];
        let paineis = [Miniaturas, Marcadores, Links, Camadas, Anexos, Texto, Medidas, Tarja, Assinar, Assinaturas, Paginas, Marcas, Sanitizar,
            Preflight, Imagem, RegrasCampos, Versoes, Comparar, Regiao, Reconhecer, Scripts, Equacao, Tabelas, Comentarios];
        let _vez = JANELA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
        inserir::observar(&pelicano::Event::Resized(janela));
        // Cada aba com a faixa fechada e com cada grupo aberto por baixo dela.
        let telas = abas.iter().flat_map(|a| (0..9).map(|g: usize| (*a, None, g.checked_sub(1)))).chain(paineis.iter().map(|p| (Aba::Inicio, Some(*p), None)));
        let mut fora = Vec::new();
        for (aba, painel, grupo) in telas {
            let mut app = com_a4();
            app.aberto.as_mut().unwrap().pdf.anotar(1, &featherpdf_core::AnotacaoNova::Nota { ponto: (40.0, 700.0), texto: "Conferir o valor".into() }, "Ana").unwrap();
            app.aba = aba;
            app.painel = painel;
            // O lugar do botão do grupo é o do último desenho: a aba fechada, que vem antes.
            app.grupo_aberto = grupo;
            let nome = painel.map_or(format!("aba {aba:?}{}", grupo.map_or(String::new(), |g| format!(" grupo {g}"))), |p| format!("painel {p:?}"));
            let (mut r, st, tema) = (Renderer::new(), pelicano::States::default(), app.theme());
            r.begin(janela, 1.0, tema.background);
            let el = app.view();
            let no = pelicano::layout(&el, janela, &mut r, &st, &tema);
            for (_, n) in &pelicano::access_tree(&el, &no, &mut r, &st, &tema, "").nodes {
                let (Some(rotulo), Some(b)) = (n.label(), n.bounds()) else { continue };
                if b.x0 < -1.0 || b.x1 > f64::from(janela.width) + 1.0 { fora.push(format!("{nome}: {rotulo:?} {:.0}-{:.0}", b.x0, b.x1)); }
            }
            if let Ok(d) = std::env::var("FEATHERPDF_FOTOS") {
                std::fs::write(format!("{d}/{nome}.png"), capture(&el, janela, 1.0, &tema, &mut Renderer::new(), None)).unwrap();
            }
        }
        inserir::observar(&pelicano::Event::Resized(Size::new(0.0, 0.0)));
        assert!(fora.is_empty(), "{}", fora.join("\n"));
    }

    #[test]
    fn painel_de_comentarios_mostra_em_lotes() {
        use pelicano::App as _;
        let mut app = com_a4();
        let pdf = &mut app.aberto.as_mut().unwrap().pdf;
        for i in 0..230 {
            pdf.anotar(1, &featherpdf_core::AnotacaoNova::Nota { ponto: (40.0, 700.0), texto: format!("nota {i}") }, "Ana").unwrap();
        }
        app.painel = Some(Painel::Comentarios);
        let cartoes = |app: &App| {
            let (mut r, st, tema, janela) = (Renderer::new(), pelicano::States::default(), app.theme(), Size::new(1400.0, 60000.0));
            r.begin(janela, 1.0, tema.background);
            let el = app.view();
            let no = pelicano::layout(&el, janela, &mut r, &st, &tema);
            let arvore = pelicano::access_tree(&el, &no, &mut r, &st, &tema, "");
            arvore.nodes.iter().filter(|(_, n)| n.label() == Some(tr("Responder"))).count()
        };
        assert_eq!(cartoes(&app), 100);
        let _ = app.update(Msg::Rev(revisao::Rv::MostrarMais));
        assert_eq!(cartoes(&app), 200);
        let _ = app.update(Msg::Rev(revisao::Rv::MostrarMais));
        assert_eq!(cartoes(&app), 230);
        // Trocar o filtro volta ao começo.
        let _ = app.update(Msg::Rev(revisao::Rv::Filtro("nota".into())));
        assert_eq!(cartoes(&app), 100);
    }

    /// `FEATHERPDF_FOTOS=pasta cargo test -p featherpdf-pelicano fotografar_paineis -- --ignored`: uma imagem de cada painel da
    /// direita, na largura de fábrica, para procurar vão, texto cortado e botão fora da borda.
    #[test]
    #[ignore]
    fn fotografar_paineis() {
        use pelicano::App as _;
        use Painel::*;
        let pasta = std::env::var("FEATHERPDF_FOTOS").expect("FEATHERPDF_FOTOS");
        for p in [Miniaturas, Marcadores, Links, Camadas, Anexos, Texto, Medidas, Tarja, Assinar, Assinaturas, Paginas, Marcas, Sanitizar,
            Preflight, Imagem, RegrasCampos, Versoes, Comparar, Regiao, Reconhecer, Scripts, Equacao, Tabelas, Comentarios] {
            let mut app = com_a4();
            for i in 0..5 {
                app.aberto.as_mut().unwrap().pdf.anotar(1, &featherpdf_core::AnotacaoNova::Nota { ponto: (40.0, 700.0), texto: format!("nota {i}") }, "Ana").unwrap();
            }
            app.painel = Some(p);
            let png = capture(&app.view(), Size::new(1280.0, 800.0), 1.0, &app.theme(), &mut Renderer::new(), None);
            std::fs::write(format!("{pasta}/{p:?}.png"), png).unwrap();
        }
    }

    /// Como `medir_paineis`: quanto custa um quadro do painel Comentários (20 por página, metade com resposta).
    #[test]
    #[ignore]
    fn medir_comentarios() {
        use pelicano::App as _;
        for paginas in [3u32, 100] {
            let (mut app, _) = App::novo();
            let mut pdf = featherpdf_io::criar_a4().unwrap();
            for n in 2..=paginas { pdf.inserir_em_branco(n).unwrap(); }
            for p in 1..=paginas {
                for i in 0..20 {
                    pdf.anotar(p, &featherpdf_core::AnotacaoNova::Nota { ponto: (40.0, 800.0 - i as f32 * 35.0), texto: format!("Conferir o valor da cláusula {i} da página {p}") }, "Ana").unwrap();
                }
                for i in 0..10 { pdf.responder(p, i, "Conferido com o contrato", "Bia").unwrap(); }
            }
            let vis = Visualizador::novo(pdf.serializar().unwrap()).unwrap();
            let _ = app.update(Msg::Aberto(Ok((pdf, vis))));
            let mut desenho = Renderer::new();
            let meio = |nome: &str, f: &mut dyn FnMut(usize)| {
                let mut tempos: Vec<f64> = (0..7).map(|i| { let t = Instant::now(); f(i); t.elapsed().as_secs_f64() * 1e3 }).collect();
                tempos.sort_by(f64::total_cmp);
                println!("{} comentários: {nome}: {:.1} ms", paginas * 20, tempos[3]);
            };
            meio("só ler as anotações", &mut |_| { std::hint::black_box(app.aberto.as_ref().unwrap().pdf.anotacoes()); });
            for (nome, p) in [("sem painel", None), ("comentários", Some(Painel::Comentarios))] {
                app.painel = p;
                meio(&format!("{nome}, montar"), &mut |_| { std::hint::black_box(app.view()); });
                meio(&format!("{nome}, quadro"), &mut |i| {
                    let png = capture(&app.view(), Size::new(1400.0, 850.0), 1.0, &app.theme(), &mut desenho, None);
                    if let (0, Ok(d)) = (i, std::env::var("FEATHERPDF_FOTOS")) { std::fs::write(format!("{d}/{} {nome}.png", paginas * 20), png).unwrap(); }
                });
            }
        }
    }

    /// `cargo test -p featherpdf-pelicano medir_recuperacao -- --ignored --nocapture`: quanto custa cada minuto parado com um
    /// PDF de 300 páginas alterado: a parte na thread da janela, a parte em fundo e o que vai para o disco.
    #[test]
    #[ignore]
    fn medir_recuperacao() {
        let (mut app, _) = App::novo();
        let pdf = pdf_de_300_paginas();
        let vis = Visualizador::novo(pdf.serializar().unwrap()).unwrap();
        let _ = app.update(Msg::Aberto(Ok((pdf, vis))));
        let _ = app.update(Msg::Girar(90));
        let pasta = std::env::temp_dir().join(format!("featherpdf-medir-recuperacao-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        for minuto in 1..=4 {
            let t = Instant::now();
            let _ = app.update(Msg::Recuperar);
            let janela = t.elapsed();
            let (t, mut disco) = (Instant::now(), 0);
            if app.recuperando {
                recuperacao::gravar_em(&pasta, app.alterados().map(|(id, p)| (id, p.clone())).collect()).unwrap();
                disco = std::fs::read_dir(&pasta).unwrap().flatten().map(|e| e.metadata().unwrap().len()).sum::<u64>() / 1024;
                let estado = (app.scripts.rodada, app.alterados().map(|(id, _)| id).collect());
                let _ = app.update(Msg::RecuperacaoGravada(Some(estado)));
            }
            println!("minuto {minuto}: janela {:.1} ms, fundo {:.0} ms, {disco} KB gravados", janela.as_secs_f64() * 1e3, t.elapsed().as_secs_f64() * 1e3);
        }
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// `cargo test -p featherpdf-pelicano medir_300_paginas -- --ignored --nocapture`: RAM de um PDF de 300 páginas com
    /// texto e uma foto em cada (gerado aqui, apagado no fim), separando o lopdf, o hayro e o que é do app.
    #[test]
    #[ignore]
    fn medir_300_paginas() {
        alocador::configurar();
        let rss = || { alocador::devolver(); mb_do_processo("VmRSS:") as i64 };
        let mut pdf = pdf_de_300_paginas();
        let caminho = std::env::temp_dir().join(format!("featherpdf-medir-300-{}.pdf", std::process::id()));
        featherpdf_io::salvar_como(&mut pdf, &caminho).unwrap();
        let bytes = std::fs::read(&caminho).unwrap();
        let (disco, fontes) = (bytes.len() / 1024, bytes.windows(9).filter(|j| j == b"/BaseFont").count());
        drop(pdf);
        let (mut app, _) = App::novo();
        let base = rss();
        let pdf = featherpdf_io::abrir_com_senha(&caminho, None).unwrap();
        let lopdf = rss() - base;
        let peso = pdf.peso_na_memoria() / (1 << 20);
        let vis = Visualizador::do_arquivo(&caminho, pdf.total_paginas()).unwrap_or_else(|| Visualizador::novo(pdf.serializar().unwrap()).unwrap());
        let hayro = rss() - base - lopdf;
        let _ = app.update(Msg::Aberto(Ok((pdf, vis))));
        let aberto = rss() - base;
        app.zoom = 1.0;
        rolar_desenhando(&mut app);
        let rolado = rss() - base;
        let desenhos = app.desenhadas.len();
        let bitmaps = app.desenhadas.values().map(|d| (d.largura * d.altura * 4) as usize).sum::<usize>() >> 20;
        Visualizador::liberar_imagens();
        let sem_cache = rss() - base;
        // Uma cópia do documento do lopdf, como a que cada passo do Ctrl+Z guarda.
        let copia = app.aberto.as_ref().unwrap().pdf.clone();
        let uma_copia = rss() - base - sem_cache;
        drop(copia);
        for _ in 0..5 { let _ = app.update(Msg::Pag(organizar::Pag::InserirBranco)); }
        assert!(app.pode_desfazer() && app.total_paginas() == 305);
        let editado = rss() - base;
        println!("PDF de 300 páginas ({disco} KB no disco, {fontes} fontes, peso estimado {peso} MB); MB acima do app vazio ({base} MB):");
        println!("| Etapa | RSS | Diferença |\n|---|---|---|");
        println!("| lopdf lê o arquivo | {lopdf} | +{lopdf} |\n| hayro prepara | {} | +{hayro} |", lopdf + hayro);
        println!("| aberto no app | {aberto} | {:+} |", aberto - lopdf - hayro);
        println!("| rolado até o fim, 100% ({desenhos} desenhos guardados, {bitmaps} MB) | {rolado} | {:+} |", rolado - aberto);
        println!("| esvaziado o cache de imagens do hayro | {sem_cache} | {:+} |", sem_cache - rolado);
        println!("| 5 edições com Ctrl+Z ({} cópias no histórico) | {editado} | {:+} |", app.historico.len(), editado - sem_cache);
        println!("Uma cópia do documento (clone do lopdf): {uma_copia:+} MB; o histórico todo pesa {} MB.",
            app.historico.peso() >> 20);
        let agora = app.aberto.as_ref().unwrap().pdf.clone();
        let t = Instant::now();
        app.guardar_desfazer(agora);
        println!("Guardar um passo do Ctrl+Z: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        let _ = std::fs::remove_file(&caminho);
    }

    /// `FEATHERPDF_MEDIR=arquivo.pdf cargo test --release -p featherpdf-pelicano medir_sessao -- --ignored --nocapture`:
    /// tempo e memória (RSS e pico de cada etapa) de abrir, rolar o documento todo, zoom, miniaturas, busca, salvar e juntar.
    /// Os desenhos são feitos na hora, no lugar das tarefas do app; não conta a memória da placa de vídeo.
    #[test]
    #[ignore]
    fn medir_sessao() {
        let caminho = PathBuf::from(std::env::var("FEATHERPDF_MEDIR").expect("FEATHERPDF_MEDIR=arquivo.pdf"));
        alocador::configurar();
        let campo = mb_do_processo;
        // Zera o pico (VmHWM) para cada etapa ter o seu.
        let zerar_pico = || { let _ = std::fs::write("/proc/self/clear_refs", "5"); };
        let etapa = |nome: &str, t: Instant| {
            alocador::devolver();
            println!("| {nome} | {:.0} ms | {} MB | {} MB |", t.elapsed().as_secs_f64() * 1000.0, campo("VmHWM:"), campo("VmRSS:"));
            zerar_pico();
        };
        println!("| Etapa | Tempo | Pico | Depois |\n|---|---|---|---|");
        zerar_pico();
        let t = Instant::now();
        let (mut app, _) = App::novo();
        etapa("app sem documento", t);
        let t = Instant::now();
        let pdf = featherpdf_io::abrir_com_senha(&caminho, None).unwrap();
        let vis = Visualizador::do_arquivo(&caminho, pdf.total_paginas()).unwrap_or_else(|| Visualizador::novo(pdf.serializar().unwrap()).unwrap());
        let _ = app.update(Msg::Aberto(Ok((pdf, vis))));
        etapa(&format!("abrir ({} páginas)", app.total_paginas()), t);
        let rolar = rolar_desenhando;
        app.zoom = 1.0;
        let t = Instant::now();
        rolar(&mut app);
        etapa(&format!("rolar tudo a 100% ({} na memória)", app.desenhadas.len()), t);
        let _ = app.update(Msg::Zoom(2.0));
        while app.zoom_animado.is_some() { let _ = app.update(Msg::ZoomQuadro); }
        let t = Instant::now();
        rolar(&mut app);
        etapa(&format!("rolar tudo a 200% ({} na memória)", app.desenhadas.len()), t);
        let _ = app.update(Msg::Zoom(1.0));
        while app.zoom_animado.is_some() { let _ = app.update(Msg::ZoomQuadro); }
        // Miniaturas: a aba Páginas rolada de cima a baixo.
        let t = Instant::now();
        let _ = app.update(Msg::MudarAba(Aba::Paginas));
        let total = app.total_paginas();
        let mut topo = 0.0;
        loop {
            app.org.vista = Some((topo, 1000.0, 900.0));
            let _ = app.pedir_miniaturas();
            let pedidas: Vec<u32> = app.org.pedidas.drain().collect();
            let a = app.aberto.as_ref().unwrap();
            let feitas: Vec<_> = pedidas.into_iter().map(|p| {
                let (l, h) = a.tamanhos[p as usize - 1];
                (p, a.vis.desenhar(p, ((128.0 / l).min(172.0 / h) * app.escala_tela).clamp(0.1, 4.0)))
            }).collect();
            for (p, r) in feitas { if let Ok(r) = r { app.org.miniaturas.insert(p, compat::imagem_rgba(r.largura, r.altura, r.rgba)); } }
            if app.org.miniaturas.contains_key(&total) { break; }
            topo += 900.0;
        }
        etapa(&format!("miniaturas de todas ({} na memória)", app.org.miniaturas.len()), t);
        let t = Instant::now();
        let _ = app.update(Msg::MudarAba(Aba::Inicio));
        etapa(&format!("sair da aba Páginas ({} miniaturas na memória)", app.org.miniaturas.len()), t);
        let t = Instant::now();
        let _ = app.update(Msg::Busca(busca::Busca::Abrir(false)));
        let _ = app.update(Msg::Busca(busca::Busca::Termo("de".into())));
        etapa(&format!("buscar \"de\" ({} achados)", app.busca.achados.len()), t);
        let _ = app.update(Msg::Busca(busca::Busca::Fechar));
        let t = Instant::now();
        app.soltar_longe();
        etapa("fechar a busca", t);
        let destino = std::env::temp_dir().join("featherpdf-medir.pdf");
        let t = Instant::now();
        featherpdf_io::salvar_como(&mut app.aberto.as_mut().unwrap().pdf, &destino).unwrap();
        etapa("salvar como", t);
        let t = Instant::now();
        let junto = juntar::juntar_arquivos(&[caminho.clone(), caminho.clone()]).unwrap();
        let n = junto.total_paginas();
        drop(junto);
        etapa(&format!("juntar duas cópias ({n} páginas)"), t);
        let t = Instant::now();
        let _ = app.update(Msg::FecharGuia(app.ativa));
        etapa("fechar o documento", t);
        let _ = std::fs::remove_file(destino);
    }

    /// `FEATHERPDF_CAPTURA=tela.png cargo test -p featherpdf-pelicano captura -- --ignored`: a janela em PNG, sem abrir janela.
    /// `FEATHERPDF_CAPTURA_ABAS=1` também grava uma imagem por aba da faixa (tela-1.png, tela-2.png…).
    #[test]
    #[ignore]
    fn captura() {
        use pelicano::App as _;
        let destino = std::env::var("FEATHERPDF_CAPTURA").expect("FEATHERPDF_CAPTURA=caminho.png");
        // `FEATHERPDF_CAPTURA_IDIOMA=en-US`: a tela no outro idioma.
        if let Ok(i) = std::env::var("FEATHERPDF_CAPTURA_IDIOMA") { idioma::forcar(&i); }
        // `FEATHERPDF_CAPTURA_PDF=arquivo.pdf`: abre esse PDF (como o app abre) em vez do A4 em branco.
        let mut app = match std::env::var_os("FEATHERPDF_CAPTURA_PDF").map(PathBuf::from) {
            Some(caminho) => {
                let (mut app, _) = App::novo();
                // Imagem e .txt viram PDF como no app (`juntar::documento_de_arquivo`).
                let convertido = juntar::vira_pdf(&caminho);
                let pdf = if convertido { juntar::documento_de_arquivo(&caminho).unwrap() } else { featherpdf_io::abrir_com_senha(&caminho, None).unwrap() };
                let mapeado = (!convertido).then(|| Visualizador::do_arquivo(&caminho, pdf.total_paginas())).flatten();
                let vis = mapeado.unwrap_or_else(|| Visualizador::novo(pdf.serializar().unwrap()).unwrap());
                let _ = app.update(Msg::Aberto(Ok((pdf, vis))));
                app
            }
            // `FEATHERPDF_CAPTURA_INICIO=1`: a tela inicial, sem documento.
            None if std::env::var_os("FEATHERPDF_CAPTURA_INICIO").is_some() => App::novo().0,
            None => com_a4(),
        };
        app.viewport = Some((0.0, 1000.0, 640.0));
        app.faixa_aberta = true; // a faixa recolhida da configuração do usuário não vale para a foto
        // `FEATHERPDF_CAPTURA_ESCURO=1`: tema escuro; `FEATHERPDF_CAPTURA_PAGINA_ESCURA=1`: página escura.
        if std::env::var_os("FEATHERPDF_CAPTURA_ESCURO").is_some() { tema::definir_tema(true, ACENTO_PDF); app.tema_escuro = true; }
        else { tema::definir_tema(false, ACENTO_PDF); app.tema_escuro = false; } // sem isso vale o tema salvo do usuário
        if std::env::var_os("FEATHERPDF_CAPTURA_PAGINA_ESCURA").is_some() { let _ = app.update(Msg::ModoEscuro); }
        // `FEATHERPDF_CAPTURA_RECENTES=pasta`: a página inicial com os PDFs dessa pasta como recentes (e as capas).
        if let Some(pasta) = std::env::var_os("FEATHERPDF_CAPTURA_RECENTES") {
            let mut arquivos: Vec<PathBuf> = std::fs::read_dir(pasta).unwrap().flatten().map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "pdf")).collect();
            arquivos.sort();
            let agora = recentes::agora();
            for (i, c) in arquivos.into_iter().take(12).enumerate() {
                let paginas = featherpdf_io::abrir_com_senha(&c, None).map(|p| p.total_paginas()).unwrap_or(1);
                let quando = agora - i as u64 * 90_000;
                app.recentes.itens.push(recentes::Recente { caminho: c.clone(), paginas, aberto_em: quando, pagina: if i == 0 { paginas.div_ceil(2) } else { 1 }, giro: 0 });
                if let Ok(r) = inicio::capa(&c, paginas, 150.0) { let _ = app.update(Msg::Capa(c, quando, Ok(r))); }
            }
        }
        // `FEATHERPDF_CAPTURA_APRESENTAR=1`: em apresentação (a janela não cresce aqui; encaixa no viewport).
        if std::env::var_os("FEATHERPDF_CAPTURA_APRESENTAR").is_some() { app.viewport = Some((0.0, 1672.0, 941.0)); let _ = app.update(Msg::Apresentar); let _ = app.update(Msg::AjustarPagina); }
        // `FEATHERPDF_CAPTURA_GIRO=90`: a vista girada (só na tela).
        if let Some(g) = std::env::var("FEATHERPDF_CAPTURA_GIRO").ok().and_then(|g| g.parse().ok()) { let _ = app.update(Msg::GirarVista(g)); }
        for pagina in 1..=app.total_paginas().min(4) as u32 {
            let a = app.aberto.as_ref().unwrap();
            let mut resultado = a.vis.girado(a.giro_vista).desenhar(pagina, 1.0);
            if app.modo_escuro {
                app.ler_objetos_sempre(&[pagina]);
                let fotos = app.fotos_da_pagina(pagina, 1.0, None);
                if let Ok(r) = &mut resultado { featherpdf_core::escurecer(&mut r.rgba, r.largura, &fotos); }
            }
            let geracao = app.geracao;
            let _ = app.update(Msg::Desenhada { geracao, pagina, escala: 1.0, trecho: None, resultado });
        }
        // `FEATHERPDF_CAPTURA_PAINEL=acessibilidade|tarja|assinar|marca|comentarios|folha|senha|comparar|leitura|comprimir|marcadores|regras|corrido|opiniao|menu|pedirsenha`: com esse painel (ou diálogo) aberto.
        match std::env::var("FEATHERPDF_CAPTURA_PAINEL").as_deref() {
            Ok("acessibilidade") => { let _ = app.update(Msg::Preflight(preflight::Pf::Acessibilidade)); }
            Ok("tarja") => { let _ = app.update(Msg::AlternarPainel(Painel::Tarja)); }
            Ok("assinar") => { let _ = app.update(Msg::Assin(assinar::As::Abrir)); }
            Ok("marca") => { let _ = app.update(Msg::Marca(marcas::Mc::Abrir(marcas::Modo::Marca))); }
            Ok("marcaimg") => {
                let _ = app.update(Msg::Marca(marcas::Mc::Abrir(marcas::Modo::Marca)));
                let logo = featherpdf_core::ImagemNova::Pixels { largura: 40, altura: 20, rgb: [200u8, 30, 30].repeat(800), alfa: None };
                let _ = app.update(Msg::Marca(marcas::Mc::ImagemLida(Some(Ok((std::sync::Arc::new(logo), 40, 20))))));
                let _ = app.update(Msg::Marca(marcas::Mc::Aplicar));
            }
            Ok("fundo") => { let _ = app.update(Msg::Marca(marcas::Mc::Abrir(marcas::Modo::Fundo))); let _ = app.update(Msg::Marca(marcas::Mc::Aplicar)); }
            Ok("comentarios") => { let _ = app.update(Msg::AlternarPainel(Painel::Comentarios)); }
            Ok("senha") => {
                let _ = app.update(Msg::Prot(proteger::Pr::AbrirSenha));
                let _ = app.update(Msg::Prot(proteger::Pr::Marcar(proteger::Marca::Limitar, true)));
            }
            Ok("regras") => { let _ = app.update(Msg::Regras(regras_campos::Rg::Abrir)); }
            Ok("marcadores") => { let _ = app.update(Msg::AlternarPainel(Painel::Marcadores)); }
            Ok("comprimir") => { let _ = app.update(Msg::Prot(proteger::Pr::AbrirComprimir)); }
            Ok("opiniao") => { let _ = app.update(Msg::AbrirOpiniao); }
            Ok("menu") => { let _ = app.update(Msg::Menu); }
            Ok("pedirsenha") => { let _ = app.update(Msg::Senha(desbloquear::Sb::Pedir(PathBuf::from("contrato.pdf"), None))); }
            Ok("leitura") => { let _ = app.update(Msg::Leitura); }
            Ok("corrido") => { let _ = app.update(Msg::Leitura); let _ = app.update(Msg::LeituraCorrida); }
            Ok("comparar") => {
                use featherpdf_core::{Mudanca, Trecho};
                let t = |m, x: &str| Trecho { mudanca: m, texto: x.into(), pagina_antiga: Some(1), pagina_nova: Some(1) };
                let bytes = app.aberto.as_ref().unwrap().pdf.serializar().unwrap();
                app.comparar.outro = Some((PathBuf::from("contrato antigo.pdf"), Visualizador::novo(bytes).unwrap()));
                app.comparar.trechos = vec![t(Mudanca::Igual, "O prazo de entrega é de"), t(Mudanca::Saiu, "30 dias"), t(Mudanca::Entrou, "45 dias úteis"),
                    t(Mudanca::Igual, "a contar da assinatura."), t(Mudanca::Saiu, "Multa de 2%."), t(Mudanca::Igual, "Foro de Curitiba."), t(Mudanca::Entrou, "Anexo I: tabela de preços.")];
                app.painel = Some(Painel::Comparar);
            }
            Ok("folha") => { let _ = app.update(Msg::Pag(organizar::Pag::Abrir(organizar::Dialogos::Margens {
                mm: ["-10".into(), String::new(), String::new(), String::new()], todas: true, caixa: featherpdf_core::CaixaPagina::Midia }))); }
            Ok(outro) => panic!("FEATHERPDF_CAPTURA_PAINEL desconhecido: {outro}"),
            Err(_) => {}
        }
        // `FEATHERPDF_CAPTURA_BUSCA=termo`: com a barra do Ctrl+F; `FEATHERPDF_CAPTURA_BUSCA_PASTA=pasta`: e o que achou nessa pasta.
        if let Ok(termo) = std::env::var("FEATHERPDF_CAPTURA_BUSCA") {
            let _ = app.update(Msg::Busca(busca::Busca::Abrir(false)));
            let _ = app.update(Msg::Busca(busca::Busca::Termo(termo)));
            if let Some(pasta) = std::env::var_os("FEATHERPDF_CAPTURA_BUSCA_PASTA").map(PathBuf::from) {
                let _ = app.update(Msg::Busca(busca::Busca::PastaEscolhida(Some(pasta.clone()))));
                let r = busca::procurar_na_pasta(&pasta, &app.busca.termo, app.busca.opcoes, &Default::default());
                let pedido = app.busca.pasta.as_ref().map_or(0, |p| p.pedido);
                let _ = app.update(Msg::Busca(busca::Busca::PastaLida(pedido, std::sync::Arc::new(r))));
            }
        }
        // `FEATHERPDF_CAPTURA_PROPRIEDADES=1`: com a janela Propriedades do documento aberta.
        if std::env::var_os("FEATHERPDF_CAPTURA_PROPRIEDADES").is_some() { let _ = app.update(Msg::Prop(propriedades::Pp::Abrir)); }
        // `FEATHERPDF_CAPTURA_JANELA=1280x600`: outro tamanho de janela.
        let janela = std::env::var("FEATHERPDF_CAPTURA_JANELA").ok().and_then(|j| { let (l, a) = j.split_once('x')?; Some(Size::new(l.parse().ok()?, a.parse().ok()?)) })
            .unwrap_or(Size::new(1672.0, 941.0));
        let foto = |app: &App| capture(&app.view(), janela, 1.0, &app.theme(), &mut Renderer::new(), None);
        // `FEATHERPDF_CAPTURA_PDFA=2|3`: só a janela Converter, na tela do PDF/A (parte 2b ou 3b).
        if let Ok(parte) = std::env::var("FEATHERPDF_CAPTURA_PDFA") {
            let _ = app.update(Msg::Exp(exportar::Ex::Formato(exportar::Formato::PdfA)));
            let _ = app.update(Msg::Exp(exportar::Ex::Pdfa3(parte == "3")));
            let png = capture(&app.view_exportar(WindowId::MAIN), Size::new(820.0, 520.0), 1.0, &app.theme(), &mut Renderer::new(), None);
            std::fs::write(&destino, png).unwrap();
            return;
        }
        std::fs::write(&destino, foto(&app)).unwrap();
        if std::env::var_os("FEATHERPDF_CAPTURA_ABAS").is_some() {
            for (i, aba) in [Aba::Paginas, Aba::Editar, Aba::Comentar, Aba::Formularios, Aba::Medir, Aba::Proteger, Aba::Converter, Aba::Exibir].into_iter().enumerate() {
                let _ = app.update(Msg::MudarAba(aba));
                std::fs::write(destino.replace(".png", &format!("-{}.png", i + 1)), foto(&app)).unwrap();
            }
        }
    }

    #[test]
    fn girar_a_vista_deita_a_pagina_sem_mexer_no_arquivo() {
        let mut app = com_a4();
        app.viewport = Some((0.0, 1000.0, 640.0));
        let em_pe = app.posicoes()[0].1;
        let antes = app.aberto.as_ref().unwrap().pdf.serializar().unwrap();
        let _ = app.update(Msg::GirarVista(90));
        let deitada = app.posicoes()[0].1;
        assert_eq!((deitada.width, deitada.height), (em_pe.height, em_pe.width));
        let a = app.aberto.as_ref().unwrap();
        assert_eq!(a.geometria_vista(1).unwrap().1, 90);
        assert_eq!(a.pdf.geometria(1).unwrap().1, 0, "o /Rotate do arquivo fica como estava");
        assert_eq!(a.pdf.serializar().unwrap(), antes);
        assert!(app.historico.is_empty(), "girar a vista não é edição");
        // O canto de cima à esquerda do PDF (0, 842) aparece no canto de cima à direita da tela.
        let p = crate::edicao::na_tela([0.0, 842.0, 0.0, 842.0], [0.0, 0.0, 595.0, 842.0], 90, 1.0);
        assert!((p.x - 842.0).abs() < 0.5 && p.y.abs() < 0.5, "{p:?}");
        // Volta e dá a volta inteira.
        let _ = app.update(Msg::GirarVista(-90));
        assert_eq!(app.aberto.as_ref().unwrap().giro_vista, 0);
        for _ in 0..4 { let _ = app.update(Msg::GirarVista(90)); }
        assert_eq!(app.aberto.as_ref().unwrap().giro_vista, 0);
    }

    #[test]
    fn zoom_anota_a_rolagem_sem_esperar_o_rolou() {
        let mut app = com_a4();
        app.viewport = Some((0.0, 1000.0, 640.0));
        // Mouse no centro da página, para o ponto caber na tela desde o começo (rolagem não fica negativa).
        let c = app.posicoes()[0].1;
        let meio = Point::new(c.x + c.width / 2.0, c.y + c.height / 2.0);
        app.zoom_animado = Some(ZoomAnimado { alvo: 3.0, ancora: (1, 0.5, 0.5, meio) });
        while app.zoom_animado.is_some() { let _ = app.update(Msg::ZoomQuadro); }
        // O centro da página tem que continuar embaixo do mouse, pela posição anotada.
        let r = app.posicoes()[0].1;
        let (topo, ..) = app.viewport.unwrap();
        assert!((r.x + r.width / 2.0 - app.rolagem_x - meio.x).abs() <= 1.0 && (r.y + r.height / 2.0 - topo - meio.y).abs() <= 1.0,
            "rolagem anotada {:?} / {}", app.viewport, app.rolagem_x);
    }

    #[test]
    fn fundo_sobrevive_ao_zoom_mas_nao_a_edicao() {
        let mut app = com_a4();
        let raster = || Ok(featherpdf_io::PaginaRaster { largura: 2, altura: 2, rgba: vec![255; 16] });
        let _ = app.update(Msg::Fundo(app.geracao_fundos, 1, raster()));
        assert!(app.fundos.contains_key(&1));
        let _ = app.mudar_zoom(2.0);
        assert!(app.fundos.contains_key(&1), "o fundo não depende do zoom");
        let antiga = app.geracao_fundos;
        let _ = app.invalidar();
        assert!(app.fundos.is_empty());
        let _ = app.update(Msg::Fundo(antiga, 1, raster()));
        assert!(app.fundos.is_empty(), "fundo de antes da mudança chega atrasado e é jogado fora");
    }

    #[test]
    fn zoom_animado_chega_no_alvo() {
        let mut app = com_a4();
        app.viewport = Some((0.0, 1000.0, 640.0));
        app.zoom_animado = Some(ZoomAnimado { alvo: 2.0, ancora: (1, 0.5, 0.5, Point::new(500.0, 320.0)) });
        let mut quadros = 0;
        while app.zoom_animado.is_some() && quadros < 30 { let _ = app.update(Msg::ZoomQuadro); quadros += 1; }
        assert!(app.zoom_animado.is_none() && (app.zoom - 2.0).abs() < 1e-6, "parou em {} após {quadros} quadros", app.zoom);
        assert!(quadros <= 18, "{quadros} quadros: lento demais");
        assert!(!app.zoom_esperando, "no fim da animação desenha já, sem esperar o ZoomParou");
    }

    #[test]
    fn zoom_de_pagina_pequena_nao_pula_ao_encher_a_tela() {
        let mut app = com_a4();
        let _ = app.mudar_zoom(0.2);
        app.viewport = Some((0.0, 1000.0, 640.0));
        app.rolagem_x = 0.0;
        // Mouse à direita da página centralizada (fora dela).
        app.zoom_animado = Some(ZoomAnimado { alvo: 3.0, ancora: (1, 0.5, 0.5, Point::new(800.0, 320.0)) });
        let mut antes = (app.rolagem_x, app.posicoes()[0].1.width);
        while app.zoom_animado.is_some() {
            let _ = app.update(Msg::ZoomQuadro);
            let agora = (app.rolagem_x, app.posicoes()[0].1.width);
            assert!((agora.0 - antes.0).abs() <= (agora.1 - antes.1).abs() + 2.0, "rolagem pulou: {antes:?} -> {agora:?}");
            antes = agora;
        }
        assert!(app.rolagem_x > 0.0, "página maior que a tela segue o mouse");
    }

    #[test]
    fn cor_do_desenho_acha_o_mesmo_pixel() {
        // 5 × 3 pixels, cada um com o próprio número no vermelho.
        let rgba: Vec<u8> = (0..15u8).flat_map(|i| [i, 0, 0, 255]).collect();
        let d = Desenho { imagem: Image::from_rgba(5, 3, rgba).unwrap(), largura: 5, altura: 3, geracao: 0, escala: 1.0, trecho: None };
        assert_eq!(d.cor(4.0, 2.0).map(|c| c[0]), Some(14));
        assert_eq!(d.cor(3.5, 1.2).map(|c| c[0]), Some(8));
    }

}
