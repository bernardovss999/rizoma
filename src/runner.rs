//! Turnos que continuam com o app fechado.
//!
//! Cada turno de CLI roda num executor separado, `Rizoma.exe --turno <pasta>`, aberto sem janela e fora do processo do
//! app (como o servidor em segundo plano do t3code, `docs/user/background-service.md`). A pasta do turno tem:
//! - `pedido.json`: o pedido (`sessions::Request`) e o título da conversa;
//! - `eventos.jsonl`: cada `sessions::Event`, uma linha por evento, na ordem; o último é sempre `Done`;
//! - `estado.json`: o pedido de aprovação pendente e se dá para orientar agora;
//! - `controle.jsonl`: o que o app pede ao executor (parar, aprovar ou recusar, orientar);
//! - `vivo` (o executor) e `app` (o app): carimbos de vida, atualizados a cada 2 s.
//!
//! O app só acompanha o arquivo de eventos. Fechar o app não para o turno; ao abrir de novo, o Rizoma relê a pasta e
//! segue do ponto em que está. Com o app fechado, o executor manda um aviso do Windows quando o turno termina ou
//! quando pede aprovação.

use crate::sessions::{self, Approval, Event, Request, Session};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant, SystemTime},
};

#[cfg(test)]
#[path = "../tests/regression/pasta_do_turno_reaproveitada_mostra_o_resultado_antigo.rs"]
mod pasta_do_turno_reaproveitada_mostra_o_resultado_antigo;
#[cfg(test)]
#[path = "../tests/regression/aviso_do_windows_trava_o_executor.rs"]
mod aviso_do_windows_trava_o_executor;
#[cfg(test)]
#[path = "../tests/regression/turno_termina_com_done_na_ferramenta_ou_texto.rs"]
mod turno_termina_com_done_na_ferramenta_ou_texto;
#[cfg(test)]
#[path = "../tests/regression/executor_morto_deixa_o_cli_orfao.rs"]
mod executor_morto_deixa_o_cli_orfao;
#[cfg(test)]
#[path = "../tests/regression/fim_de_turno_maior_que_64kb.rs"]
mod fim_de_turno_maior_que_64kb;
#[cfg(test)]
#[path = "../tests/regression/erro_do_executor_escondido.rs"]
mod erro_do_executor_escondido;

const ALIVE: Duration = Duration::from_secs(15);

#[derive(Serialize, Deserialize)]
struct Job {
    request: Request,
    title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub approval: Option<Approval>,
    pub can_steer: bool,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    Cancel,
    Decide {
        id: String,
        allow: bool,
        /// "Sempre nesta sessão". Ausente nos comandos antigos.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        session: bool,
    },
    Steer { text: String },
}

fn touch(path: &Path) {
    let _ = fs::write(path, crate::threads::now_ms().to_string());
}

fn fresh(path: &Path, within: Duration) -> bool {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age <= within)
}

fn append(path: &Path, line: &str) -> std::io::Result<()> {
    let mut file = fs::OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(line.as_bytes())?;
    file.write_all(b"\n")?;
    file.flush()
}

fn write_state(dir: &Path, state: &State) {
    let staging = dir.join("estado.tmp");
    if fs::write(&staging, serde_json::to_vec(state).unwrap_or_default()).is_ok() {
        let _ = fs::rename(&staging, dir.join("estado.json"));
    }
}

/// O executor está vivo (carimbo recente).
pub fn alive(dir: &Path) -> bool {
    fresh(&dir.join("vivo"), ALIVE)
}

/// O turno terminou (o arquivo de eventos tem o `Done`).
pub fn finished(dir: &Path) -> bool {
    // Só o fim do arquivo importa: o log de um turno longo passa de megabytes e esta checagem roda por pasta de turno.
    const JANELA: u64 = 64 * 1024;
    let Ok(mut file) = fs::File::open(dir.join("eventos.jsonl")) else { return false };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut janela = JANELA;
    loop {
        let inicio = len.saturating_sub(janela);
        let mut tail = Vec::new();
        if file.seek(SeekFrom::Start(inicio)).is_err() || file.read_to_end(&mut tail).is_err() {
            return false;
        }
        let fim = tail.trim_ascii_end();
        let corte = fim.iter().rposition(|b| *b == b'\n');
        // A última linha é maior que a janela (um `Done` com a resposta inteira): lê mais para trás.
        if corte.is_none() && inicio > 0 {
            janela = janela.saturating_mul(4);
            continue;
        }
        // O último evento do arquivo tem de ser mesmo um `Done` (lido como `Event`): um valor "Done" em outro evento
        // (texto, nome de ferramenta) não encerra o turno.
        let linha = String::from_utf8_lossy(&fim[corte.map_or(0, |i| i + 1)..]);
        return matches!(serde_json::from_str::<Event>(linha.trim()), Ok(Event::Done { .. }));
    }
}

/// O nome da pasta de um turno: único a cada envio. Só `<thread>-<nº de mensagens>` repetia o nome quando a pessoa
/// editava ou desfazia e reenviava a última mensagem, e o app voltava a ler o `Done` do turno antigo.
pub fn nome_da_pasta(thread_id: &str, mensagens: usize, agora_ms: u64) -> String {
    format!("{thread_id}-{mensagens}-{agora_ms}")
}

/// Deixa a pasta do turno vazia e pronta: tudo do turno anterior (eventos, estado, carimbos, controle, pid) sai.
pub fn preparar_pasta(dir: &Path) -> std::io::Result<()> {
    if dir.exists() {
        // Um executor antigo ainda vivo nesta pasta não pode continuar escrevendo para um turno que já é outro.
        matar_orfao(dir);
        if fs::remove_dir_all(dir).is_err() {
            for entry in fs::read_dir(dir)?.flatten() {
                let path = entry.path();
                let _ = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
            }
        }
    }
    fs::create_dir_all(dir)
}

/// O CLI de um executor que sumiu (`cli.pid`): encerra a árvore dele se pid e horário de criação ainda batem
/// (o Windows reaproveita pids). O Job Object já cobre a morte do executor; isto cobre o job que não pôde ser criado.
pub(crate) fn matar_orfao(dir: &Path) -> bool {
    let arquivo = dir.join("cli.pid");
    let Ok(registro) = fs::read_to_string(&arquivo) else { return false };
    let _ = fs::remove_file(&arquivo);
    match sessions::job::ainda_e_o_mesmo(&registro) {
        Some(pid) => {
            sessions::kill_tree(pid);
            true
        }
        None => false,
    }
}

/// Dá para reabrir o acompanhamento: o executor vive ou o turno já terminou com tudo gravado.
pub fn recoverable(dir: &Path) -> bool {
    let sim = dir.join("eventos.jsonl").exists() && (alive(dir) || finished(dir));
    if !sim && !alive(dir) {
        matar_orfao(dir); // o executor sumiu: o CLI que ele abriu não fica trabalhando sozinho
    }
    sim
}

// ---------------------------------------------------------------------------------------------------------------------
// Executor
// ---------------------------------------------------------------------------------------------------------------------

/// Entrada de `Rizoma.exe --turno <pasta>`.
pub fn serve(dir: &Path) -> crate::local::Result<()> {
    serve_with(dir, |request| sessions::spawn(request, || {}).map_err(|e| e.to_string()), notify)
}

pub(crate) fn serve_with(
    dir: &Path,
    spawn: impl FnOnce(Request) -> Result<Session, String>,
    notify: impl Fn(&str) + Send + Sync + 'static,
) -> crate::local::Result<()> {
    let resultado = executar_turno(dir, spawn, notify);
    // O executor não tem console: sem gravar a causa, a conversa só saberia que ele sumiu.
    if let Err(erro) = &resultado {
        registrar_falha(dir, &erro.to_string());
    }
    resultado
}

/// Deixa a causa em `erro.txt` e, se o arquivo de eventos aceitar, fecha o turno com ela.
fn registrar_falha(dir: &Path, erro: &str) {
    let _ = fs::write(dir.join("erro.txt"), erro);
    if finished(dir) {
        return;
    }
    let fim = Event::Done { ok: false, summary: format!("O executor do turno falhou: {erro}") };
    // A linha em branco separa o fim de uma linha que tenha ficado pela metade.
    if let Ok(linha) = serde_json::to_string(&fim)
        && append(&dir.join("eventos.jsonl"), &format!("\n{linha}")).is_ok()
    {
        write_state(dir, &State { done: true, ..Default::default() });
    }
}

fn executar_turno(
    dir: &Path,
    spawn: impl FnOnce(Request) -> Result<Session, String>,
    notify: impl Fn(&str) + Send + Sync + 'static,
) -> crate::local::Result<()> {
    let job: Job = serde_json::from_slice(&fs::read(dir.join("pedido.json"))?)?;
    let events = dir.join("eventos.jsonl");
    touch(&dir.join("vivo"));
    let session = match spawn(job.request) {
        Ok(session) => session,
        Err(error) => {
            append(&events, &serde_json::to_string(&Event::Done { ok: false, summary: format!("Não consegui começar: {error}") })?)?;
            write_state(dir, &State { done: true, ..Default::default() });
            return Ok(());
        }
    };
    // O pid do CLI fica na pasta: se o executor morrer, o app encerra o CLI órfão (`matar_orfao`).
    if let Some(pid) = session.pid() {
        let _ = fs::write(dir.join("cli.pid"), sessions::job::registro(pid));
    }
    // O aviso do Windows (PowerShell, de 1 a 5 s) sai numa thread própria: o laço não pode parar de ler eventos e
    // pedidos do app enquanto ele carrega.
    let notify = Arc::new(notify);
    let avisos = Arc::new(Mutex::new(Vec::<thread::JoinHandle<()>>::new()));
    let aviso = {
        let (notify, avisos) = (Arc::clone(&notify), Arc::clone(&avisos));
        move |texto: &str| {
            let texto = texto.to_owned();
            let notify = Arc::clone(&notify);
            let handle = thread::spawn(move || notify(&texto));
            if let Ok(mut lista) = avisos.lock() {
                lista.push(handle);
            }
        }
    };
    // Falha ao gravar (disco cheio, arquivo preso) não pode deixar o CLI rodando sem ninguém para ler o resultado.
    let result = acompanhar(dir, &job.title, &session, &aviso);
    if result.is_err() {
        session.cancel();
    }
    // Só espera um instante pelo aviso: o PowerShell já aberto continua sozinho depois que o executor sai.
    let limite = Instant::now() + Duration::from_secs(1);
    let pendentes = avisos.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default();
    for handle in pendentes {
        while !handle.is_finished() && Instant::now() < limite {
            thread::sleep(Duration::from_millis(10));
        }
    }
    let _ = fs::remove_file(dir.join("cli.pid"));
    result
}

/// O laço do executor: eventos do provedor para o arquivo, pedidos do app para a sessão e o estado de volta.
fn acompanhar(dir: &Path, title: &str, session: &Session, notify: &impl Fn(&str)) -> crate::local::Result<()> {
    let events = dir.join("eventos.jsonl");
    let control = dir.join("controle.jsonl");
    let mut read_control = 0u64;
    let mut state = State::default();
    let mut warned_approval = None::<String>;
    let mut beat = Instant::now();
    let app_open = |dir: &Path| fresh(&dir.join("app"), ALIVE);
    loop {
        // Eventos do provedor para o arquivo.
        match session.events.recv_timeout(Duration::from_millis(150)) {
            Ok(event) => {
                let done = matches!(event, Event::Done { .. });
                append(&events, &serde_json::to_string(&event)?)?;
                if let Event::Done { ok, .. } = &event {
                    state = State { done: true, ..Default::default() };
                    write_state(dir, &state);
                    if !app_open(dir) {
                        notify(&format!("“{}” {}", title, if *ok { "terminou." } else { "parou com erro." }));
                    }
                }
                if done {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                append(&events, &serde_json::to_string(&Event::Done { ok: false, summary: "A sessão terminou sem resposta.".into() })?)?;
                write_state(dir, &State { done: true, ..Default::default() });
                break;
            }
        }
        // Pedidos do app.
        if let Ok(mut file) = fs::File::open(&control)
            && file.seek(SeekFrom::Start(read_control)).is_ok()
        {
            let mut reader = BufReader::new(file);
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                if !line.ends_with('\n') {
                    break;
                }
                read_control += line.len() as u64;
                match serde_json::from_str::<Command>(line.trim()) {
                    Ok(Command::Cancel) => session.cancel(),
                    Ok(Command::Decide { id, allow, session: true }) => {
                        let _ = session.decide_sessao(&id);
                        let _ = allow;
                    }
                    Ok(Command::Decide { id, allow, session: false }) => {
                        let _ = session.decide(&id, allow);
                    }
                    Ok(Command::Steer { text }) => {
                        let _ = session.steer(&text);
                    }
                    Err(_) => {}
                }
                line.clear();
            }
        }
        // Estado para o app.
        let now = State { approval: session.approval(), can_steer: session.can_steer(), done: false };
        if now != state {
            if let Some(approval) = &now.approval
                && warned_approval.as_deref() != Some(approval.id.as_str())
                && !app_open(dir)
            {
                notify(&format!("“{}” precisa da sua aprovação: {}. Abra o Rizoma.", title, approval.tool));
                warned_approval = Some(approval.id.clone());
            }
            state = now;
            write_state(dir, &state);
        }
        if beat.elapsed() >= Duration::from_secs(2) {
            touch(&dir.join("vivo"));
            beat = Instant::now();
        }
    }
    touch(&dir.join("vivo"));
    Ok(())
}

/// Aviso do Windows (notificação na central de ações), pelo PowerShell do sistema. O texto vai por variável de
/// ambiente: aspas e acentos não quebram o comando.
pub(crate) fn notify(text: &str) {
    #[cfg(windows)]
    {
        let script = "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
$t = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
$x = $t.GetElementsByTagName('text'); $x.Item(0).AppendChild($t.CreateTextNode('Rizoma')) > $null; \
$x.Item(1).AppendChild($t.CreateTextNode($env:RIZOMA_AVISO)) > $null; \
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new($t))";
        let mut command = std::process::Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-Command", script]).env("RIZOMA_AVISO", text);
        let _ = crate::local::hidden(&mut command).status();
    }
    #[cfg(not(windows))]
    let _ = text;
}

// ---------------------------------------------------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------------------------------------------------

/// O lado do app: lê o estado e grava os pedidos.
pub struct Remote {
    dir: PathBuf,
    state: Mutex<State>,
    /// Última conferência do carimbo `app`. O quadro não chama `metadata` de novo antes de 2 s.
    checked: Mutex<Option<Instant>>,
}

#[cfg(test)]
impl Remote {
    pub(crate) fn for_test(dir: PathBuf) -> Self {
        Self { dir, state: Mutex::new(State::default()), checked: Mutex::new(None) }
    }
}

impl Remote {
    fn command(&self, command: &Command) -> Result<(), String> {
        append(&self.dir.join("controle.jsonl"), &serde_json::to_string(command).map_err(|e| e.to_string())?)
            .map_err(|e| format!("Não consegui falar com o executor do turno: {e}"))
    }
    pub fn cancel(&self) {
        let _ = self.command(&Command::Cancel);
    }
    pub fn approval(&self) -> Option<Approval> {
        self.state.lock().ok()?.approval.clone()
    }
    pub fn decide(&self, id: &str, allow: bool) -> Result<(), String> {
        self.command(&Command::Decide { id: id.into(), allow, session: false })?;
        if let Ok(mut state) = self.state.lock() {
            state.approval = None; // some da tela na hora; o executor confirma no próximo estado
        }
        Ok(())
    }
    pub fn decide_sessao(&self, id: &str) -> Result<(), String> {
        self.command(&Command::Decide { id: id.into(), allow: true, session: true })?;
        if let Ok(mut state) = self.state.lock() {
            state.approval = None;
        }
        Ok(())
    }
    pub fn can_steer(&self) -> bool {
        self.state.lock().is_ok_and(|s| s.can_steer)
    }
    pub fn steer(&self, text: &str) -> Result<(), String> {
        if !self.can_steer() || text.trim().is_empty() {
            return Err("Aguarde o provedor ou resolva o pedido de aprovação.".into());
        }
        self.command(&Command::Steer { text: text.into() })?;
        if let Ok(mut state) = self.state.lock() {
            state.can_steer = false;
        }
        Ok(())
    }
    pub fn heartbeat(&self) {
        let Ok(mut checked) = self.checked.lock() else { return };
        if checked.is_some_and(|at| at.elapsed() < Duration::from_secs(2)) {
            return;
        }
        *checked = Some(Instant::now());
        drop(checked);
        let path = self.dir.join("app");
        if !fresh(&path, Duration::from_secs(2)) {
            touch(&path);
        }
    }
}

/// Acompanha a pasta de um turno: reproduz os eventos desde o começo e segue o arquivo até o `Done`.
pub fn attach(dir: &Path, wake: impl Fn() + Send + 'static) -> Session {
    let (tx, rx) = mpsc::channel();
    let remote = Arc::new(Remote { dir: dir.to_path_buf(), state: Mutex::new(State::default()), checked: Mutex::new(None) });
    remote.heartbeat();
    let follow = Arc::clone(&remote);
    let dir = dir.to_path_buf();
    thread::spawn(move || {
        let path = dir.join("eventos.jsonl");
        let mut offset = 0u64;
        let mut quiet_since = Instant::now();
        loop {
            let mut got_any = false;
            if let Ok(mut file) = fs::File::open(&path)
                && file.seek(SeekFrom::Start(offset)).is_ok()
            {
                let mut reader = BufReader::new(file);
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    if !line.ends_with('\n') {
                        break; // linha ainda sendo gravada
                    }
                    offset += line.len() as u64;
                    if let Ok(event) = serde_json::from_str::<Event>(line.trim()) {
                        got_any = true;
                        let done = matches!(event, Event::Done { .. });
                        if tx.send(event).is_err() {
                            return;
                        }
                        wake();
                        if done {
                            return;
                        }
                    }
                    line.clear();
                }
            }
            if let Ok(raw) = fs::read(dir.join("estado.json"))
                && let Ok(state) = serde_json::from_slice::<State>(&raw)
                && let Ok(mut current) = follow.state.lock()
                && *current != state
            {
                *current = state;
                wake();
            }
            if got_any {
                quiet_since = Instant::now();
            } else if !alive(&dir) && quiet_since.elapsed() > ALIVE {
                matar_orfao(&dir);
                let causa = fs::read_to_string(dir.join("erro.txt")).ok().filter(|c| !c.trim().is_empty()).unwrap_or_else(|| "o computador desligou ou o processo foi encerrado".into());
                let _ = tx.send(Event::Done { ok: false, summary: format!("O executor do turno parou sem terminar ({causa}).") });
                wake();
                return;
            }
            thread::sleep(Duration::from_millis(120));
        }
    });
    Session::remote(rx, remote)
}

/// Grava o pedido e abre o executor fora do processo do app. Devolve a sessão que acompanha a pasta.
pub fn start(dir: &Path, request: &Request, title: &str, wake: impl Fn() + Send + 'static) -> crate::local::Result<Session> {
    preparar_pasta(dir)?;
    fs::write(dir.join("pedido.json"), serde_json::to_vec(&Job { request: request.clone(), title: title.to_owned() })?)?;
    touch(&dir.join("app"));
    launch(dir)?;
    Ok(attach(dir, wake))
}

/// Abre o executor de uma pasta que já tem o `pedido.json` e volta na hora (`Rizoma.exe --turno-iniciar` usa isto
/// para provar que o turno segue depois que quem o abriu termina).
pub fn launch(dir: &Path) -> crate::local::Result<()> {
    let exe = std::env::current_exe()?;
    let spawn = |flags: u32| {
        let mut command = std::process::Command::new(&exe);
        command.arg("--turno").arg(dir).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(flags);
        }
        #[cfg(not(windows))]
        let _ = flags;
        command.spawn()
    };
    // Sem console, em grupo próprio e, quando o Windows deixa, fora do job do app: fechar o app não derruba o turno.
    const DETACHED: u32 = 0x0000_0008 | 0x0000_0200 | 0x0800_0000;
    const BREAKAWAY: u32 = 0x0100_0000;
    spawn(DETACHED | BREAKAWAY).or_else(|_| spawn(DETACHED))?;
    Ok(())
}

/// Apaga pastas de turnos terminados há mais de 6 horas.
pub fn cleanup(base: &Path) {
    let Ok(entries) = fs::read_dir(base) else { return };
    for entry in entries.flatten() {
        let dir = entry.path();
        let old = fs::metadata(dir.join("eventos.jsonl"))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age > Duration::from_secs(6 * 3600));
        if dir.is_dir() && old && (finished(&dir) || !alive(&dir)) {
            matar_orfao(&dir);
            let _ = fs::remove_dir_all(&dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rizoma-turno-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn job(dir: &Path) {
        let req = Request::new(sessions::Provider::ClaudeCode, "claude.exe".into(), "oi", std::env::temp_dir());
        fs::write(dir.join("pedido.json"), serde_json::to_vec(&Job { request: req, title: "Teste".into() }).unwrap()).unwrap();
    }

    fn collect(session: &Session) -> Vec<Event> {
        let mut out = Vec::new();
        while let Ok(event) = session.events.recv_timeout(Duration::from_secs(20)) {
            let done = matches!(event, Event::Done { .. });
            out.push(event);
            if done {
                break;
            }
        }
        out
    }

    #[test]
    fn eventos_e_pedido_passam_por_arquivo_sem_perder_nada() {
        let event = Event::Usage { input_tokens: 10, output_tokens: 2, cost_usd: Some(0.01), details: Some(sessions::TokenDetails { uncached: Some(1), cache_read: Some(9), cache_write: None, reasoning: None }) };
        let raw = serde_json::to_string(&event).unwrap();
        assert_eq!(serde_json::from_str::<Event>(&raw).unwrap(), event);
        let mut req = Request::new(sessions::Provider::Codex, "codex.exe".into(), "pedido \"com\" aspas", std::env::temp_dir());
        req.verification = Some(crate::verify::Checks { words: Some((10, 20)), ..Default::default() });
        let back: Request = serde_json::from_str(&serde_json::to_string(&req).unwrap()).unwrap();
        assert_eq!(back.prompt, req.prompt);
        assert_eq!(back.verification.unwrap().words, Some((10, 20)));
    }

    #[test]
    fn turno_roda_no_executor_e_o_app_acompanha_pelo_arquivo() {
        let dir = temp("acompanha");
        job(&dir);
        let avisos = Arc::new(Mutex::new(Vec::<String>::new()));
        let a = Arc::clone(&avisos);
        let d = dir.clone();
        let executor = thread::spawn(move || {
            serve_with(&d, |_| {
                let (tx, rx) = mpsc::channel();
                thread::spawn(move || {
                    for event in [Event::Started { session_id: "s1".into() }, Event::Text("olá ".into()), Event::Text("mundo".into()), Event::Done { ok: true, summary: "olá mundo".into() }] {
                        thread::sleep(Duration::from_millis(60));
                        let _ = tx.send(event);
                    }
                });
                Ok(Session::remote(rx, Arc::new(Remote { dir: d.join("sessao"), state: Mutex::new(State::default()), checked: Mutex::new(None) })))
            }, move |text| a.lock().unwrap().push(text.to_owned()))
            .unwrap();
        });
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&wakes);
        let session = attach(&dir, move || {
            w.fetch_add(1, Ordering::SeqCst);
        });
        let events = collect(&session);
        executor.join().unwrap();
        assert_eq!(events.first(), Some(&Event::Started { session_id: "s1".into() }));
        assert_eq!(events.last(), Some(&Event::Done { ok: true, summary: "olá mundo".into() }));
        assert_eq!(events.len(), 4);
        // O `wake` do último evento roda depois do envio na thread que acompanha o arquivo: espera, sem relaxar o mínimo.
        let limite = Instant::now() + Duration::from_secs(10);
        while wakes.load(Ordering::SeqCst) < 4 && Instant::now() < limite {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(wakes.load(Ordering::SeqCst) >= 4, "wakes: {}", wakes.load(Ordering::SeqCst));
        assert!(finished(&dir) && recoverable(&dir));
        assert!(avisos.lock().unwrap().is_empty(), "com o app aberto, sem aviso do Windows");
        // Reabrir depois do fim reproduz tudo de novo, do começo.
        let again = collect(&attach(&dir, || {}));
        assert_eq!(again, events);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn turno_terminado_e_reconhecido_pelo_fim_de_um_log_enorme() {
        let dir = temp("log-grande");
        let texto = serde_json::to_string(&Event::Text("ç".repeat(2000))).unwrap();
        let mut log = String::new();
        for _ in 0..1500 {
            log.push_str(&texto);
            log.push('\n');
        }
        fs::write(dir.join("eventos.jsonl"), &log).unwrap();
        assert!(!finished(&dir), "sem o Done o turno não terminou");
        log.push_str(&serde_json::to_string(&Event::Done { ok: true, summary: "ok".into() }).unwrap());
        log.push('\n');
        fs::write(dir.join("eventos.jsonl"), &log).unwrap();
        assert!(log.len() > 3_000_000 && finished(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    // Bug original: se o executor não conseguia gravar `eventos.jsonl`, saía com erro e deixava o CLI rodando órfão.
    #[test]
    fn executor_que_nao_grava_eventos_cancela_a_sessao_em_vez_de_deixar_o_cli_orfao() {
        let dir = temp("orfao");
        let inner = temp("orfao-sessao");
        job(&dir);
        // Uma pasta no lugar do arquivo de eventos: toda gravação falha.
        fs::create_dir_all(dir.join("eventos.jsonl")).unwrap();
        let i = inner.clone();
        let result = serve_with(&dir, move |_| {
            let (tx, rx) = mpsc::channel();
            tx.send(Event::Text("oi".into())).unwrap();
            std::mem::forget(tx); // o canal fica aberto, como num CLI vivo
            Ok(Session::remote(rx, Arc::new(Remote { dir: i, state: Mutex::new(State::default()), checked: Mutex::new(None) })))
        }, |_| {});
        assert!(result.is_err(), "sem conseguir gravar, o executor devia falhar");
        let pedidos = fs::read_to_string(inner.join("controle.jsonl")).unwrap_or_default();
        assert!(pedidos.contains("cancel"), "a sessão não foi cancelada: {pedidos:?}");
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&inner);
    }

    #[test]
    fn com_o_app_fechado_parar_chega_ao_executor_e_o_fim_vira_aviso() {
        let dir = temp("fechado");
        let inner = temp("fechado-sessao");
        job(&dir);
        // Carimbo do app velho: o app está fechado.
        fs::write(dir.join("app"), "0").unwrap();
        fs::File::options().write(true).open(dir.join("app")).unwrap().set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
        let avisos = Arc::new(Mutex::new(Vec::<String>::new()));
        let a = Arc::clone(&avisos);
        let (d, i) = (dir.clone(), inner.clone());
        let executor = thread::spawn(move || {
            serve_with(&d, move |_| {
                let (tx, rx) = mpsc::channel();
                let watch = i.clone();
                // A sessão falsa trabalha até receber "parar"; aí fecha com o Done de cancelamento.
                thread::spawn(move || loop {
                    if fs::read_to_string(watch.join("controle.jsonl")).is_ok_and(|raw| raw.contains("cancel")) {
                        let _ = tx.send(Event::Done { ok: false, summary: sessions::CANCELLED.into() });
                        break;
                    }
                    thread::sleep(Duration::from_millis(40));
                });
                Ok(Session::remote(rx, Arc::new(Remote { dir: i, state: Mutex::new(State::default()), checked: Mutex::new(None) })))
            }, move |text| a.lock().unwrap().push(text.to_owned()))
            .unwrap();
        });
        thread::sleep(Duration::from_millis(300));
        // O pedido de parar ficou gravado antes de o app fechar (conectar o app de novo atualizaria o carimbo dele).
        append(&dir.join("controle.jsonl"), &serde_json::to_string(&Command::Cancel).unwrap()).unwrap();
        executor.join().unwrap();
        let raw = fs::read_to_string(dir.join("eventos.jsonl")).unwrap();
        let last: Event = serde_json::from_str(raw.lines().last().unwrap()).unwrap();
        assert_eq!(last, Event::Done { ok: false, summary: sessions::CANCELLED.into() });
        let avisos = avisos.lock().unwrap();
        assert_eq!(avisos.len(), 1, "{avisos:?}");
        assert!(avisos[0].contains("Teste") && avisos[0].contains("parou com erro"));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&inner);
    }
}