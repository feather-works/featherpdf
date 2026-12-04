//! Ler em voz alta pela voz que o sistema já tem (nada de rede): speech-dispatcher ou espeak-ng no
//! Linux, `say` no macOS e System.Speech no Windows.

use std::cell::RefCell;
use std::process::{Child, Command, Stdio};

/// A fala em andamento: o processo e se é o speech-dispatcher (que fala num serviço à parte).
#[derive(Default)]
pub struct Voz(RefCell<Option<(Child, bool)>>);

impl Voz {
    /// Ainda falando: o processo não terminou (a tela pergunta a cada desenho, por isso o `RefCell`).
    pub fn falando(&self) -> bool {
        let mut f = self.0.borrow_mut();
        let terminou = f.as_mut().is_some_and(|(c, _)| !matches!(c.try_wait(), Ok(None)));
        if terminou { *f = None; }
        f.is_some()
    }

    /// Para o que estiver falando e começa `texto`, na língua `idioma` ("pt-BR", "en-US"…).
    /// O texto vai pela entrada padrão (como argumento, página densa passava do limite de 128 KB).
    pub fn falar(&mut self, texto: &str, idioma: &str) -> Result<(), String> {
        self.parar();
        let texto = texto.trim();
        if texto.is_empty() { return Err("Esta página não tem texto para ler (pode ser imagem: faça o OCR antes).".into()); }
        // Com só "pt" o sistema escolhe o português de Portugal; o espanhol da voz é "es", sem país.
        let lingua = if idioma.starts_with("es") { "es" } else { idioma };
        let tentativas: Vec<(Command, bool)> = if cfg!(target_os = "windows") {
            let mut c = Command::new("powershell");
            // Sem o UTF-8, o PowerShell lê a entrada na página de código OEM e "ação" sai errado.
            c.args(["-NoProfile", "-Command", "[Console]::InputEncoding=[Text.Encoding]::UTF8; Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak([Console]::In.ReadToEnd())"]);
            vec![(c, false)]
        } else if cfg!(target_os = "macos") {
            let mut c = Command::new("say");
            c.args(["-f", "-"]);
            vec![(c, false)]
        } else {
            // espeak-ng primeiro: calar é só matar o processo. O speech-dispatcher fala por um serviço
            // compartilhado (o do leitor de tela também).
            let mut espeak = Command::new("espeak-ng");
            espeak.args(["-v", &lingua.to_lowercase(), "--stdin"]);
            let mut spd = Command::new("spd-say");
            spd.args(["-w", "-e", "-l", lingua]);
            vec![(espeak, false), (spd, true)]
        };
        for (mut c, servico) in tentativas {
            // Sem isto o Windows abre uma janela de console preta enquanto o PowerShell fala.
            #[cfg(windows)]
            { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
            c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
            if let Ok(mut filho) = c.spawn() {
                // Escreve fora da thread da tela: o programa pode demorar a começar a ler.
                if let Some(mut entrada) = filho.stdin.take() {
                    let texto = texto.to_string();
                    std::thread::spawn(move || { use std::io::Write; let _ = entrada.write_all(texto.as_bytes()); });
                }
                *self.0.borrow_mut() = Some((filho, servico));
                return Ok(());
            }
        }
        Err(if cfg!(target_os = "linux") {
            "Não achei voz no sistema: instale o speech-dispatcher (spd-say) ou o espeak-ng.".into()
        } else {
            "Não consegui usar a voz do sistema.".into()
        })
    }

    /// Cala. Pelo speech-dispatcher, matar o cliente não basta: o serviço recebe o cancelar (sem esperar a resposta).
    pub fn parar(&mut self) {
        if let Some((mut filho, servico)) = self.0.borrow_mut().take() {
            let _ = filho.kill();
            let _ = filho.wait();
            if servico {
                let _ = Command::new("spd-say").arg("-C").stdout(Stdio::null()).stderr(Stdio::null()).spawn()
                    .map(|mut c| std::thread::spawn(move || c.wait()));
            }
        }
    }
}

impl Drop for Voz {
    fn drop(&mut self) { self.parar(); }
}

#[cfg(test)]
mod testes {
    #[test]
    fn pagina_sem_texto_nao_chama_a_voz() {
        let mut v = super::Voz::default();
        assert!(v.falar("  \n ", "pt-BR").is_err());
        assert!(!v.falando());
        v.parar(); // sem fala: não faz nada
    }
}
