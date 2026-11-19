//! O terminal embutido do Início: roda um comando do PowerShell na pasta da thread, sem janela, e entrega a
//! saída linha a linha. Não é um terminal interativo (sem PTY): cada comando roda até terminar ou ser parado.

use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Out(String),
    Err(String),
    /// O comando terminou com este código de saída (`None` se foi interrompido).
    Exit(Option<i32>),
}

/// Quantas linhas de saída o terminal guarda (o t3code guarda 5.000 por terminal; as mais antigas saem primeiro).
pub const MAX_LINES: usize = 5000;

/// O programa e os argumentos para rodar `command` com o shell escolhido em `RIZOMA_TERMINAL_SHELL` (nome do
/// executável ou caminho completo, sem aspas nem argumentos; o equivalente do `T3CODE_TERMINAL_SHELL`). Vazio ou
/// ausente = PowerShell. `bash`, `sh`, `zsh` e `fish` recebem `-c`; `cmd` recebe `/D /C`; `pwsh` e `powershell` os
/// argumentos do PowerShell. No Git Bash use o `bash.exe` da pasta `bin`, e não o `git-bash.exe`.
pub fn shell_invocation(shell: Option<&str>, command: &str) -> (String, Vec<String>) {
    let shell = shell.map(|s| s.trim().trim_matches('"')).filter(|s| !s.is_empty());
    let Some(shell) = shell else {
        return ("powershell.exe".into(), shell_args(command));
    };
    let name = std::path::Path::new(shell).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let args = match name.as_str() {
        "powershell" | "pwsh" => shell_args(command),
        "cmd" => vec!["/D".into(), "/C".into(), command.to_owned()],
        _ => vec!["-c".into(), command.to_owned()],
    };
    (shell.to_owned(), args)
}

pub struct Run {
    pub lines: mpsc::Receiver<Line>,
    child: Arc<Mutex<Option<Child>>>,
}

impl Run {
    /// Para o comando e os processos que ele abriu.
    pub fn kill(&self) {
        if let Ok(mut slot) = self.child.lock()
            && let Some(child) = slot.as_mut()
        {
            #[cfg(windows)]
            {
                let mut kill = Command::new("taskkill");
                kill.args(["/PID", &child.id().to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null());
                let _ = crate::local::hidden(&mut kill).status();
            }
            let _ = child.kill();
        }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Os argumentos do PowerShell para rodar `command` com a saída em UTF-8.
pub fn shell_args(command: &str) -> Vec<String> {
    vec![
        "-NoLogo".into(),
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-Command".into(),
        format!("[Console]::OutputEncoding = [Text.Encoding]::UTF8; {command}"),
    ]
}

fn pump(reader: impl Read + Send + 'static, sender: mpsc::Sender<Line>, wake: Arc<dyn Fn() + Send + Sync>, error: bool) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for line in BufReader::new(reader).split(b'\n').map_while(Result::ok) {
            let text = String::from_utf8_lossy(&line).trim_end_matches('\r').to_owned();
            let line = if error { Line::Err(text) } else { Line::Out(text) };
            if sender.send(line).is_err() {
                break;
            }
            wake();
        }
    })
}

/// Roda `command` em `cwd`. `wake` é chamado a cada linha nova.
pub fn run(command: &str, cwd: &Path, wake: impl Fn() + Send + Sync + 'static) -> crate::local::Result<Run> {
    if command.trim().is_empty() {
        return Err("Escreva um comando.".into());
    }
    let chosen = std::env::var("RIZOMA_TERMINAL_SHELL").ok();
    let spawn = |program: &str, args: &[String]| {
        let mut process = Command::new(program);
        process.args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        crate::local::hidden(&mut process).spawn()
    };
    let (program, args) = shell_invocation(chosen.as_deref(), command);
    // Se o shell escolhido não abre, cai no PowerShell, como o t3code cai nos shells de sempre.
    let mut child = match spawn(&program, &args) {
        Ok(child) => child,
        Err(_) if chosen.as_deref().is_some_and(|s| !s.trim().is_empty()) => {
            let (program, args) = shell_invocation(None, command);
            spawn(&program, &args)?
        }
        Err(error) => return Err(error.into()),
    };
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let (sender, lines) = mpsc::channel();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
    let out = stdout.map(|s| pump(s, sender.clone(), wake.clone(), false));
    let err = stderr.map(|s| pump(s, sender.clone(), wake.clone(), true));
    let slot = Arc::new(Mutex::new(Some(child)));
    let waiter = slot.clone();
    thread::spawn(move || {
        for handle in [out, err].into_iter().flatten() {
            let _ = handle.join();
        }
        let code = waiter.lock().ok().and_then(|mut slot| slot.take()).and_then(|mut child| child.wait().ok()).and_then(|s| s.code());
        let _ = sender.send(Line::Exit(code));
        wake();
    });
    Ok(Run { lines, child: slot })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn collect(run: &Run) -> Vec<Line> {
        let mut lines = Vec::new();
        while let Ok(line) = run.lines.recv_timeout(Duration::from_secs(30)) {
            let end = matches!(line, Line::Exit(_));
            lines.push(line);
            if end {
                break;
            }
        }
        lines
    }

    #[test]
    fn shell_escolhido_vira_programa_e_argumentos() {
        assert_eq!(shell_invocation(None, "ls").0, "powershell.exe");
        assert_eq!(shell_invocation(Some("   "), "ls").0, "powershell.exe");
        let (program, args) = shell_invocation(Some(r#""C:\Program Files\Git\bin\bash.exe""#), "git status");
        assert_eq!(program, r"C:\Program Files\Git\bin\bash.exe");
        assert_eq!(args, ["-c", "git status"]);
        assert_eq!(shell_invocation(Some("cmd"), "dir").1, ["/D", "/C", "dir"]);
        let (program, args) = shell_invocation(Some("pwsh"), "ls");
        assert_eq!(program, "pwsh");
        assert_eq!(args, shell_args("ls"));
        assert_eq!(MAX_LINES, 5000);
    }

    #[test]
    fn comando_vai_inteiro_com_saida_em_utf8() {
        let args = shell_args("echo \"olá\" | Select-Object -First 1");
        assert_eq!(args.len(), 5);
        assert!(args[4].starts_with("[Console]::OutputEncoding"));
        assert!(args[4].ends_with("echo \"olá\" | Select-Object -First 1"));
        assert!(run("   ", Path::new("."), || {}).is_err(), "comando vazio não roda");
    }

    #[cfg(windows)]
    #[test]
    fn roda_um_comando_e_entrega_saida_erro_e_codigo() {
        let dir = std::env::temp_dir();
        let run = run("Write-Output 'ação 1'; [Console]::Error.WriteLine('aviso'); exit 3", &dir, || {}).unwrap();
        let lines = collect(&run);
        assert!(lines.contains(&Line::Out("ação 1".into())), "{lines:?}");
        assert!(lines.contains(&Line::Err("aviso".into())), "{lines:?}");
        assert_eq!(lines.last(), Some(&Line::Exit(Some(3))));
    }

    #[cfg(windows)]
    #[test]
    fn parar_encerra_um_comando_demorado() {
        let run = run("Start-Sleep -Seconds 60; Write-Output 'tarde'", &std::env::temp_dir(), || {}).unwrap();
        std::thread::sleep(Duration::from_millis(700));
        let started = std::time::Instant::now();
        run.kill();
        let lines = collect(&run);
        assert!(started.elapsed() < Duration::from_secs(15), "parou logo");
        assert!(!lines.contains(&Line::Out("tarde".into())));
        assert!(matches!(lines.last(), Some(Line::Exit(_))));
    }
}
