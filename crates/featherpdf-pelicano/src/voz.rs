//! Ler em voz alta pela voz que o sistema já tem (nada de rede): speech-dispatcher ou espeak-ng no
//! Linux, `say` no macOS e System.Speech no Windows.

use std::cell::RefCell;
use std::process::{Child, Command, Stdio};

/// A fala em andamento (o processo que está falando).
#[derive(Default)]
pub struct Voz(RefCell<Option<Child>>);

impl Voz {
    /// Ainda falando: o processo não terminou (a tela pergunta a cada desenho, por isso o `RefCell`).
    pub fn falando(&self) -> bool {
        let mut f = self.0.borrow_mut();
        let terminou = f.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None)));
        if terminou { *f = None; }
        f.is_some()
    }

    /// Para o que estiver falando e começa `texto`, na língua `idioma` ("pt-BR", "en-US"…).
    pub fn falar(&mut self, texto: &str, idioma: &str) -> Result<(), String> {
        self.parar();
        let texto = texto.trim();
        if texto.is_empty() { return Err("Esta página não tem texto para ler (pode ser imagem: faça o OCR antes).".into()); }
        // shortcut: a página inteira vai como argumento; uma página tem no máximo algumas dezenas de KB.
        let lingua = idioma.split('-').next().unwrap_or("pt");
        let tentativas: Vec<Command> = if cfg!(target_os = "windows") {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-Command", "Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak([Console]::In.ReadToEnd())"]);
            vec![c]
        } else if cfg!(target_os = "macos") {
            let mut c = Command::new("say");
            c.arg(texto);
            vec![c]
        } else {
            let mut spd = Command::new("spd-say");
            spd.args(["-w", "-l", lingua, "--", texto]);
            let mut espeak = Command::new("espeak-ng");
            espeak.args(["-v", lingua, "--", texto]);
            vec![spd, espeak]
        };
        for mut c in tentativas {
            let windows = cfg!(target_os = "windows");
            // Sem isto o Windows abre uma janela de console preta enquanto o PowerShell fala.
            #[cfg(windows)]
            { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
            c.stdin(if windows { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::null()).stderr(Stdio::null());
            if let Ok(mut filho) = c.spawn() {
                if windows {
                    use std::io::Write;
                    if let Some(mut entrada) = filho.stdin.take() { let _ = entrada.write_all(texto.as_bytes()); }
                }
                *self.0.borrow_mut() = Some(filho);
                return Ok(());
            }
        }
        Err(if cfg!(target_os = "linux") {
            "Não achei voz no sistema: instale o speech-dispatcher (spd-say) ou o espeak-ng.".into()
        } else {
            "Não consegui usar a voz do sistema.".into()
        })
    }

    /// Cala. O speech-dispatcher fala num serviço à parte: matar o cliente não basta, ele recebe o cancelar.
    pub fn parar(&mut self) {
        if let Some(mut filho) = self.0.borrow_mut().take() {
            let _ = filho.kill();
            let _ = filho.wait();
            if cfg!(target_os = "linux") {
                let _ = Command::new("spd-say").arg("-C").stdout(Stdio::null()).stderr(Stdio::null()).status();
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
