//! Motor do FeatherPDF. O parser/editor de objetos PDF e especifico deste produto;
//! conversao/arquivos ficam no FeatherPDF-IO e nos motores comuns da suíte FeatherWorks.
//! Este crate nao depende de GUI/Iced.

use std::path::{Path, PathBuf};
use lopdf::{Document, Object, ObjectId};

mod achatamento;
mod anotacoes;
mod caixas;
mod comparar;
mod caderno;
mod latex;
mod tabela_viva;
mod refluxo;
mod tipografia;
mod fontes;
mod reconhecer;
mod camadas;
pub mod assinatura;
mod dados_form;
mod divisao;
mod fluxo;
mod formularios;
mod grafico;
mod historico;
pub use historico::Historico;
mod imagens;
mod inserir;
mod inspecao;
mod linearizar;
mod marcas;
mod markdown;
mod medida;
mod modelos;
mod modo_escuro;
mod navegacao;
mod metricas14;
mod objetos;
mod ordem;
mod paragrafos;
mod otimizar;
mod paginas;
mod revisao;
mod rotulos;
pub use rotulos::{EstiloRotulo, TrechoRotulo};
mod sanitizar;
mod tabela;
mod tabelas;
mod pdfa;
mod propriedades;
pub use propriedades::Propriedades;
mod regras;
mod datas;
pub use datas::{escrever_data, ler_data, FORMATO_DATA};
mod preflight;
mod acessibilidade;
pub use acessibilidade::TagsCriadas;
mod tarja;
mod versoes;
mod editar_imagem;
pub use modelos::Modelo;
pub use caderno::limpar_caderno;
pub use tabela_viva::GradeTabela;
pub use tipografia::EstiloTexto;
pub use fontes::{caractere_win_ansi, FonteNova};
pub use reconhecer::{rubricas_faltando, tinta, LocalAssinatura, TINTA_ASSINADO};
pub use camadas::Visibilidade;
pub use comparar::{comparar_texto, sobrepor, Mudanca, Trecho};
pub use modo_escuro::escurecer;
pub use navegacao::{Anexo, BordaLink, DestinoNomeado, EstiloBorda, LinkPdf, Marcador, MoverMarcador};
pub use anotacoes::{cor_do_carimbo, data_civil, hoje, Anotacao, AnotacaoNova, Camada, FormaComentario, Marcacao};
pub use formularios::{obrigatorios_vazios_de, AcaoBotao, Campo, CampoNovo, TipoCampo};
pub use fluxo::{BlocoFluxo, CelulaFluxo, PaginaFluxo};
pub use inserir::{de_win_ansi, DesenhoNovo, Destino, FonteUnicode, ImagemNova};
pub use inspecao::{tamanho, Cor, DetalheObjeto, FonteInfo, Gravidade, ImagemInfo, Inspecao, LinhaArvore, NoEstrutura, Pedaco, Problema, Resumo};
pub use medida::{comprimento, medir, numero, Escala, TipoMedida, Unidade};
pub use objetos::{achar, achar_faixas, achar_sem_caixa, EstiloDesenho, ObjetoPdf, OpcoesBusca, TipoObjeto};
pub use otimizar::{ImagemCrua, ImagemExtraida, OpcoesCompressao, Permissoes, Peso, Protecao, Reamostrar};
pub use marcas::{expandir_campos, paginas_do_texto, CabecalhoRodape, MarcaDagua};
pub use revisao::{comentarios_csv, data_legivel, estado_atual, nome_estado, ESTADOS};
pub use imagens::{caixa_da_imagem, AjusteImagem};
pub use divisao::Parte;
pub use sanitizar::OpcoesLimpeza;
pub use markdown::markdown;
pub use caixas::CaixaPagina;
pub use dados_form::{ler_csv_formulario, ler_json_formulario, texto_de_planilha};
pub use paginas::{ler_intervalos, FormatoNumero, Numeracao, PosicaoNumero};
pub use tarja::{Achado, ApagarPixels, Padrao};
pub use tabela::{CelulaGrade, GradePagina, ImagemGrade};
pub use pdfa::{ItemPdfa, Situacao as SituacaoPdfa};
pub use preflight::{Destino as DestinoPreflight, ItemPreflight, NivelPreflight};
pub use regras::{escrever_numero, ler_numero, Calculo, OpCalculo, Regra};
pub use versoes::{versoes, Versao};
pub use tabelas::{ler_valor, tabelas_da_pagina, juntar_continuacoes, tipo_provavel, TabelaPdf, TipoColuna, Valor};

/// Erro de [`DocumentoPdf::de_bytes_com_senha`] quando o PDF pede senha para abrir.
pub const PRECISA_SENHA: &str = "Este PDF pede senha para abrir.";
pub const SENHA_ERRADA: &str = "Senha incorreta.";
/// O PDF não abre nem refazendo a tabela de objetos (cortado no começo, ou não é PDF por dentro).
pub const DANIFICADO: &str = "O PDF está danificado (arquivo cortado ou com a tabela de objetos estragada) e não deu para recuperar.";
const SEM_PAGINAS: &str = "O PDF nao possui paginas.";

const MAX_TEXTO_PAGINA: usize = 32 * 1024 * 1024;
/// Teto para descomprimir um fluxo do arquivo: um fluxo de 50 KB pode virar 8 GB (bomba de compressão).
pub(crate) const TETO_FLUXO: usize = 256 << 20;

/// (número, página) sem repetir: `/Kids [A A B]` ou um ciclo na árvore fazem o `get_pages` do lopdf
/// contar A duas vezes e empurrar os números de B em diante.
pub(crate) fn paginas_unicas(doc: &Document) -> Vec<lopdf::ObjectId> {
    let mut vistas = std::collections::HashSet::new();
    doc.get_pages().into_values().filter(|id| vistas.insert(*id)).collect()
}

pub(crate) fn paginas_numeradas(doc: &Document) -> impl Iterator<Item = (u32, lopdf::ObjectId)> {
    (1u32..).zip(paginas_unicas(doc))
}

/// Texto para dentro do XML (XMP do PDF/A, XFDF, docx/xlsx/pptx): escapa `& < > "` e tira os
/// caracteres de controle (fonte sem ToUnicode dá `\u{3}` e afins), que o XML não aceita.
pub fn xml(t: &str) -> String {
    t.chars().filter(|c| (*c >= ' ' && !matches!(c, '\u{FFFE}' | '\u{FFFF}')) || matches!(c, '\t' | '\n' | '\r'))
        .collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// O texto de um XML com as entidades desfeitas (`&amp;`, `&quot;`, `&#38;`, `&#x26;`…).
pub(crate) fn sem_entidades(x: &str) -> String {
    let mut saida = String::with_capacity(x.len());
    let mut resto = x;
    while let Some(i) = resto.find('&') {
        saida.push_str(&resto[..i]);
        resto = &resto[i..];
        let fim = resto[..resto.len().min(12)].find(';');
        let ent = fim.map(|f| &resto[1..f]);
        let c = match ent {
            Some("amp") => Some('&'), Some("lt") => Some('<'), Some("gt") => Some('>'),
            Some("quot") => Some('"'), Some("apos") => Some('\''),
            Some(e) => e.strip_prefix("#x").or_else(|| e.strip_prefix("#X")).map(|h| u32::from_str_radix(h, 16))
                .or_else(|| e.strip_prefix('#').map(str::parse)).and_then(Result::ok).and_then(char::from_u32),
            None => None,
        };
        match (c, fim) {
            (Some(c), Some(f)) => { saida.push(c); resto = &resto[f + 1..]; }
            _ => { saida.push('&'); resto = &resto[1..]; }
        }
    }
    saida.push_str(resto);
    saida
}

/// Senha de abrir digitada nesta sessão: só na memória (para abrir as versões antigas do mesmo arquivo);
/// não vai para log nem para o disco.
#[derive(Clone, Default)]
struct SenhaGuardada(Option<String>);
impl std::fmt::Debug for SenhaGuardada {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(if self.0.is_some() { "(senha)" } else { "-" }) }
}

#[derive(Debug, Clone)]
pub struct DocumentoPdf {
    documento: Document,
    origem: Option<PathBuf>,
    modificado: bool,
    /// Nome para o documento ainda sem arquivo (o `.txt` ou a imagem de onde veio): aba e "Salvar como".
    nome_sugerido: Option<String>,
    senha: SenhaGuardada,
    /// Abriu só refazendo a tabela de objetos, ou faltam páginas que o /Count promete (árvore em ciclo):
    /// gravar por cima do original pode perder o que o leitor não achou.
    reparado: bool,
}

impl DocumentoPdf {
    /// Construtor sem acesso ao sistema de arquivos: o FeatherPDF-IO recebe os bytes.
    pub fn de_bytes(bytes: &[u8], origem: Option<PathBuf>) -> Result<Self, String> {
        Self::de_bytes_com_senha(bytes, origem, None)
    }

    /// Abre com a senha de abrir (ou a do dono). PDF que pede senha e não a recebeu devolve
    /// [`PRECISA_SENHA`]; senha errada, [`SENHA_ERRADA`]. A proteção volta ao salvar
    /// ([`Self::bytes_para_gravar`]) até [`Self::tirar_senha`].
    /// Arquivo cortado ou com a tabela xref estragada: como o Acrobat, refaz a tabela pelos "N 0 obj"
    /// e marca [`Self::reparado`]; sem jeito, [`DANIFICADO`].
    pub fn de_bytes_com_senha(bytes: &[u8], origem: Option<PathBuf>, senha: Option<&str>) -> Result<Self, String> {
        match Self::ler(bytes, origem.clone(), senha) {
            Err(e) if e != PRECISA_SENHA && e != SENHA_ERRADA => {
                let refeito = reconstruir_xref(bytes).and_then(|b| Self::ler(&b, origem, senha).ok());
                match refeito {
                    Some(mut d) => { d.reparado = true; Ok(d) }
                    None => Err(if e == SEM_PAGINAS { e } else { DANIFICADO.into() }),
                }
            }
            r => r.map(|mut d| {
                // Árvore de páginas com ciclo ou filho que falta: o /Count diz mais páginas do que se acha.
                let contagem = d.documento.catalog().ok().and_then(|c| c.get(b"Pages").ok()).and_then(|p| p.as_reference().ok())
                    .and_then(|r| d.documento.get_dictionary(r).ok()).and_then(|p| p.get(b"Count").ok()).and_then(|c| c.as_i64().ok());
                d.reparado = contagem.is_some_and(|c| c > d.total_paginas() as i64);
                d
            }),
        }
    }

    /// Abriu só refazendo a tabela de objetos, ou com páginas faltando: Ctrl+S pede outro nome.
    pub fn reparado(&self) -> bool { self.reparado }
    /// Um documento feito de um recuperado (juntar) também é.
    pub fn marcar_reparado(&mut self) { self.reparado = true; }

    fn ler(bytes: &[u8], origem: Option<PathBuf>, senha: Option<&str>) -> Result<Self, String> {
        let opcoes = senha.map_or_else(lopdf::LoadOptions::default, lopdf::LoadOptions::with_password);
        let documento = Document::load_mem_with_options(bytes, opcoes).map_err(|e| match e {
            lopdf::Error::InvalidPassword => SENHA_ERRADA.to_string(),
            e => format!("Nao foi possivel ler o PDF: {e}"),
        })?;
        // Sem a senha o lopdf devolve o documento ainda cifrado (com o /Encrypt no trailer).
        if documento.is_encrypted() {
            return Err(if senha.is_some() { SENHA_ERRADA } else { PRECISA_SENHA }.into());
        }
        if documento.get_pages().is_empty() {
            return Err(SEM_PAGINAS.into());
        }
        let modificado = origem.is_none();
        let mut documento = documento;
        normalizar_cmaps(&mut documento);
        recursos_por_referencia(&mut documento);
        Ok(Self { documento, origem, modificado, nome_sugerido: None, senha: SenhaGuardada(senha.map(str::to_string)), reparado: false })
    }

    pub fn origem(&self) -> Option<&Path> { self.origem.as_deref() }

    /// A senha com que o arquivo foi aberto (nesta sessão), para abrir uma versão antiga dele.
    pub fn senha_de_abrir(&self) -> Option<&str> { self.senha.0.as_deref() }

    /// Nome do documento sem arquivo (vale até ele ser salvo; com arquivo, manda o do arquivo).
    pub fn nome_sugerido(&self) -> Option<&str> { self.nome_sugerido.as_deref() }
    pub fn sugerir_nome(&mut self, nome: impl Into<String>) { self.nome_sugerido = Some(nome.into()); }

    /// Veio com senha ou restrições (e elas voltam ao salvar).
    pub fn tem_senha(&self) -> bool { self.documento.encryption_state.is_some() }

    /// Como o arquivo aberto está protegido (cifra e o que ele não deixa fazer); `None` sem proteção.
    pub fn seguranca(&self) -> Option<String> {
        use lopdf::Permissions as P;
        let e = self.documento.encryption_state.as_ref()?;
        let cifra = match e.version() { 5 => "AES-256", 4 => "128 bits (AES ou RC4)", _ => "RC4 antigo (fraco)" };
        let p = e.permissions();
        let negadas: Vec<&str> = [(P::PRINTABLE, "imprimir"), (P::COPYABLE, "copiar"), (P::MODIFIABLE, "alterar"),
            (P::ANNOTABLE, "comentar"), (P::FILLABLE, "preencher campos"), (P::ASSEMBLABLE, "mexer nas páginas"),
            (P::COPYABLE_FOR_ACCESSIBILITY, "leitor de tela ler o texto")]
            // Na revisão 2 os bits de preencher, páginas e leitor de tela não existem (vêm zerados): seguem comentar e alterar.
            .into_iter().take(if e.revision() == 2 { 4 } else { 7 }).filter(|(f, _)| !p.contains(*f)).map(|(_, n)| n).collect();
        Some(if negadas.is_empty() { format!("Cifrado com {cifra}, sem restrições.") }
            else { format!("Cifrado com {cifra}; não deixa {}.", negadas.join(", ")) })
    }

    /// O conteúdo passa a ser o de `novo` (um script rodado à parte devolve o documento relido dos
    /// bytes); o arquivo de origem e a senha continuam os deste.
    pub fn trocar_conteudo(&mut self, novo: DocumentoPdf) {
        let senha = self.documento.encryption_state.take();
        self.documento = novo.documento;
        self.documento.encryption_state = senha;
        self.modificado = true;
    }

    /// Pode tirar ou trocar a proteção: sem restrições, aberto com a senha do dono, ou `senha` é a do dono.
    /// Sem isso, quem tem só a senha de abrir (ou nenhuma, num PDF só com restrições) tirava as restrições num clique.
    pub fn dono_libera(&self, senha: &str) -> bool {
        use lopdf::Permissions as P;
        let Some(estado) = &self.documento.encryption_state else { return true };
        // Na revisão 2 só existem os quatro primeiros bits (os outros vêm zerados).
        let todas = if estado.revision() == 2 { P::PRINTABLE | P::COPYABLE | P::MODIFIABLE | P::ANNOTABLE } else { P::all() };
        if estado.permissions().contains(todas) { return true; }
        // O lopdf tira o /Encrypt ao abrir: um documento mínimo com ele e o /ID confere a senha.
        let Ok(dic) = estado.encode() else { return false };
        let mut d = Document::with_version("1.7");
        if let Ok(id) = self.documento.trailer.get(b"ID") { d.trailer.set("ID", id.clone()); }
        let r = d.add_object(dic);
        d.trailer.set("Encrypt", Object::Reference(r));
        [Some(senha), self.senha_de_abrir(), Some("")].into_iter().flatten().any(|s| d.authenticate_owner_password(s).is_ok())
    }

    /// A cópia salva sai sem senha nem restrições (quem abriu com a senha pode).
    pub fn tirar_senha(&mut self) {
        if self.documento.encryption_state.take().is_some() { self.modificado = true; }
    }

    /// Bytes para o arquivo da pessoa: cifrados de novo com a mesma senha e permissões do original.
    /// O [`Self::serializar`] fica sempre aberto, para o desenho, as cópias e o PDF/A.
    pub fn bytes_para_gravar(&self) -> Result<Vec<u8>, String> {
        let Some(estado) = &self.documento.encryption_state else { return self.serializar() };
        let mut documento = self.documento.clone();
        podar(&mut documento);
        documento.encryption_state = None;
        documento.encrypt(estado).map_err(|e| format!("Falha ao manter a senha do PDF: {e}"))?;
        let mut bytes = Vec::new();
        documento.save_to(&mut bytes).map_err(|e| format!("Falha ao serializar PDF: {e}"))?;
        Ok(bytes)
    }
    pub fn modificado(&self) -> bool { self.modificado }
    /// Desfazer para um estado anterior ao último salvamento: o disco já tem outra coisa.
    pub fn marcar_modificado(&mut self) { self.modificado = true; }
    pub fn total_paginas(&self) -> u32 { self.ids_paginas().len() as u32 }

    /// Páginas em ordem, sem repetir: numa árvore com ciclo o lopdf lista a mesma página várias vezes.
    /// As páginas em ordem, pelo objeto de cada uma: muda quando páginas saem, entram ou trocam de lugar.
    pub fn ordem_paginas(&self) -> Vec<(u32, u16)> { self.ids_paginas() }

    pub(crate) fn ids_paginas(&self) -> Vec<lopdf::ObjectId> { paginas_unicas(&self.documento) }

    fn id_pagina(&self, pagina: u32) -> Result<lopdf::ObjectId, String> {
        pagina.checked_sub(1).and_then(|i| self.ids_paginas().get(i as usize).copied())
            .ok_or_else(|| format!("Pagina {pagina} inexistente."))
    }

    /// Extracao textual auxiliar. Nao substitui a renderizacao fiel das paginas.
    /// Impoe limite de memoria na descompressao de streams.
    pub fn texto_pagina(&self, pagina: u32) -> Result<String, String> {
        let id = self.id_pagina(pagina)?;
        // O lopdf numera contando as repetidas: o número dele para esta página é o da primeira vez que ela aparece.
        let pagina = self.documento.get_pages().into_iter().find(|(_, x)| *x == id).map_or(pagina, |(n, _)| n);
        self.documento.extract_text_with_limit(&[pagina], MAX_TEXTO_PAGINA)
            .map_err(|e| format!("Nao foi possivel extrair texto desta pagina: {e}"))
    }

    /// Serializa o documento alterado sem realizar IO ou converter paginas em imagem.
    pub fn serializar(&self) -> Result<Vec<u8>, String> {
        serializar_documento(self.documento.clone())
    }
}

/// [`DocumentoPdf::serializar`] de um documento que já é cópia (sem copiar de novo).
pub(crate) fn serializar_documento(mut documento: Document) -> Result<Vec<u8>, String> {
    // Páginas excluídas e o catálogo de um PDF juntado ficam soltos até aqui.
    podar(&mut documento);
    let mut bytes = Vec::new();
    documento.save_to(&mut bytes).map_err(|e| format!("Falha ao serializar PDF: {e}"))?;
    Ok(bytes)
}

impl DocumentoPdf {
    /// Gravação em segundo plano começou: daqui em diante só uma edição nova marca de novo
    /// (se a gravação falhar, quem chama usa `marcar_modificado`).
    pub fn comecar_a_salvar(&mut self) { self.modificado = false; }
    /// A gravação em segundo plano terminou em `destino`: o arquivo passa a ser esse, sem
    /// mexer em `modificado` (uma edição feita durante a gravação continua por salvar).
    pub fn gravado_em(&mut self, destino: PathBuf) { self.origem = Some(destino); }

    /// Apenas o adaptador de IO confirma que a gravacao atomica terminou.
    pub fn confirmar_salvo(&mut self, destino: PathBuf) {
        self.origem = Some(destino);
        self.modificado = false;
        // O arquivo novo é o que o FeatherPDF gravou inteiro: daqui em diante o Ctrl+S grava nele.
        self.reparado = false;
    }
}

/// Refaz a tabela xref de um PDF cortado ou com a tabela estragada: acha cada "N G obj" (vale o último
/// de cada número, como numa atualização incremental), deixa de fora o cortado sem `endobj` e põe no
/// fim uma tabela e um trailer novos. `None` sem objetos ou sem o catálogo.
/// shortcut: PDF cifrado fica de fora, e objetos dentro de /ObjStm só voltam se o lopdf os achar pelo
/// fluxo; um fluxo sem /Length certo acaba no próximo "endstream" (cedo, se os dados trazem a palavra; tarde, se o
/// dele sumiu no meio do arquivo, e aí os objetos até o de outro fluxo ficam de fora)
/// (o Ctrl+S pede outro nome, então o original não se perde); fazer se aparecer um PDF assim que o Acrobat abre e o FeatherPDF não.
fn reconstruir_xref(bytes: &[u8]) -> Option<Vec<u8>> {
    let b = &bytes[bytes.windows(5).position(|j| j == b"%PDF-")?..];
    if b.windows(8).any(|j| j == b"/Encrypt") { return None; }
    let branco = |c: u8| c.is_ascii_whitespace() || c == 0;
    // Número antes de `fim` (sem os brancos): (valor, onde começa).
    let numero_antes = |fim: usize| -> Option<(u64, usize)> {
        let mut i = fim;
        while i > 0 && branco(b[i - 1]) { i -= 1; }
        let f = i;
        while i > 0 && b[i - 1].is_ascii_digit() { i -= 1; }
        (i < f && f - i <= 10).then(|| std::str::from_utf8(&b[i..f]).ok()?.parse().ok().map(|n| (n, i)))?
    };
    let mut inicios: Vec<(usize, u32, u16)> = Vec::new();
    let mut p = 1;
    while p + 3 <= b.len() {
        // Os dados de um fluxo são pulados (um "1 0 obj" dentro de uma imagem ou de um conteúdo não vira
        // objeto): até onde o /Length direto manda, se bater com o "endstream"; senão (/Length por
        // referência ou errado), até o próximo "endstream". Fluxo cortado, sem "endstream": lido como antes.
        if b[p..].starts_with(b"stream") && (branco(b[p - 1]) || b[p - 1] == b'>') {
            let pelo_tamanho = inicios.last().and_then(|&(i, ..)| fim_do_fluxo(b, i, p));
            let ate_o_fim = || b[p + 6..].windows(9).position(|j| j == b"endstream").map(|x| p + 6 + x + 9);
            if let Some(fim) = pelo_tamanho.or_else(ate_o_fim) { p = fim; continue; }
        }
        let achou = (|| {
            if &b[p..p + 3] != b"obj" || !branco(b[p - 1]) || b.get(p + 3).is_some_and(|c| c.is_ascii_alphanumeric()) { return None; }
            let (g, ig) = numero_antes(p)?;
            if !branco(b[ig.saturating_sub(1)]) { return None; }
            let (n, i) = numero_antes(ig)?;
            if i > 0 && !(branco(b[i - 1]) || b[i - 1] == b'>' || b[i - 1] == b']') { return None; }
            let (n, g) = (u32::try_from(n).ok()?, u16::try_from(g).ok()?);
            (n > 0 && n < 8_388_608).then_some((i, n, g))
        })();
        if let Some(o) = achou { inicios.push(o); }
        p += 1;
    }
    let mut objs = std::collections::BTreeMap::new();
    for (k, &(i, n, g)) in inicios.iter().enumerate() {
        let ate = inicios.get(k + 1).map_or(b.len(), |x| x.0);
        if b[i..ate].windows(6).any(|j| j == b"endobj") { objs.insert(n, (g, i)); }
    }
    let ultimo = *objs.keys().next_back()?;
    // O catálogo: o /Root do último trailer, senão um objeto com /Type /Catalog.
    let referencia = |depois: &[u8]| -> Option<(u32, u16)> {
        let t = String::from_utf8_lossy(&depois[..depois.len().min(40)]);
        let mut p = t.split_whitespace();
        let (n, g) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
        p.next()?.starts_with('R').then_some((n, g))
    };
    let chave = |nome: &[u8]| b.windows(nome.len()).rposition(|j| j == nome).and_then(|i| referencia(&b[i + nome.len()..]))
        .filter(|(n, _)| objs.contains_key(n));
    let raiz = chave(b"/Root").or_else(|| objs.iter().find(|(_, &(_, i))| {
        let fim = b[i..].windows(6).position(|j| j == b"endobj").map_or(b.len(), |f| i + f);
        let corpo: Vec<u8> = b[i..fim].iter().copied().filter(|c| !branco(*c)).collect();
        corpo.windows(13).any(|j| j == b"/Type/Catalog")
    }).map(|(&n, &(g, _))| (n, g)))?;
    let mut saida = Vec::with_capacity(b.len() + 20 * ultimo as usize + 200);
    saida.extend_from_slice(b);
    saida.push(b'\n');
    let xref = saida.len();
    saida.extend(format!("xref\n0 {}\n0000000000 65535 f \n", ultimo + 1).bytes());
    for n in 1..=ultimo {
        saida.extend(match objs.get(&n) { Some(&(g, i)) => format!("{i:010} {g:05} n \n"), None => "0000000000 00000 f \n".into() }.bytes());
    }
    let info = chave(b"/Info").map_or(String::new(), |(n, g)| format!(" /Info {n} {g} R"));
    saida.extend(format!("trailer\n<< /Size {} /Root {} {} R{info} >>\nstartxref\n{xref}\n%%EOF\n", ultimo + 1, raiz.0, raiz.1).bytes());
    Some(saida)
}

/// Onde acabam os dados do fluxo que começa na palavra `stream` em `p`, se o /Length do objeto que
/// começa em `ini` for um número (não uma referência) e logo depois vier o `endstream`.
fn fim_do_fluxo(b: &[u8], ini: usize, p: usize) -> Option<usize> {
    let dic = &b[ini..p];
    // Não o /Length1, /Length2 das fontes embutidas.
    let k = (0..dic.len().saturating_sub(6)).rev().find(|&i| &dic[i..i + 7] == b"/Length" && !dic.get(i + 7).is_some_and(u8::is_ascii_alphanumeric))? + 7;
    let t = String::from_utf8_lossy(&dic[k..dic.len().min(k + 40)]);
    let mut partes = t.split(|c: char| c.is_ascii_whitespace() || "/<>[]".contains(c)).filter(|x| !x.is_empty());
    let tamanho: usize = partes.next()?.parse().ok()?;
    // "/Length 12 0 R": o número é o do objeto, não o tamanho.
    if partes.next().is_some_and(|x| x.parse::<u32>().is_ok()) && partes.next().is_some_and(|x| x.starts_with('R')) { return None; }
    let mut q = p + 6;
    if b.get(q) == Some(&b'\r') { q += 1; }
    if b.get(q) == Some(&b'\n') { q += 1; }
    let fim = q.checked_add(tamanho).filter(|&f| f <= b.len())?;
    let depois = b[fim..].iter().position(|c| !c.is_ascii_whitespace()).map_or(b.len(), |x| fim + x);
    b[depois..].starts_with(b"endstream").then_some(depois + 9)
}

/// Tira os objetos que nada alcança a partir do trailer. Faz o mesmo que o `prune_objects`
/// do lopdf, que é quadrático (procura em `Vec`) e trava documentos com dezenas de milhares de objetos.
pub(crate) fn podar(documento: &mut Document) {
    fn refs(o: &lopdf::Object, fila: &mut Vec<lopdf::ObjectId>) {
        match o {
            lopdf::Object::Reference(id) => fila.push(*id),
            lopdf::Object::Array(v) => v.iter().for_each(|o| refs(o, fila)),
            lopdf::Object::Dictionary(d) => d.iter().for_each(|(_, o)| refs(o, fila)),
            lopdf::Object::Stream(s) => s.dict.iter().for_each(|(_, o)| refs(o, fila)),
            _ => {}
        }
    }
    let mut fila = Vec::new();
    documento.trailer.iter().for_each(|(_, o)| refs(o, &mut fila));
    let mut vistos = std::collections::HashSet::new();
    while let Some(id) = fila.pop() {
        if vistos.insert(id) { if let Some(o) = documento.objects.get(&id) { refs(o, &mut fila); } }
    }
    documento.objects.retain(|id, _| vistos.contains(id));
}

/// Separa os tokens colados de um CMap (`/CMapName/Adobe-Identity-UCS`, `/Registry(Adobe)`,
/// `>>def`), como o AutoCAD e outros grava: o parser do lopdf exige o espaço e, sem ele, perde o
/// /ToUnicode inteiro, e o texto da página some na busca, na cópia e na edição.
pub(crate) fn espacar_cmap(c: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(c.len() + 64);
    for (i, &b) in c.iter().enumerate() {
        let colado = o.last().is_some_and(|a: &u8| !a.is_ascii_whitespace() && !matches!(a, b'<' | b'[' | b'(' | b'{'));
        if matches!(b, b'/' | b'(' | b'<' | b'[') && colado { o.push(b' '); }
        o.push(b);
        if b == b'>' && c.get(i + 1).is_some_and(u8::is_ascii_alphanumeric) { o.push(b' '); }
    }
    o
}

/// Aplica [`espacar_cmap`] aos /ToUnicode das fontes (só quando muda algo).
/// /Resources escrito direto num nó /Pages vira um objeto com referência (o mesmo conteúdo): o lopdf só
/// herda recursos por referência e, sem isto, as páginas ficavam sem fontes (texto vazio na busca, ao
/// copiar e exportar) e sem imagens. Não muda o desenho nem marca o arquivo como alterado.
fn recursos_por_referencia(doc: &mut Document) {
    let nos: Vec<ObjectId> = doc.objects.iter().filter_map(|(id, o)| {
        let d = o.as_dict().ok()?;
        // Nó intermediário pelo /Kids (há /Pages sem /Type, malformado mas aberto pelos leitores).
        (d.has(b"Kids") && matches!(d.get(b"Resources"), Ok(Object::Dictionary(_)))).then_some(*id)
    }).collect();
    for id in nos {
        let Some(Object::Dictionary(r)) = doc.get_dictionary(id).ok().and_then(|d| d.get(b"Resources").ok()).cloned() else { continue };
        let novo = doc.add_object(r);
        if let Ok(d) = doc.get_dictionary_mut(id) { d.set("Resources", Object::Reference(novo)); }
    }
}

fn normalizar_cmaps(doc: &mut Document) {
    let ids: Vec<ObjectId> = doc.objects.values().filter_map(|o| o.as_dict().ok())
        .filter_map(|d| d.get(b"ToUnicode").and_then(Object::as_reference).ok()).collect();
    for id in ids {
        let Ok(s) = doc.get_object_mut(id).and_then(Object::as_stream_mut) else { continue };
        let Ok(plano) = s.decompressed_content_with_limit(crate::TETO_FLUXO).or_else(|_| Ok::<_, lopdf::Error>(s.content.clone())) else { continue };
        if !plano.windows(9).any(|w| w == b"begincmap") { continue; }
        let novo = espacar_cmap(&plano);
        if novo != plano { s.set_plain_content(novo); }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// PDF com a tabela xref 7 bytes adiante de cada objeto (só abre refazendo a tabela). O conteúdo
    /// da página traz um "1 0 obj" falso que, lido como objeto, tomaria o lugar do catálogo.
    #[test]
    fn refazer_tabela_pula_obj_falso_dentro_de_fluxo() {
        let conteudo = "BT /F1 12 Tf 72 700 Td (oi) Tj ET\n1 0 obj\n<< /Type /Falso >>\nendobj\n";
        let objs = ["<< /Type /Catalog /Pages 2 0 R >>".to_string(), "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".into(),
            // /Length1 depois do /Length (como nas fontes embutidas) não confunde.
            format!("<< /Length {} /Length1 9 >>\nstream\n{conteudo}\nendstream", conteudo.len())];
        let mut b = b"%PDF-1.4\n".to_vec();
        let mut tabela = String::from("xref\n0 5\n0000000000 65535 f \n");
        for (i, o) in objs.iter().enumerate() {
            tabela += &format!("{:010} 00000 n \n", b.len() + 7);
            b.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
        }
        let xref = b.len();
        b.extend(format!("{tabela}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").bytes());
        let pdf = DocumentoPdf::de_bytes(&b, None).unwrap();
        assert!(pdf.reparado());
        assert_eq!(pdf.total_paginas(), 1, "o catálogo é o de verdade");
        // /Length errado ou por referência: pula até o "endstream", e o falso também fica de fora.
        for outro in ["/Length 3", "/Length 9 0 R"] {
            let errado = String::from_utf8(b.clone()).unwrap().replacen(&format!("/Length {}", conteudo.len()), outro, 1);
            let pdf = DocumentoPdf::de_bytes(errado.as_bytes(), None).unwrap();
            assert_eq!((pdf.reparado(), pdf.total_paginas()), (true, 1), "{outro}");
        }
    }

    #[test]
    fn cmap_colado_do_cad_volta_a_ler() {
        // O /ToUnicode como o AutoCAD grava: nomes e valores sem espaço entre eles.
        let cmap = b"/CIDInit/ProcSet findresource begin\n12 dict begin begincmap\n/CMapName/Adobe-Identity-UCS def\n\
/CIDSystemInfo<</Registry(Adobe)/Ordering(UCS)/Supplement 0>>def\n/CMapType 2 def\n1 begincodespacerange\n<0000><FFFF>\n\
endcodespacerange\n2 beginbfchar\n<0001><0034>\n<0002><0032>\nendbfchar\nendcmap\nCMapName currentdict /CMap defineresource pop end end";
        let mut doc = lopdf::Document::with_version("1.7");
        let tu = doc.add_object(lopdf::Stream::new(lopdf::Dictionary::new(), cmap.to_vec()));
        let fonte = doc.add_object(lopdf::dictionary! { "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "Verdana", "ToUnicode" => tu });
        let ler = |doc: &lopdf::Document| {
            let d = doc.get_dictionary(fonte).unwrap();
            lopdf::Document::decode_text(&d.get_font_encoding(doc).unwrap(), &[0, 1, 0, 2, 0, 2]).unwrap()
        };
        assert_eq!(ler(&doc), "", "o lopdf sozinho perde o mapa");
        normalizar_cmaps(&mut doc);
        assert_eq!(ler(&doc), "422");
        assert_eq!(espacar_cmap(b"/CMapName/Adobe def <0001><0034> /Registry(A)>>def"), b"/CMapName /Adobe def <0001> <0034> /Registry (A)>> def".to_vec());
    }
    use feather_draw::Cena;
    use feather_io::{Documento, Registro};

    pub(crate) fn pdf_teste() -> DocumentoPdf {
        let bytes = Registro::padrao()
            .gravar("pdf", &Documento::Desenho(Cena::nova(595.0, 842.0))).unwrap();
        DocumentoPdf::de_bytes(&bytes, None).unwrap()
    }

    #[test]
    fn xml_tira_controle_e_sem_entidades_desfaz_o_escape() {
        assert_eq!(xml("a\u{1}<b> & \"c\"\n"), "a&lt;b&gt; &amp; &quot;c&quot;\n");
        assert_eq!(sem_entidades("A&amp;B &quot;X&quot; &#38; &#x26; &apos;&lt;&bogus; & fim&"), "A&B \"X\" & & '<&bogus; & fim&");
        assert_eq!(sem_entidades(&xml("Contrato \"X\" & Cia")), "Contrato \"X\" & Cia");
    }

    #[test]
    fn pagina_repetida_na_arvore_nao_empurra_a_numeracao() {
        let mut pdf = pdf_teste();
        pdf.duplicar_paginas(&[1]).unwrap();
        let (a, b) = (pdf.id_pagina(1).unwrap(), pdf.id_pagina(2).unwrap());
        let raiz = pdf.documento.catalog().unwrap().get(b"Pages").unwrap().as_reference().unwrap();
        let r = pdf.documento.get_dictionary_mut(raiz).unwrap();
        r.set("Kids", vec![Object::Reference(a), Object::Reference(a), Object::Reference(b)]);
        r.set("Count", 3);
        let nota = pdf.documento.add_object(lopdf::dictionary! { "Type" => "Annot", "Subtype" => "Text",
            "Rect" => vec![10.into(), 10.into(), 30.into(), 30.into()], "Contents" => Object::string_literal("de B") });
        pdf.documento.get_dictionary_mut(b).unwrap().set("Annots", vec![Object::Reference(nota)]);
        let notas = pdf.anotacoes();
        assert_eq!((notas.len(), notas[0].pagina), (1, 2), "o comentário de B é da página 2, a mesma do id_pagina");
    }

    #[test]
    fn cria_pdf_por_motor_compartilhado_e_gira_pagina() {
        let mut pdf = pdf_teste();
        assert_eq!(pdf.total_paginas(), 1);
        pdf.girar_paginas(&[1], 90).unwrap();
        let id = pdf.id_pagina(1).unwrap();
        let grau = pdf.documento.get_dictionary(id).unwrap().get(b"Rotate").unwrap().as_i64().unwrap();
        assert_eq!(grau, 90);
        pdf.girar_paginas(&[1], 270).unwrap();
        let grau = pdf.documento.get_dictionary(id).unwrap().get(b"Rotate").unwrap().as_i64().unwrap();
        assert_eq!(grau, 0);
    }

    #[test]
    fn rejeita_apagar_ultima_pagina_e_operar_indice_invalido() {
        let mut pdf = pdf_teste();
        assert!(pdf.excluir_paginas(&[1]).is_err());
        assert!(pdf.excluir_paginas(&[2]).is_err());
        assert!(pdf.girar_paginas(&[2], 90).is_err());
        assert_eq!(pdf.total_paginas(), 1);
    }

    #[test]
    fn serializacao_preserva_giro_e_estado() {
        let mut pdf = pdf_teste();
        pdf.girar_paginas(&[1], 90).unwrap();
        let bytes = pdf.serializar().unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        let recarregado = DocumentoPdf::de_bytes(&bytes, Some(PathBuf::from("teste.pdf"))).unwrap();
        assert_eq!(recarregado.total_paginas(), 1);
        let id = recarregado.id_pagina(1).unwrap();
        let graus = recarregado.documento.get_dictionary(id).unwrap()
            .get(b"Rotate").unwrap().as_i64().unwrap();
        assert_eq!(graus, 90);
        assert!(!recarregado.modificado());
        pdf.confirmar_salvo(PathBuf::from("teste.pdf"));
        assert!(!pdf.modificado());
    }
}

/// Descomprime um fluxo zlib (FlateDecode) parando em `teto` bytes: `None` se passa do teto
/// ou se o fluxo está quebrado. Protege contra o fluxo pequeno que infla para gigabytes.
pub(crate) fn inflar_com_teto(dados: &[u8], teto: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut saida = Vec::new();
    flate2::read::ZlibDecoder::new(dados).take(teto + 1).read_to_end(&mut saida).ok()?;
    (saida.len() as u64 <= teto).then_some(saida)
}

#[cfg(test)]
mod testes_teto {
    use lopdf::{dictionary, Object, Stream};

    fn zlib(dados: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        e.write_all(dados).unwrap();
        e.finish().unwrap()
    }

    /// Audit: 10 KB comprimidos que viram 10 MB param no teto; imagem com medidas absurdas não
    /// estoura a conta; anexo grande não é lido pela busca.
    #[test]
    fn fluxo_que_explode_para_no_teto() {
        let bomba = zlib(&vec![0u8; 10 << 20]);
        assert!(bomba.len() < 64 << 10);
        assert!(super::inflar_com_teto(&bomba, 1 << 20).is_none());
        assert_eq!(super::inflar_com_teto(&bomba, 10 << 20).map(|v| v.len()), Some(10 << 20));

        let mut pdf = crate::testes::pdf_teste();
        let imagem = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image",
            "Width" => 4_000_000_000i64, "Height" => 4_000_000_000i64, "BitsPerComponent" => 8, "ColorSpace" => "DeviceRGB",
            "Filter" => "FlateDecode" }, bomba.clone()));
        assert!(crate::otimizar::ler_imagem(&pdf.documento, imagem).is_none());

        let arquivo = pdf.documento.add_object(Stream::new(dictionary! { "Type" => "EmbeddedFile", "Filter" => "FlateDecode" }, bomba));
        let spec = pdf.documento.add_object(dictionary! { "Type" => "Filespec", "F" => Object::string_literal("grande.txt"), "EF" => dictionary! { "F" => arquivo } });
        let nomes = pdf.documento.add_object(dictionary! { "Names" => vec![Object::string_literal("grande.txt"), Object::Reference(spec)] });
        pdf.documento.catalog_mut().unwrap().set("Names", dictionary! { "EmbeddedFiles" => nomes });
        assert!(pdf.anexo_ate(0, 4 << 20).is_none(), "a busca não lê anexo acima do teto");
        assert_eq!(pdf.anexos()[0].tamanho, 10 << 20, "medido descomprimindo até 64 MB");
    }
}

