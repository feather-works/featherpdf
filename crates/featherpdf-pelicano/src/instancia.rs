//! Uma janela só: dois cliques num PDF com o FeatherPDF já aberto viram uma aba nova nele,
//! em vez de outro processo (outros 200–300 MB de RAM).
//!
//! A primeira instância escuta em 127.0.0.1 numa porta qualquer e grava porta e uma senha
//! aleatória em `instancia.txt`, na pasta de configuração do usuário. A seguinte lê o arquivo,
//! manda senha e caminho e sai. Sem a senha (outro usuário da máquina), o pedido é ignorado.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use pelicano::futures::channel::mpsc;

/// Caminhos que chegaram de outra instância; a assinatura em `App::subscription` tira daqui.
static RECEBIDOS: Mutex<Option<mpsc::UnboundedReceiver<PathBuf>>> = Mutex::new(None);

/// O que esta instância gravou em `instancia.txt` (para apagar só o dela ao sair).
static GRAVADO: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Outra janela do FeatherPDF já respondia quando esta começou (sem arquivo na linha de comando, as duas sobem).
static OUTRA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Esta não é a primeira janela aberta: a lista de abas (abas.txt) fica com a outra.
/// shortcut: fechada a primeira, a segunda segue sem gravar a lista até ser reaberta; passar o posto se alguém sentir falta.
pub fn outra_aberta() -> bool { OUTRA.load(std::sync::atomic::Ordering::Relaxed) }

fn arquivo() -> Option<PathBuf> { crate::recentes::pasta_config().map(|p| p.join("instancia.txt")) }

/// Manda `caminho` para o FeatherPDF que já está aberto. `true`: ele recebeu, esta pode sair.
pub fn mandar_para_aberta(caminho: &Path) -> bool {
    let Some(texto) = arquivo().and_then(|a| std::fs::read_to_string(a).ok()) else { return false };
    let mut partes = texto.split_whitespace();
    let (Some(porta), Some(senha)) = (partes.next().and_then(|p| p.parse::<u16>().ok()), partes.next()) else { return false };
    // Relativo ("abrir com" de um terminal) vira absoluto: a outra instância roda em outra pasta.
    let caminho = std::path::absolute(caminho).unwrap_or_else(|_| caminho.to_path_buf());
    let Some(caminho) = caminho.to_str() else { return false };
    let enviar = || -> std::io::Result<bool> {
        let mut c = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, porta)), Duration::from_millis(400))?;
        c.set_read_timeout(Some(Duration::from_secs(2)))?;
        writeln!(c, "{senha}\n{caminho}")?;
        let mut resposta = String::new();
        BufReader::new(c).read_line(&mut resposta)?;
        Ok(resposta.trim() == "ok")
    };
    match enviar() {
        Ok(recebeu) => recebeu,
        // Ninguém escuta na porta: sobra de uma instância que travou. Apaga para a senha não ficar no
        // disco; a `escutar` desta instância grava o novo logo depois.
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => { if let Some(a) = arquivo() { let _ = std::fs::remove_file(a); } false }
        Err(_) => false,
    }
}

/// Passa a escutar os pedidos das próximas instâncias (falhar aqui só desliga o recurso).
pub fn escutar() {
    let Some(destino) = arquivo() else { return };
    // Antes de gravar a nossa porta por cima: a que está lá ainda é um FeatherPDF? (senha e caminho vazio: ela
    // responde "ok" e não abre nada; outro programa que pegou a porta não sabe responder)
    let viva = std::fs::read_to_string(&destino).ok().is_some_and(|t| responde(&t));
    OUTRA.store(viva, std::sync::atomic::Ordering::Relaxed);
    // A primeira segue dona do instancia.txt (duplo clique vai para ela); gravar por cima e apagar ao sair
    // deixaria uma terceira janela sem achar ninguém, reabrindo as mesmas abas.
    if viva { return; }
    let Ok(ouvinte) = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) else { return };
    let Ok(porta) = ouvinte.local_addr().map(|a| a.port()) else { return };
    let senha = senha_aleatoria();
    let _ = destino.parent().map(std::fs::create_dir_all);
    // O temporário da gravação atômica nasce 0644 e só vira 0600 depois: com a pasta 0700 outra conta
    // não lê a senha nem nesse instante.
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; if let Some(p) = destino.parent() { if std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o700)).is_err() { return; } } }
    let linha = format!("{porta} {senha}\n");
    if featherpdf_io::gravar_atomico(&destino, linha.as_bytes()).is_err() { return; }
    let _ = GRAVADO.set(linha);
    // Só o dono lê a senha: com 0644 outra conta da máquina mandaria abrir arquivos nesta janela.
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; if std::fs::set_permissions(&destino, std::fs::Permissions::from_mode(0o600)).is_err() { return; } }
    let (tx, rx) = mpsc::unbounded();
    *RECEBIDOS.lock().unwrap_or_else(|e| e.into_inner()) = Some(rx);
    std::thread::spawn(move || {
        for conexao in ouvinte.incoming().flatten() {
            if let Some(c) = ler_pedido(conexao, &senha) { let _ = tx.unbounded_send(c); }
        }
    });
}

/// `porta senha` (o instancia.txt) atende como FeatherPDF.
fn responde(linha: &str) -> bool {
    let mut partes = linha.split_whitespace();
    let (Some(porta), Some(senha)) = (partes.next().and_then(|p| p.parse::<u16>().ok()), partes.next()) else { return false };
    let conversa = || -> std::io::Result<bool> {
        let mut c = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, porta)), Duration::from_millis(300))?;
        c.set_read_timeout(Some(Duration::from_millis(500)))?;
        write!(c, "{senha}\n\n")?;
        let mut r = String::new();
        BufReader::new(c).read_line(&mut r)?;
        Ok(r.trim() == "ok")
    };
    conversa().unwrap_or(false)
}

/// Ao sair: apaga `instancia.txt` se ainda é o desta instância. Sem isso a senha ficava no disco
/// apontando para uma porta que outro programa pode ocupar depois.
pub fn parar() {
    let (Some(a), Some(nosso)) = (arquivo(), GRAVADO.get()) else { return };
    if std::fs::read_to_string(&a).is_ok_and(|t| &t == nosso) { let _ = std::fs::remove_file(a); }
}

/// Senha e caminho, uma linha cada; responde "ok" só com a senha certa.
fn ler_pedido(conexao: TcpStream, senha: &str) -> Option<PathBuf> {
    conexao.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let leitor = BufReader::new(conexao.try_clone().ok()?);
    let (mut s, mut caminho) = (String::new(), String::new());
    // Teto por pedido: quem conecta sem mandar quebra de linha não enche a memória.
    let mut leitor = std::io::Read::take(leitor, 64 * 1024);
    leitor.read_line(&mut s).ok()?;
    leitor.read_line(&mut caminho).ok()?;
    if s.trim() != senha { return None; }
    let caminho = PathBuf::from(caminho.trim_end_matches(['\r', '\n']));
    let _ = (&conexao).write_all(b"ok\n");
    caminho.is_file().then_some(caminho)
}

/// 128 bits do gerador que o próprio Rust semeia para os HashMap (sem dependência nova).
fn senha_aleatoria() -> String {
    use std::hash::{BuildHasher, Hasher};
    let parte = || { let mut h = std::collections::hash_map::RandomState::new().build_hasher(); h.write_u32(std::process::id()); h.finish() };
    format!("{:016x}{:016x}", parte(), parte())
}

/// Os caminhos recebidos, como fluxo para a assinatura (o receptor sai do lugar uma vez só).
pub fn recebidos() -> impl pelicano::futures::Stream<Item = PathBuf> + Send + 'static {
    use pelicano::futures::StreamExt;
    pelicano::futures::stream::once(async { RECEBIDOS.lock().unwrap_or_else(|e| e.into_inner()).take() })
        .filter_map(|r| async move { r })
        .flatten()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pedido_com_a_senha_certa_entra_e_sem_ela_nao() {
        let ouvinte = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        let arquivo = std::env::current_exe().unwrap();
        let caminho = arquivo.to_str().unwrap().to_string();
        let mandar = move |senha: &'static str| {
            let caminho = caminho.clone();
            std::thread::spawn(move || {
                let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, porta)).unwrap();
                writeln!(c, "{senha}\n{caminho}").unwrap();
                let mut r = String::new();
                let _ = BufReader::new(c).read_line(&mut r);
                r
            })
        };
        let certo = mandar("abc");
        assert_eq!(ler_pedido(ouvinte.accept().unwrap().0, "abc"), Some(arquivo.clone()));
        assert_eq!(certo.join().unwrap().trim(), "ok");
        let errado = mandar("xyz");
        assert_eq!(ler_pedido(ouvinte.accept().unwrap().0, "abc"), None);
        assert_eq!(errado.join().unwrap().trim(), "");
        assert_ne!(senha_aleatoria(), senha_aleatoria());
        // A conferência da janela nova: senha certa e caminho vazio respondem "ok"; porta de outro programa, não.
        let viva = std::thread::spawn(move || responde(&format!("{porta} abc")));
        assert_eq!(ler_pedido(ouvinte.accept().unwrap().0, "abc"), None);
        assert!(viva.join().unwrap());
        let outro = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let p2 = outro.local_addr().unwrap().port();
        let t = std::thread::spawn(move || { let _ = outro.accept(); });
        assert!(!responde(&format!("{p2} abc")));
        t.join().unwrap();
    }
}
