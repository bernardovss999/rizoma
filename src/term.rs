//! Execução de comandos e sessões interativas em PTY para o terminal embutido do Início.

use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc},
    thread,
};

use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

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
            crate::sessions::kill_tree(child.id());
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

/// O maior tamanho de uma linha do terminal. Uma barra de progresso com `\r` e sem `\n` não pode virar um `Vec` sem fim.
const LINHA_MAX: usize = 8 * 1024 * 1024;

/// Lê linhas separadas por `\n` (o `\n` sai), cortando em `teto` bytes o que passar disso e descartando o resto da linha.
pub(crate) fn linhas_com_teto(source: impl Read, teto: usize, mut on_line: impl FnMut(&[u8]) -> bool) {
    let mut reader = BufReader::new(source);
    let mut raw = Vec::new();
    let mut descartando = false;
    loop {
        raw.clear();
        match (&mut reader).take(teto as u64).read_until(b'\n', &mut raw) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let completa = raw.last() == Some(&b'\n');
                if descartando {
                    descartando = !completa;
                    continue;
                }
                descartando = !completa && raw.len() >= teto;
                if completa {
                    raw.pop();
                }
                if !on_line(&raw) {
                    return;
                }
            }
        }
    }
}

fn pump(reader: impl Read + Send + 'static, sender: mpsc::Sender<Line>, wake: Arc<dyn Fn() + Send + Sync>, error: bool) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        linhas_com_teto(reader, LINHA_MAX, |line| {
            let text = String::from_utf8_lossy(line).trim_end_matches('\r').to_owned();
            let line = if error { Line::Err(text) } else { Line::Out(text) };
            if sender.send(line).is_err() {
                return false;
            }
            wake();
            true
        });
    })
}

/// Roda `command` em `cwd` usando o shell informado (`None` = PowerShell padrão). `wake` é chamado a cada linha nova.
pub(crate) fn run_with_shell(command: &str, cwd: &Path, chosen: Option<&str>, wake: impl Fn() + Send + Sync + 'static) -> crate::local::Result<Run> {
    if command.trim().is_empty() {
        return Err("Escreva um comando.".into());
    }
    let spawn = |program: &str, args: &[String]| {
        let mut process = Command::new(program);
        process.args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        crate::local::hidden(&mut process).spawn()
    };
    let (program, args) = shell_invocation(chosen, command);
    // Se o shell escolhido não abre, cai no PowerShell, como o t3code cai nos shells de sempre.
    let mut child = match spawn(&program, &args) {
        Ok(child) => child,
        Err(_) if chosen.is_some_and(|s| !s.trim().is_empty()) => {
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

/// Roda `command` em `cwd`. `wake` é chamado a cada linha nova.
pub fn run(command: &str, cwd: &Path, wake: impl Fn() + Send + Sync + 'static) -> crate::local::Result<Run> {
    let chosen = std::env::var("RIZOMA_TERMINAL_SHELL").ok();
    run_with_shell(command, cwd, chosen.as_deref(), wake)
}

// ---------------------------------------------------------------------------------------------------------------------
// Sessão interativa: shell real em ConPTY/PTY, com tela ANSI e entrada de teclas.

/// Saída textual compatível com os testes e consumidores de linha do terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Out(String),
    Err(String),
    /// Texto sem quebra de linha ainda (um prompt como `Nome: `).
    Partial(String),
    Exit(Option<i32>),
}

/// Tira sequências ANSI e mantém o texto depois do último `\r`.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next() {
                Some('[') => {
                    for n in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&n) { break; }
                    }
                }
                Some(']') => {
                    while let Some(n) = chars.next() {
                        if n == '\x07' { break; }
                        if n == '\x1b' { chars.next(); break; }
                    }
                }
                _ => {}
            },
            '\r' => {
                if matches!(chars.peek(), Some('\n') | None) { continue; }
                out.clear();
            }
            c if c.is_control() && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// Shell disponível no seletor do terminal. Caminhos externos continuam aceitos por variável de ambiente.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellChoice {
    PowerShell,
    Cmd,
    Bash,
    Custom(String),
}

impl Default for ShellChoice {
    fn default() -> Self {
        std::env::var("RIZOMA_TERMINAL_SHELL").ok().map(Self::from_setting).unwrap_or(Self::PowerShell)
    }
}

impl ShellChoice {
    pub fn from_setting(value: String) -> Self {
        let trimmed = value.trim().trim_matches('"');
        let name = trimmed.rsplit(['/', char::from(92)]).next().unwrap_or(trimmed).trim_end_matches(".exe").to_lowercase();
        match name.as_str() {
            "powershell" | "pwsh" => Self::PowerShell,
            "cmd" => Self::Cmd,
            "bash" | "git-bash" => Self::Bash,
            _ => Self::Custom(trimmed.to_owned()),
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::PowerShell => "PowerShell",
            Self::Cmd => "Prompt de comando",
            Self::Bash => "Bash",
            Self::Custom(_) => "Shell personalizado",
        }
    }

    pub fn program(&self) -> &str {
        match self {
            Self::PowerShell => "powershell.exe",
            Self::Cmd => "cmd.exe",
            Self::Bash => "bash.exe",
            Self::Custom(program) => program,
        }
    }
}

/// O shell escolhido e os argumentos que o deixam interativo no PTY.
pub fn session_invocation(shell: Option<&str>) -> (String, Vec<String>) {
    let shell = shell.map(|s| s.trim().trim_matches('"')).filter(|s| !s.is_empty());
    let Some(shell) = shell else { return ("powershell.exe".into(), vec!["-NoLogo".into(), "-NoProfile".into()]); };
    let name = shell.rsplit(['/', char::from(92)]).next().unwrap_or(shell).trim_end_matches(".exe").to_lowercase();
    let args = match name.as_str() {
        "powershell" | "pwsh" => vec!["-NoLogo".into(), "-NoProfile".into()],
        "cmd" => vec!["/D".into(), "/Q".into(), "/K".into()],
        "bash" | "zsh" | "fish" | "sh" => vec!["-i".into()],
        _ => Vec::new(),
    };
    (shell.to_owned(), args)
}

/// Git instala `bash.exe` em `Git\\bin`, que nem sempre está na busca do Windows.
/// Procura caminhos de instalação comuns e as pastas do PATH antes de iniciar a aba.
fn resolve_session_program(program: &str) -> String {
    let name = program.rsplit(['/', char::from(92)]).next().unwrap_or(program);
    if !name.eq_ignore_ascii_case("bash.exe") || Path::new(program).is_file() {
        return program.to_owned();
    }
    let mut candidates = Vec::new();
    for root in [std::env::var_os("ProgramFiles"), std::env::var_os("ProgramFiles(x86)"), std::env::var_os("LOCALAPPDATA")].into_iter().flatten() {
        let root = Path::new(&root);
        candidates.push(root.join("Git").join("bin").join("bash.exe"));
        candidates.push(root.join("Programs").join("Git").join("bin").join("bash.exe"));
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|folder| folder.join("bash.exe")));
    }
    candidates.into_iter().find(|candidate| candidate.is_file())
        .map(|candidate| candidate.to_string_lossy().into_owned())
        .unwrap_or_else(|| program.to_owned())
}

const INITIAL_ROWS: u16 = 24;
const INITIAL_COLS: u16 = 80;
const SCROLLBACK_ROWS: usize = MAX_LINES;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenCell {
    pub text: String,
    pub fg: vt100::Color,
    pub bg: vt100::Color,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
    pub wide: bool,
    pub continuation: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenFrame {
    pub rows: u16,
    pub cols: u16,
    pub cells: Vec<ScreenCell>,
    pub cursor: Option<(u16, u16)>,
    pub application_cursor: bool,
    pub bracketed_paste: bool,
    pub scrollback: usize,
    pub scrollback_len: usize,
}

impl ScreenFrame {
    pub fn cell(&self, row: u16, col: u16) -> Option<&ScreenCell> {
        if row >= self.rows || col >= self.cols { return None; }
        self.cells.get(usize::from(row) * usize::from(self.cols) + usize::from(col))
    }
}

enum Control {
    Write(Vec<u8>),
    Resize(u16, u16),
    Scroll(isize),
    Clear,
    Stop,
}

pub struct Session {
    /// Canal de texto para o histórico legado; a visualização usa a tela ANSI.
    pub events: mpsc::Receiver<Event>,
    screen: Arc<Mutex<vt100::Parser>>,
    control: mpsc::Sender<Control>,
    killer: Arc<Mutex<Box<dyn ChildKiller + Send + Sync>>>,
    exit: Arc<Mutex<Option<Option<i32>>>>,
    changed: Arc<AtomicBool>,
}

impl Session {
    /// Envia bytes como teclas para o shell sem bloquear a janela.
    pub fn send_bytes(&self, bytes: &[u8]) -> bool {
        self.control.send(Control::Write(bytes.to_vec())).is_ok()
    }

    /// Escreve uma linha na entrada do shell, útil em automação e testes.
    pub fn send_line(&self, line: &str) -> bool {
        let mut bytes = line.as_bytes().to_vec();
        bytes.extend_from_slice(if cfg!(windows) { b"\r\n".as_slice() } else { b"\r".as_slice() });
        self.send_bytes(&bytes)
    }

    /// Envia Ctrl+C ao processo em primeiro plano sem fechar o shell.
    pub fn interrupt(&self) -> bool { self.send_bytes(&[0x03]) }

    /// Solicita novo tamanho; o resize do sistema ocorre no worker do PTY.
    pub fn resize(&self, cols: u16, rows: u16) -> bool {
        self.control.send(Control::Resize(rows.max(1), cols.max(1))).is_ok()
    }

    pub fn scroll(&self, rows: isize) -> bool {
        rows != 0 && self.control.send(Control::Scroll(rows)).is_ok()
    }

    /// Limpa a tela e o scrollback pelo parser local.
    pub fn clear(&self) -> bool { self.control.send(Control::Clear).is_ok() }

    pub fn take_changed(&self) -> bool { self.changed.swap(false, Ordering::AcqRel) }

    pub fn exit_status(&self) -> Option<Option<i32>> {
        let status = self.exit.lock().ok()?;
        *status
    }

    /// Copia só a tela visível; o scrollback não é clonado a cada quadro.
    pub fn screen_frame(&self) -> ScreenFrame {
        let parser = self.screen.lock().unwrap_or_else(|e| e.into_inner());
        let screen = parser.screen();
        let (rows, cols) = screen.size();
        let rows = rows.get();
        let cols = cols.get();
        let mut cells = Vec::with_capacity(usize::from(rows) * usize::from(cols));
        for row in 0..rows {
            for col in 0..cols {
                let cell = screen.cell(row, col);
                cells.push(match cell {
                    Some(cell) => ScreenCell {
                        text: cell.contents().to_owned(), fg: cell.fgcolor(), bg: cell.bgcolor(),
                        bold: cell.bold(), dim: cell.dim(), italic: cell.italic(), underline: cell.underline(),
                        inverse: cell.inverse(), wide: cell.is_wide(), continuation: cell.is_wide_continuation(),
                    },
                    None => ScreenCell {
                        text: String::new(), fg: vt100::Color::Default, bg: vt100::Color::Default,
                        bold: false, dim: false, italic: false, underline: false, inverse: false,
                        wide: false, continuation: false,
                    },
                });
            }
        }
        let cursor = if screen.hide_cursor() || screen.scrollback() > 0 { None } else { Some(screen.cursor_position()) };
        ScreenFrame {
            rows, cols, cells, cursor, application_cursor: screen.application_cursor(),
            bracketed_paste: screen.bracketed_paste(), scrollback: screen.scrollback(),
            scrollback_len: screen.scrollback_len(),
        }
    }

    /// Fecha o processo e os filhos; usado ao fechar a aba.
    pub fn kill(&self) {
        if let Ok(mut killer) = self.killer.lock() { let _ = killer.kill(); }
        let _ = self.control.send(Control::Stop);
    }
}

impl Drop for Session {
    fn drop(&mut self) { self.kill(); }
}

fn emit_legacy_text(sender: &mpsc::SyncSender<Event>, text: String) {
    let _ = sender.try_send(Event::Out(strip_ansi(&text)));
}

/// Saída sem quebra de linha (barra de progresso com retorno de carro, tela redesenhada) que passa de `max` bytes vira uma linha
/// completa em vez de crescer sem fim, o que também deixava a cada leitura mais lenta (o parcial relia tudo).
/// Corta num limite de caractere UTF-8 e deixa o que sobra para a próxima leitura.
fn drain_oversized(pending: &mut Vec<u8>, max: usize) -> Option<String> {
    if pending.len() <= max {
        return None;
    }
    let mut cut = max;
    // No máximo 3 bytes de continuação: um caractere UTF-8 tem até 4 bytes.
    while cut > max.saturating_sub(4) && cut > 0 && (pending[cut] & 0b1100_0000) == 0b1000_0000 {
        cut -= 1;
    }
    let head: Vec<u8> = pending.drain(..cut).collect();
    Some(String::from_utf8_lossy(&head).into_owned())
}

fn cursor_report_queries(tail: &mut Vec<u8>, bytes: &[u8]) -> (usize, usize) {
    let mut scan = std::mem::take(tail);
    scan.extend_from_slice(bytes);
    let (mut standard, mut private) = (0, 0);
    let mut index = 0;
    while index < scan.len() {
        if scan[index..].starts_with(b"\x1b[?6n") {
            private += 1;
            index += 5;
        } else if scan[index..].starts_with(b"\x1b[6n") {
            standard += 1;
            index += 4;
        } else {
            index += 1;
        }
    }
    // Só fica para a próxima leitura o começo de uma consulta ainda incompleta: uma inteira já foi contada.
    let sobra = (1..=scan.len().min(4)).rev().find(|&n| {
        let fim = &scan[scan.len() - n..];
        [&b"\x1b[6n"[..], b"\x1b[?6n"].iter().any(|consulta| n < consulta.len() && consulta.starts_with(fim))
    });
    *tail = scan[scan.len() - sobra.unwrap_or(0)..].to_vec();
    (standard, private)
}

const MAX_PENDING: usize = 16 * 1024;

fn pump_pty(
    mut reader: impl Read + Send + 'static,
    screen: Arc<Mutex<vt100::Parser>>,
    sender: mpsc::SyncSender<Event>,
    control: mpsc::Sender<Control>,
    changed: Arc<AtomicBool>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let mut pending: Vec<u8> = Vec::new();
    let mut query_tail = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = match reader.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        if let Ok(mut parser) = screen.lock() { parser.process(&chunk[..n]); }
        let (standard_queries, private_queries) = cursor_report_queries(&mut query_tail, &chunk[..n]);
        if standard_queries + private_queries > 0 {
            let response = screen.lock().ok().map(|parser| {
                let (row, col) = parser.screen().cursor_position();
                (format!("\x1b[{};{}R", row + 1, col + 1).into_bytes(), format!("\x1b[?{};{}R", row + 1, col + 1).into_bytes())
            }).unwrap_or_else(|| (b"\x1b[1;1R".to_vec(), b"\x1b[?1;1R".to_vec()));
            for _ in 0..standard_queries { let _ = control.send(Control::Write(response.0.clone())); }
            for _ in 0..private_queries { let _ = control.send(Control::Write(response.1.clone())); }
        }
        pending.extend_from_slice(&chunk[..n]);
        while let Some(at) = pending.iter().position(|byte| *byte == b'\n') {
            let mut line: Vec<u8> = pending.drain(..=at).collect();
            line.pop();
            if line.last() == Some(&b'\r') { line.pop(); }
            emit_legacy_text(&sender, String::from_utf8_lossy(&line).into_owned());
        }
        if let Some(text) = drain_oversized(&mut pending, MAX_PENDING) {
            emit_legacy_text(&sender, text);
        }
        let partial = strip_ansi(&String::from_utf8_lossy(&pending));
        let _ = sender.try_send(Event::Partial(partial));
        changed.store(true, Ordering::Release);
        wake();
    }
    if !pending.is_empty() { emit_legacy_text(&sender, String::from_utf8_lossy(&pending).into_owned()); }
}

/// Abre um shell interativo em PTY/ConPTY. `wake` é chamado quando o buffer muda.
pub fn start_session(cwd: &Path, wake: impl Fn() + Send + Sync + 'static) -> crate::local::Result<Session> {
    start_session_with(std::env::var("RIZOMA_TERMINAL_SHELL").ok(), cwd, wake)
}

/// Como `start_session`, com o shell dado (`None` = PowerShell).
pub fn start_session_with(chosen: Option<String>, cwd: &Path, wake: impl Fn() + Send + Sync + 'static) -> crate::local::Result<Session> {
    let (program, args) = session_invocation(chosen.as_deref());
    let program = resolve_session_program(&program);
    let pty_system = native_pty_system();
    let pair = pty_system.openpty(PtySize { rows: INITIAL_ROWS, cols: INITIAL_COLS, pixel_width: 0, pixel_height: 0 })?;
    let mut command = CommandBuilder::new(&program);
    command.args(&args);
    command.cwd(cwd);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "Rizoma");
    let mut child = pair.slave.spawn_command(command)?;
    let killer = Arc::new(Mutex::new(child.clone_killer()));
    let reader = pair.master.try_clone_reader()?;
    let writer = pair.master.take_writer()?;
    let master: Box<dyn MasterPty + Send> = pair.master;
    let screen = Arc::new(Mutex::new(vt100::Parser::new(
        std::num::NonZeroU16::new(INITIAL_ROWS).unwrap(),
        std::num::NonZeroU16::new(INITIAL_COLS).unwrap(),
        SCROLLBACK_ROWS,
    )));
    let (event_sender, events) = mpsc::sync_channel(64);
    let (control, controls) = mpsc::channel();
    let changed = Arc::new(AtomicBool::new(true));
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);

    let read_screen = screen.clone();
    let read_changed = changed.clone();
    let read_wake = wake.clone();
    let read_events = event_sender.clone();
    let read_control = control.clone();
    thread::spawn(move || pump_pty(reader, read_screen, read_events, read_control, read_changed, read_wake));

    let exit = Arc::new(Mutex::new(None));
    let exit_for_waiter = exit.clone();
    let changed_for_waiter = changed.clone();
    let wake_for_waiter = wake.clone();
    let control_for_waiter = control.clone();
    let wait_events = event_sender.clone();
    thread::spawn(move || {
        let code = child.wait().ok().map(|status| status.exit_code() as i32);
        if let Ok(mut value) = exit_for_waiter.lock() { *value = Some(code); }
        let _ = wait_events.try_send(Event::Exit(code));
        let _ = control_for_waiter.send(Control::Stop);
        changed_for_waiter.store(true, Ordering::Release);
        wake_for_waiter();
    });

    let write_screen = screen.clone();
    let write_changed = changed.clone();
    let write_events = event_sender.clone();
    let write_wake = wake.clone();
    thread::spawn(move || {
        let mut writer = writer;
        let master = master;
        while let Ok(action) = controls.recv() {
            match action {
                Control::Write(bytes) => {
                    if writer.write_all(&bytes).and_then(|_| writer.flush()).is_err() {
                        let _ = write_events.try_send(Event::Err("falha ao escrever no shell".into()));
                    } else if let Ok(mut parser) = write_screen.lock() {
                        parser.screen_mut().set_scrollback(0);
                    }
                }
                Control::Resize(rows, cols) => {
                    let size = PtySize { rows, cols, pixel_width: 0, pixel_height: 0 };
                    let _ = master.resize(size);
                    if let Ok(mut parser) = write_screen.lock() {
                        parser.set_size(std::num::NonZeroU16::new(rows.max(1)).unwrap_or(std::num::NonZeroU16::MIN), std::num::NonZeroU16::new(cols.max(1)).unwrap_or(std::num::NonZeroU16::MIN));
                    }
                    write_changed.store(true, Ordering::Release);
                    write_wake();
                }
                Control::Scroll(delta) => {
                    if let Ok(mut parser) = write_screen.lock() {
                        let screen = parser.screen_mut();
                        let current = screen.scrollback() as isize;
                        let target = (current + delta).clamp(0, screen.scrollback_len() as isize) as usize;
                        screen.set_scrollback(target);
                    }
                    write_changed.store(true, Ordering::Release);
                    write_wake();
                }
                Control::Clear => {
                    if let Ok(mut parser) = write_screen.lock() { parser.process(b"\x1b[H\x1b[2J\x1b[3J"); }
                    write_changed.store(true, Ordering::Release);
                    write_wake();
                }
                Control::Stop => break,
            }
        }
    });

    Ok(Session { events, screen, control, killer, exit, changed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    // Bug original: saída sem quebra de linha (progresso com retorno de carro) se acumulava sem limite e cada leitura relia o acúmulo inteiro.
    #[test]
    fn saida_sem_quebra_de_linha_nao_cresce_sem_limite_nem_parte_caractere() {
        let mut pendente = "ação ".repeat(10_000).into_bytes();
        let total = pendente.len();
        let corte = drain_oversized(&mut pendente, 1000).expect("passou do limite");
        assert!(pendente.len() < total && corte.len() >= 996 && corte.len() <= 1000, "{}", corte.len());
        assert!(!corte.contains('\u{fffd}'), "partiu um caractere UTF-8 ao meio");
        assert!(String::from_utf8(pendente.clone()).is_ok(), "o resto também começa num limite de caractere");
        let mut curto = b"abc".to_vec();
        assert!(drain_oversized(&mut curto, 1000).is_none() && curto == b"abc");
    }

    #[test]
    fn tira_cores_cursor_e_titulo_do_texto_compatível() {
        assert_eq!(strip_ansi("\x1b[32mverde\x1b[0m e \x1b[1;31mvermelho\x1b[0m"), "verde e vermelho");
        assert_eq!(strip_ansi("\x1b]0;título\x07texto"), "texto");
        assert_eq!(strip_ansi("10%\r50%\r100%"), "100%");
        assert_eq!(strip_ansi("linha\r"), "linha");
        assert_eq!(strip_ansi("com\ttab \x1b[2Kok"), "com\ttab ok");
    }

    #[test]
    fn sessao_e_shell_escolhido_abrem_em_modo_interativo() {
        assert_eq!(session_invocation(None), ("powershell.exe".into(), vec!["-NoLogo".into(), "-NoProfile".into()]));
        assert_eq!(session_invocation(Some("cmd.exe")).1, ["/D", "/Q", "/K"]);
        assert_eq!(session_invocation(Some(r"C:\Program Files\Git\bin\bash.exe")).1, ["-i"]);
        assert_eq!(ShellChoice::from_setting(r"C:\Program Files\Git\bin\bash.exe".into()), ShellChoice::Bash);
        assert_eq!(ShellChoice::from_setting("cmd".into()), ShellChoice::Cmd);
        assert_eq!(ShellChoice::from_setting("D:/tools/my-shell.exe".into()), ShellChoice::Custom("D:/tools/my-shell.exe".into()));
    }

    fn parser() -> vt100::Parser {
        vt100::Parser::new(
            std::num::NonZeroU16::new(INITIAL_ROWS).unwrap(),
            std::num::NonZeroU16::new(INITIAL_COLS).unwrap(),
            SCROLLBACK_ROWS,
        )
    }

    #[test]
    fn ansi_fragmentado_preserva_cores_256_truecolor_e_unicode() {
        let mut terminal = parser();
        terminal.process("ação ".as_bytes());
        terminal.process(b"\x1b[38;5;31mX\x1b[0m ");
        terminal.process(b"\x1b[38;2;12;34;");
        terminal.process(b"56m\xe7\x95\x8c\x1b[0m");
        let screen = terminal.screen();
        assert_eq!(screen.cell(0, 5).unwrap().fgcolor(), vt100::Color::Idx(31));
        assert_eq!(screen.cell(0, 7).unwrap().fgcolor(), vt100::Color::Rgb(12, 34, 56));
        assert_eq!(screen.cell(0, 7).unwrap().contents(), "界");
    }

    #[test]
    fn consulta_de_cursor_fragmentada_recebe_resposta_do_terminal_host() {
        let mut tail = Vec::new();
        assert_eq!(cursor_report_queries(&mut tail, b"\x1b["), (0, 0));
        assert_eq!(cursor_report_queries(&mut tail, b"6"), (0, 0));
        assert_eq!(cursor_report_queries(&mut tail, b"n\x1b[6n\x1b[?6n"), (2, 1));
    }

    #[test]
    fn terminal_redesenha_linhas_e_atualiza_barras_de_progresso() {
        let mut terminal = parser();
        terminal.process(b"layer a: 10%\r");
        terminal.process(b"layer a: 60%\r\nlayer b: 10%\r\n");
        terminal.process(b"\x1b[2A\x1b[2Klayer a: pronto\r\n\x1b[2Klayer b: pronto\r\n");
        let rows: Vec<_> = terminal.screen().rows(0, INITIAL_COLS).take(2).collect();
        assert!(rows[0].starts_with("layer a: pronto"), "{rows:?}");
        assert!(rows[1].starts_with("layer b: pronto"), "{rows:?}");
    }

    #[test]
    fn redimensiona_a_tela_e_limita_o_scrollback() {
        let mut terminal = parser();
        terminal.set_size(std::num::NonZeroU16::new(40).unwrap(), std::num::NonZeroU16::new(100).unwrap());
        assert_eq!(terminal.screen().size(), (std::num::NonZeroU16::new(40).unwrap(), std::num::NonZeroU16::new(100).unwrap()));
        for _ in 0..5500 { terminal.process(b"linha\r\n"); }
        assert!(terminal.screen().scrollback_len() <= SCROLLBACK_ROWS);
        terminal.process(b"\x1b[H\x1b[2J\x1b[3J");
        assert_eq!(terminal.screen().scrollback_len(), 0);
    }

    fn drain_until(run: &Run) -> Vec<Line> {
        let mut lines = Vec::new();
        while let Ok(line) = run.lines.recv_timeout(Duration::from_secs(30)) {
            let end = matches!(line, Line::Exit(_));
            lines.push(line);
            if end { break; }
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
        let run = run_with_shell("Write-Output 'ação 1'; [Console]::Error.WriteLine('aviso'); exit 3", &std::env::temp_dir(), None, || {}).unwrap();
        let lines = drain_until(&run);
        assert!(lines.contains(&Line::Out("ação 1".into())), "{lines:?}");
        assert!(lines.contains(&Line::Err("aviso".into())), "{lines:?}");
        assert_eq!(lines.last(), Some(&Line::Exit(Some(3))));
    }

    #[cfg(windows)]
    #[test]
    fn parar_encerra_um_comando_demorado() {
        let run = run_with_shell("Start-Sleep -Seconds 60; Write-Output 'tarde'", &std::env::temp_dir(), None, || {}).unwrap();
        std::thread::sleep(Duration::from_millis(700));
        let started = std::time::Instant::now();
        run.kill();
        let lines = drain_until(&run);
        assert!(started.elapsed() < Duration::from_secs(15), "parou logo");
        assert!(!lines.contains(&Line::Out("tarde".into())));
        assert!(matches!(lines.last(), Some(Line::Exit(_))));
    }
}

#[cfg(test)]
#[path = "../tests/regression/cursor_respondido_duas_vezes.rs"]
mod cursor_respondido_duas_vezes;
