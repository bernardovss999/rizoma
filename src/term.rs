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

// ---------------------------------------------------------------------------------------------------------------------
// Sessão interativa (abas do terminal): um shell que continua aberto entre um comando e outro.
// ---------------------------------------------------------------------------------------------------------------------

/// O que uma sessão entrega à janela.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Out(String),
    Err(String),
    /// Texto sem quebra de linha ainda (um prompt como `Nome: `). Vazio quando a linha fechou.
    Partial(String),
    /// O shell terminou (código de saída, se houver).
    Exit(Option<i32>),
}

/// Tira as sequências de controle do terminal (cores, cursor, título) e fica com o texto depois do último `\r`.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next() {
                Some('[') => {
                    for n in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&n) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(n) = chars.next() {
                        if n == '\x07' {
                            break;
                        }
                        if n == '\x1b' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => {
                // CR no fim da linha (o CRLF do Windows) some; CR no meio volta ao começo (barra de progresso).
                if matches!(chars.peek(), Some('\n') | None) {
                    continue;
                }
                out.clear();
            }
            c if c.is_control() && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// O shell de uma sessão, com os argumentos para ler os comandos da entrada padrão.
pub fn session_invocation(shell: Option<&str>) -> (String, Vec<String>) {
    let shell = shell.map(|s| s.trim().trim_matches('"')).filter(|s| !s.is_empty());
    let Some(shell) = shell else {
        return ("powershell.exe".into(), powershell_session_args());
    };
    let name = std::path::Path::new(shell).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let args = match name.as_str() {
        "powershell" | "pwsh" => powershell_session_args(),
        "cmd" => vec!["/D".into(), "/Q".into()],
        "bash" | "zsh" | "fish" | "sh" => vec!["-i".into()],
        _ => Vec::new(),
    };
    (shell.to_owned(), args)
}

fn powershell_session_args() -> Vec<String> {
    vec!["-NoLogo".into(), "-NoProfile".into(), "-Command".into(), "-".into()]
}

pub struct Session {
    pub events: mpsc::Receiver<Event>,
    stdin: Arc<Mutex<Option<std::process::ChildStdin>>>,
    child: Arc<Mutex<Option<Child>>>,
    /// O cmd só entende fim de linha CRLF na entrada.
    crlf: bool,
}

impl Session {
    /// Escreve uma linha na entrada do shell. `false` se o shell já fechou.
    pub fn send_line(&self, line: &str) -> bool {
        use std::io::Write;
        let Ok(mut slot) = self.stdin.lock() else { return false };
        match slot.as_mut() {
            Some(stdin) => write!(stdin, "{line}{}", if self.crlf { "
" } else { "
" }).and_then(|_| stdin.flush()).is_ok(),
            None => false,
        }
    }

    /// Fecha o shell e tudo o que ele abriu.
    pub fn kill(&self) {
        if let Ok(mut slot) = self.stdin.lock() {
            slot.take();
        }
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

impl Drop for Session {
    fn drop(&mut self) {
        self.kill();
    }
}

fn pump_events(mut reader: impl Read + Send + 'static, sender: mpsc::Sender<Event>, wake: Arc<dyn Fn() + Send + Sync>, error: bool) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut pending: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let n = match reader.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            pending.extend_from_slice(&chunk[..n]);
            while let Some(at) = pending.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = pending.drain(..=at).collect();
                let text = strip_ansi(&String::from_utf8_lossy(&line[..line.len() - 1]));
                let event = if error { Event::Err(text) } else { Event::Out(text) };
                if sender.send(event).is_err() {
                    return;
                }
            }
            if !error && sender.send(Event::Partial(strip_ansi(&String::from_utf8_lossy(&pending)))).is_err() {
                return;
            }
            wake();
        }
    })
}

/// Abre um shell que fica rodando em `cwd`. `wake` é chamado quando chega saída nova.
pub fn start_session(cwd: &Path, wake: impl Fn() + Send + Sync + 'static) -> crate::local::Result<Session> {
    start_session_with(std::env::var("RIZOMA_TERMINAL_SHELL").ok(), cwd, wake)
}

/// Como `start_session`, com o shell dado (`None` = PowerShell).
pub fn start_session_with(chosen: Option<String>, cwd: &Path, wake: impl Fn() + Send + Sync + 'static) -> crate::local::Result<Session> {
    let spawn = |program: &str, args: &[String]| {
        let mut process = Command::new(program);
        process.args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        crate::local::hidden(&mut process).spawn()
    };
    let (program, args) = session_invocation(chosen.as_deref());
    let mut child = match spawn(&program, &args) {
        Ok(child) => child,
        Err(_) if chosen.as_deref().is_some_and(|s| !s.trim().is_empty()) => {
            let (program, args) = session_invocation(None);
            spawn(&program, &args)?
        }
        Err(error) => return Err(error.into()),
    };
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let (sender, events) = mpsc::channel();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
    let out = stdout.map(|s| pump_events(s, sender.clone(), wake.clone(), false));
    let err = stderr.map(|s| pump_events(s, sender.clone(), wake.clone(), true));
    let stdin = Arc::new(Mutex::new(stdin));
    let slot = Arc::new(Mutex::new(Some(child)));
    let waiter = slot.clone();
    thread::spawn(move || {
        for handle in [out, err].into_iter().flatten() {
            let _ = handle.join();
        }
        let code = waiter.lock().ok().and_then(|mut slot| slot.take()).and_then(|mut child| child.wait().ok()).and_then(|s| s.code());
        let _ = sender.send(Event::Exit(code));
        wake();
    });
    let name = program.to_lowercase();
    let session = Session { events, stdin, child: slot, crlf: std::path::Path::new(&name).file_stem().is_some_and(|s| s == "cmd") };
    if name.contains("powershell") || name.contains("pwsh") {
        session.send_line("[Console]::OutputEncoding = [Console]::InputEncoding = [Text.Encoding]::UTF8; $ProgressPreference = 'SilentlyContinue'");
    }
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn tira_cores_cursor_e_titulo_do_texto() {
        assert_eq!(strip_ansi("\x1b[32mverde\x1b[0m e \x1b[1;31mvermelho\x1b[0m"), "verde e vermelho");
        assert_eq!(strip_ansi("\x1b]0;título\x07texto"), "texto");
        assert_eq!(strip_ansi("10%\r50%\r100%"), "100%");
        assert_eq!(strip_ansi("linha\r"), "linha", "o CR do fim da linha não apaga o texto (o cmd mostrava linhas vazias)");
        assert_eq!(strip_ansi("com\ttab \x1b[2Kok"), "com\ttab ok");
    }

    #[test]
    fn sessao_usa_o_shell_escolhido() {
        assert_eq!(session_invocation(None).0, "powershell.exe");
        assert_eq!(session_invocation(Some("cmd")).1, ["/D", "/Q"]);
        assert_eq!(session_invocation(Some(r"C:\Program Files\Git\bin\bash.exe")).1, ["-i"]);
    }

    fn drain_until(session: &Session, wanted: &str) -> Vec<Event> {
        let mut events = Vec::new();
        while let Ok(event) = session.events.recv_timeout(Duration::from_secs(30)) {
            let hit = matches!(&event, Event::Out(t) if t.to_lowercase().contains(wanted));
            let end = matches!(event, Event::Exit(_));
            events.push(event);
            if hit || end {
                break;
            }
        }
        events
    }

    #[cfg(windows)]
    #[test]
    fn sessao_guarda_o_estado_entre_comandos() {
        // Com cmd, que não depende do PowerShell: a variável e a pasta continuam entre um comando e outro.
        let session = start_session_with(Some("cmd".into()), &std::env::temp_dir(), || {}).unwrap();
        assert!(session.send_line("set NOME=ola"));
        assert!(session.send_line("echo oi %NOME%"));
        let events = drain_until(&session, "oi ola");
        assert!(events.iter().any(|e| matches!(e, Event::Out(t) if t.ends_with("oi ola"))), "{events:?}"); // o cmd mostra o prompt antes
        assert!(session.send_line("cd /d %TEMP% & cd"));
        let events = drain_until(&session, "temp");
        assert!(events.iter().any(|e| matches!(e, Event::Out(t) if t.to_lowercase().contains("temp"))), "{events:?}");
        session.kill();
        assert!(!session.send_line("x"), "depois de fechar a entrada não aceita mais");
    }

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
