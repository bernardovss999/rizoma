//! O processo do CLI: início (também pré-aquecido), leitura da saída, cancelamento da árvore de processos e fechamento do turno.

use super::*;

#[derive(Default)]
pub(super) struct Control {
    pub(super) cancelled: AtomicBool,
    /// O pid fica aqui só enquanto o processo vive, para o cancelamento nunca atingir um pid reaproveitado.
    pub(super) pid: Mutex<Option<u32>>,
}

impl Control {
    pub(super) fn cancel(&self) {
        if self.cancelled.swap(true, Ordering::AcqRel) { return; }
        self.matar();
    }

    /// Mata a árvore do processo. O pid sai do lock antes do `kill_tree` (que pode levar segundos): o lock nunca fica
    /// preso durante o encerramento.
    pub(super) fn matar(&self) {
        let pid = *self.pid.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pid) = pid {
            kill_tree(pid);
        }
    }
}

/// Mata o processo e os filhos dele (os CLIs rodam comandos e servidores MCP como filhos).
///
/// No Windows, o `taskkill /T` leva alguns segundos com a máquina carregada. O prazo é de 4 s: passado ele, o
/// `taskkill` é encerrado e o processo é terminado direto pelo sistema, para o cancelamento nunca ficar preso.
pub(crate) fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut kill = Command::new("taskkill");
        kill.args(["/PID", &pid.to_string(), "/T", "/F"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if let Ok(mut taskkill) = hidden(&mut kill).spawn() {
            let limite = Clock::now() + Duration::from_secs(4);
            loop {
                match taskkill.try_wait() {
                    Ok(Some(_)) => return,
                    Ok(None) if Clock::now() < limite => thread::sleep(Duration::from_millis(20)),
                    _ => break,
                }
            }
            let _ = taskkill.kill();
            let _ = taskkill.wait();
        }
        terminar_processo(pid);
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
    }
}

/// Termina um processo pelo pid, sem tocar nos filhos (o último recurso do `kill_tree`).
#[cfg(windows)]
pub(super) fn terminar_processo(pid: u32) {
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn TerminateProcess(process: *mut core::ffi::c_void, code: u32) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const PROCESS_TERMINATE: u32 = 0x0001;
    // SAFETY: chamadas diretas da API do Windows com um pid numérico; o handle aberto é sempre fechado.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !handle.is_null() {
            TerminateProcess(handle, 1);
            CloseHandle(handle);
        }
    }
}

/// Entre o processo e o canal: tira o `Started` repetido, separa blocos de texto, completa o resumo do `Done` e garante
/// um só `Done`.
pub(super) struct Stream {
    pub(super) tx: Sender<Event>,
    pub(super) wake: Box<dyn Fn() + Send>,
    pub(super) blocks: bool,
    pub(super) started: bool,
    pub(super) done: bool,
    pub(super) any_text: bool,
    /// Uma ferramenta/subagente veio depois do último texto: a próxima fala é outro bloco (só vale no streaming em pedaços).
    pub(super) bloco_novo: bool,
    pub(super) last_text: String,
    pub(super) started_at: Option<Clock>,
}

impl Stream {
    pub(super) fn new(tx: Sender<Event>, wake: Box<dyn Fn() + Send>, blocks: bool) -> Self {
        Self { tx, wake, blocks, started: false, done: false, any_text: false, bloco_novo: false, last_text: String::new(), started_at: None }
    }

    /// Falso quando ninguém mais lê o canal.
    pub(super) fn push(&mut self, event: Event) -> bool {
        let event = match event {
            Event::Started { .. } if self.started => return true,
            Event::Started { .. } => {
                self.started = true;
                event
            }
            Event::Text(text) => {
                if text.is_empty() {
                    return true;
                }
                if !text.trim().is_empty()
                    && let Some(started_at) = self.started_at.take()
                {
                    let _ = self.tx.send(Event::FirstText(started_at.elapsed().as_millis() as u64));
                }
                if self.blocks {
                    let separado = if self.any_text { format!("\n\n{text}") } else { text.clone() };
                    self.last_text = text;
                    self.any_text = true;
                    Event::Text(separado)
                } else {
                    // Em pedaços, a fala depois de uma ferramenta começa um parágrafo novo (como no T3 Code): sem isso
                    // "…mudar." + "Backup salvo…" saía colado. Pedaços do mesmo bloco seguem sem quebra e a quebra que
                    // o provedor já mandou (antes ou depois) não é duplicada.
                    let mut text = text;
                    if self.bloco_novo && !text.trim().is_empty() {
                        self.bloco_novo = false;
                        if !self.last_text.trim().is_empty() {
                            let antes = self.last_text.trim_end_matches([' ', '\t', '\r']).chars().rev().take_while(|c| *c == '\n').count();
                            let depois = text.trim_start_matches([' ', '\t', '\r']).chars().take_while(|c| *c == '\n').count();
                            let falta = 2usize.saturating_sub(antes + depois);
                            text = format!("{}{text}", "\n".repeat(falta));
                        }
                    }
                    self.any_text = true;
                    self.last_text.push_str(&text);
                    Event::Text(text)
                }
            }
            Event::Tool { .. } | Event::Subagent { .. } => {
                self.bloco_novo = self.any_text;
                event
            }
            Event::Done { .. } if self.done => return true,
            Event::Done { ok, summary } => {
                self.done = true;
                let summary = if summary.trim().is_empty() { self.last_text.trim().to_string() } else { summary };
                Event::Done { ok, summary }
            }
            other => other,
        };
        let entregue = self.tx.send(event).is_ok();
        (self.wake)();
        entregue
    }
}

/// Abre o processo. No modo ao vivo devolve o canal de quadros JSON do stdin; no modo de uma rodada escreve o pedido
/// e fecha o stdin.
pub(super) fn launch(plan: &Plan) -> Res<(Child, Option<Sender<Value>>)> {
    let mut command = Command::new(&plan.exe);
    command
        .args(&plan.args)
        .current_dir(&plan.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in &plan.env {
        command.env(key, value);
    }
    hidden(&mut command);
    let mut child = command.spawn().map_err(|e| format!("Não foi possível iniciar {}: {e}", plan.label))?;
    // Se quem abriu o CLI morrer, o Windows encerra o CLI e os filhos dele (Job Object com KILL_ON_JOB_CLOSE).
    job::adotar(&child);
    // O pedido entra por uma thread: um pedido grande não pode travar enquanto o processo ainda não lê o stdin.
    let mut stdin = std::io::BufWriter::new(child.stdin.take().expect("stdin configurado"));
    if plan.live.is_some() {
        let (input, frames) = mpsc::channel::<Value>();
        thread::spawn(move || {
            for frame in frames {
                if serde_json::to_writer(&mut stdin, &frame).is_err()
                    || stdin.write_all(b"\n").and_then(|_| stdin.flush()).is_err() { break; }
            }
        });
        Ok((child, Some(input)))
    } else {
        let pedido = plan.stdin.clone();
        thread::spawn(move || { let _ = stdin.write_all(&pedido); });
        Ok((child, None))
    }
}

/// Um Claude Code já aberto e inicializado, à espera da primeira mensagem da conversa. Abrir o processo antes do
/// envio tira o arranque do caminho: medido em 18/11/2026 com Sonnet 5.5, a mediana do primeiro texto caiu de ~3,9 s
/// para ~3,2 s depois do envio. O processo parado não chama o modelo. Ao sair do escopo sem uso, ele é encerrado.
pub struct Warm {
    key: String,
    child: Option<Child>,
    input: Sender<Value>,
}

impl Warm {
    /// O processo serve para este pedido: mesmos argumentos, ambiente e pasta, e ainda vivo.
    pub fn fits(&mut self, req: &Request) -> bool {
        let alive = self.child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        alive && warm_probe(req).and_then(|r| plan_for(&r).ok()).is_some_and(|plan| warm_key(&plan) == self.key)
    }
}

impl Drop for Warm {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            kill_tree(child.id());
            let _ = child.wait();
        }
    }
}

pub(super) fn warm_key(plan: &Plan) -> String {
    format!("{:?}|{:?}|{:?}|{}", plan.exe, plan.args, plan.env, plan.cwd.display())
}

/// O pedido de teste do pré-aquecimento: o texto não importa (vai depois); só Claude no modo ao vivo.
pub(super) fn warm_probe(req: &Request) -> Option<Request> {
    if req.provider != Provider::ClaudeCode || !req.interactive {
        return None;
    }
    let mut probe = req.clone();
    probe.prompt = ".".into();
    probe.images.clear();
    Some(probe)
}

/// Abre e inicializa o Claude antes do envio.
pub fn prewarm(req: &Request) -> Res<Warm> {
    let probe = warm_probe(req).ok_or("Só o Claude Code no modo ao vivo é pré-aquecido.")?;
    let plan = plan_for(&probe)?;
    let (child, input) = launch(&plan)?;
    let input = input.ok_or("Canal ao vivo indisponível.")?;
    let _ = input.send(live::initialize_frame());
    Ok(Warm { key: warm_key(&plan), child: Some(child), input })
}

/// Começa a sessão usando o processo pré-aquecido quando ele serve; senão abre outro (e o pré-aquecido é encerrado).
pub fn spawn_warm(req: Request, warm: Option<Warm>, wake: impl Fn() + Send + 'static) -> Res<Session> {
    let plan = plan_for(&req)?;
    let reuse = warm.and_then(|mut warm| {
        if !warm.fits(&req) {
            return None;
        }
        let child = warm.child.take()?;
        Some((child, warm.input.clone()))
    });
    spawn_from(plan, reuse, wake)
}

pub(super) fn spawn_plan(plan: Plan, wake: impl Fn() + Send + 'static) -> Res<Session> {
    spawn_from(plan, None, wake)
}

pub(super) fn spawn_from(plan: Plan, warm: Option<(Child, Sender<Value>)>, wake: impl Fn() + Send + 'static) -> Res<Session> {
    let started_at = Clock::now();
    let prewarmed = warm.is_some();
    let (mut child, input) = match warm {
        Some((child, input)) => (child, Some(input)),
        None => launch(&plan)?,
    };

    let control = Arc::new(Control::default());
    *control.pid.lock().unwrap_or_else(|e| e.into_inner()) = Some(child.id());
    let (tx, rx) = mpsc::channel();

    // ENCAIXE paridade-b (T3 #28047): com a sugestão ligada, o turno concluído segue lendo até o processo sair.
    let espera_sugestao = crate::t3::paridade_b::sugestao_pedido::espera_no_plano(plan.live.as_ref().map(|(p, r)| (*p, r)));
    let driver = match (plan.live, input) {
        (Some((provider, req)), Some(input)) => {
            let mut driver = live::Driver::new(req);
            driver.initialized = prewarmed;
            Some((Arc::new(live::Live::new(provider, input)), driver))
        }
        _ => None,
    };
    let live = driver.as_ref().map(|(live, _)| Arc::clone(live));
    let stderr_tail = Arc::new(Mutex::new(String::new()));
    let stderr_thread = child.stderr.take().map(|stderr| {
        let tail = Arc::clone(&stderr_tail);
        thread::spawn(move || drain_stderr(stderr, &tail))
    });

    let stdout = child.stdout.take();
    let thread_control = Arc::clone(&control);
    thread::spawn(move || {
        let mut stream = Stream::new(tx, Box::new(wake), plan.blocks);
        if plan.telemetry { stream.started_at = Some(started_at); }
        let mut driver = driver;
        if let Some((live, driver)) = &driver
            && let Err(summary) = driver.start(live)
        {
            stream.push(Event::Done { ok: false, summary });
            live.close();
        }
        let mut terminal = None;
        let vigia = Arc::new(AtomicBool::new(false));
        if let Some(stdout) = stdout {
            read_lines(stdout, |line| {
                let events = match &mut driver {
                    Some((live, driver)) => driver.line(live, line),
                    None => (plan.parse)(line),
                };
                for event in events {
                    if terminal.is_some() {
                        if let Event::PromptSuggestion(_) = event { stream.push(event); return false; }
                        continue;
                    }
                    if espera_sugestao && matches!(event, Event::Done { ok: true, .. }) && !thread_control.cancelled.load(Ordering::Acquire) {
                        terminal = Some(event);
                        if let Some((live, _)) = &driver { live.close(); }
                        crate::t3::paridade_b::sugestao_pedido::vigiar(child.id(), Arc::clone(&vigia));
                        continue;
                    }
                    let fim = matches!(event, Event::Done { .. });
                    // O `Done` só sai depois que o processo foi recolhido (abaixo): quem recebe o fim do turno já pode
                    // contar com o processo encerrado. O Grok e os outros headless mandam `end` e às vezes não saem.
                    if fim {
                        terminal = Some(event);
                        return false;
                    }
                    if !stream.push(event) {
                        thread_control.cancel();
                        return false;
                    }
                }
                true
            });
        }
        vigia.store(true, Ordering::Release);
        if let Some((live, _)) = &driver { live.close(); }
        if let Some(terminal) = terminal {
            if driver.is_none() {
                kill_tree(child.id());
            }
            // Já temos o resultado autoritativo. Fechar o processo libera o canal antes da verificação.
            recolher(&mut child, Duration::from_secs(5));
            *thread_control.pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
            let terminal = verify_terminal(terminal, plan.verification.as_ref(), &plan.cwd, &thread_control, &mut stream);
            // Parar interrompe o turno no provedor, que fecha com o próprio resultado: para a pessoa, é "cancelado".
            let terminal = if thread_control.cancelled.load(Ordering::Acquire) && matches!(terminal, Event::Done { .. }) {
                Event::Done { ok: false, summary: CANCELLED.into() }
            } else {
                terminal
            };
            stream.push(terminal);
        }
        finish(&mut child, &thread_control, &mut stream, plan.label, stderr_thread, &stderr_tail,
            plan.verification.as_ref().map(|checks| (checks, plan.cwd.as_path())), driver.is_some());
        for dir in &plan.cleanup {
            let _ = std::fs::remove_dir_all(dir);
        }
    });
    Ok(Session { events: rx, control, live, remote: None })
}

/// Espera o processo sair por até `graca`; passado o prazo, encerra a árvore. Um CLI que já mandou o resultado mas não
/// sai (servidor MCP filho segurando o canal, por exemplo) não pode deixar o turno preso sem o `Done`.
pub(super) fn recolher(child: &mut Child, graca: Duration) {
    let limite = Clock::now() + graca;
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => return,
            Ok(None) if Clock::now() >= limite => break,
            Ok(None) => thread::sleep(Duration::from_millis(25)),
        }
    }
    kill_tree(child.id());
    let _ = child.wait();
}

/// Espera o processo sair; passado o prazo, encerra a árvore. O turno nunca fica preso em `wait()`.
pub(super) fn esperar_saida(child: &mut Child, prazo: Duration) -> std::io::Result<std::process::ExitStatus> {
    let limite = Clock::now() + prazo;
    loop {
        match child.try_wait()? {
            Some(status) => return Ok(status),
            None if Clock::now() >= limite => {
                kill_tree(child.id());
                return child.wait();
            }
            None => thread::sleep(Duration::from_millis(25)),
        }
    }
}

/// Junta a thread, mas só espera até o prazo. Falso quando ela continua presa (a thread fica para trás).
pub(super) fn join_com_prazo(handle: thread::JoinHandle<()>, prazo: Duration) -> bool {
    let limite = Clock::now() + prazo;
    while !handle.is_finished() {
        if Clock::now() >= limite {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let _ = handle.join();
    true
}

pub(super) fn verify_terminal(terminal: Event, checks: Option<&crate::verify::Checks>, cwd: &Path, control: &Control, stream: &mut Stream) -> Event {
    if let Some(checks) = checks {
        if control.cancelled.load(Ordering::Acquire) {
            return Event::Done { ok: false, summary: CANCELLED.into() };
        }
        let answer = match &terminal {
            Event::Done { ok: true, summary } if !summary.trim().is_empty() => Some(summary.clone()),
            Event::Done { ok: true, .. } => Some(stream.last_text.clone()),
            _ => None,
        };
        if answer.is_some() { stream.push(Event::Verifying); }
        let (result, diff) = crate::verify::run(checks, cwd, answer.as_deref(), || control.cancelled.load(Ordering::Acquire));
        if let Some(diff) = diff { stream.push(Event::TurnDiff(diff)); }
        if answer.is_some() {
            let ok = !result.failed();
            stream.push(Event::Verified(result));
            if control.cancelled.load(Ordering::Acquire) {
                return Event::Done { ok: false, summary: CANCELLED.into() };
            }
            if !ok {
                return Event::Done { ok: false, summary: "A verificação do turno falhou.".into() };
            }
        }
    }
    terminal
}

/// O maior tamanho de uma linha do processo. O que passa disso (resultado de ferramenta com base64, barra de progresso
/// sem quebra) é cortado e o resto da linha é descartado, sem juntar tudo na memória.
pub(super) const LINHA_MAX: usize = 8 * 1024 * 1024;

/// Lê linha a linha, tolerando bytes que não são UTF-8 (`lines()` pararia no primeiro).
pub(super) fn read_lines(source: impl Read, mut on_line: impl FnMut(&str) -> bool) {
    let mut reader = BufReader::new(source);
    let mut raw = Vec::new();
    let mut descartando = false;
    loop {
        raw.clear();
        match (&mut reader).take(LINHA_MAX as u64).read_until(b'\n', &mut raw) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let completa = raw.last() == Some(&b'\n');
                if descartando {
                    descartando = !completa;
                    continue;
                }
                descartando = !completa && raw.len() >= LINHA_MAX;
                let line = String::from_utf8_lossy(&raw);
                let line = line.trim_end_matches(['\r', '\n']);
                if !line.is_empty() && !on_line(line) {
                    return;
                }
            }
        }
    }
}

pub(super) fn drain_stderr(stderr: impl Read, tail: &Mutex<String>) {
    read_lines(stderr, |line| {
        // o Hermes avisa de variáveis de ambiente ausentes em toda execução; isso não é erro da sessão
        if !line.starts_with("Config ref") {
            let mut tail = tail.lock().unwrap_or_else(|e| e.into_inner());
            tail.push_str(line);
            tail.push('\n');
            if tail.len() > 4000 {
                let cut = tail.len() - 3000;
                let boundary = (cut..tail.len()).find(|i| tail.is_char_boundary(*i)).unwrap_or(cut);
                tail.drain(..boundary);
            }
        }
        true
    });
}

/// O stdout fechou: recolhe o processo e fecha a sequência com um `Done`.
pub(super) fn finish(
    child: &mut Child,
    control: &Control,
    stream: &mut Stream,
    label: &str,
    stderr_thread: Option<thread::JoinHandle<()>>,
    stderr_tail: &Mutex<String>,
    verification: Option<(&crate::verify::Checks, &Path)>,
    requires_terminal: bool,
) {
    let status = esperar_saida(child, Duration::from_secs(5));
    *control.pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if let Some(handle) = stderr_thread {
        // Um neto (servidor MCP, `npm run dev`) pode ter herdado o pipe: sem EOF, o `join` nunca voltaria.
        join_com_prazo(handle, Duration::from_secs(2));
    }
    if stream.done {
        return;
    }
    if control.cancelled.load(Ordering::SeqCst) {
        stream.push(Event::Done { ok: false, summary: CANCELLED.into() });
        return;
    }
    match status {
        Ok(status) if status.success() && requires_terminal => {
            stream.push(Event::Done { ok: false, summary: format!("{label} fechou o canal antes de confirmar o turno.") });
        }
        Ok(status) if status.success() => {
            let terminal = Event::Done { ok: true, summary: String::new() };
            let terminal = if let Some((checks, cwd)) = verification {
                verify_terminal(terminal, Some(checks), cwd, control, stream)
            } else { terminal };
            stream.push(terminal);
        }
        other => {
            let tail = stderr_tail.lock().unwrap_or_else(|e| e.into_inner()).trim().to_string();
            let motivo = match other {
                Ok(status) => format!("{label} terminou com {status}."),
                Err(error) => format!("Não foi possível acompanhar {label}: {error}"),
            };
            let message = if tail.is_empty() { motivo } else { format!("{motivo} {tail}") };
            stream.push(Event::Error(message.clone()));
            stream.push(Event::Done { ok: false, summary: message });
        }
    }
}
