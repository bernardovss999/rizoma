use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    env, fs,
    io::Write,
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Clone)]
pub struct Local {
    root: PathBuf,
    config: Arc<Config>,
    startup: Arc<Mutex<()>>,
}

#[derive(Deserialize)]
struct Config {
    vault: PathBuf,
    python: PathBuf,
    port: u16,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Hit {
    pub title: String,
    pub path: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub start: Option<u32>,
    #[serde(default)]
    pub end: Option<u32>,
    #[serde(default, alias = "snippet")]
    pub text: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Note {
    pub path: String,
    #[serde(default)]
    pub title: String,
    #[serde(default = "first_line")]
    pub start: u32,
    #[serde(alias = "body")]
    pub text: String,
}

fn first_line() -> u32 {
    1
}

#[derive(Clone, Default, Deserialize)]
pub struct Inventory {
    pub apps: Vec<AppEntry>,
    pub bots: Vec<Bot>,
    pub checked: String,
}

#[derive(Clone, Deserialize)]
pub struct AppEntry {
    pub name: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Clone, Deserialize)]
pub struct Bot {
    pub name: String,
    pub model: String,
}

/// Um projeto do AI Memory, como aparece em `projects.json`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub origins: Vec<String>,
}

/// Identificador de projeto a partir do nome: minúsculas, sem acento, palavras ligadas por hífen.
pub fn slugify(title: &str) -> String {
    let mut slug = String::new();
    for ch in title.to_lowercase().chars() {
        let plain = match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        };
        if plain.is_ascii_alphanumeric() {
            slug.push(plain);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_end_matches('-').chars().take(64).collect();
    slug.trim_end_matches('-').to_owned()
}

fn valid_project_id(project: &str) -> Result<()> {
    if project.is_empty()
        || project.len() > 64
        || !project
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        || project.starts_with('-')
    {
        return Err("Use um identificador de projeto com letras, números, hífen ou sublinhado.".into());
    }
    Ok(())
}

/// Data de hoje no relógio local do Windows, `dd/mm/aaaa`.
#[cfg(windows)]
fn today() -> String {
    #[repr(C)]
    #[derive(Default)]
    struct WinTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(time: *mut WinTime);
    }
    let mut time = WinTime::default();
    // SAFETY: GetLocalTime só preenche a estrutura SYSTEMTIME recebida.
    unsafe { GetLocalTime(&mut time) };
    format!("{:02}/{:02}/{}", time.day, time.month, time.year)
}

/// Agora no relógio local, `aaaa-mm-dd hh:mm:ss`: a ordem de texto é a ordem do tempo.
#[cfg(windows)]
pub fn now_stamp() -> String {
    #[repr(C)]
    #[derive(Default)]
    struct WinTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(time: *mut WinTime);
    }
    let mut t = WinTime::default();
    // SAFETY: GetLocalTime só preenche a estrutura SYSTEMTIME recebida.
    unsafe { GetLocalTime(&mut t) };
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second)
}

#[cfg(not(windows))]
pub fn now_stamp() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let (y, m, d) = civil_from_days(secs / 86_400);
    let rest = secs % 86_400;
    format!("{y}-{m:02}-{d:02} {:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Data de hoje em UTC, `dd/mm/aaaa`, sem depender de biblioteca de datas.
#[cfg(not(windows))]
fn today() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
        / 86_400;
    let (y, m, d) = civil_from_days(days);
    format!("{d:02}/{m:02}/{y}")
}

#[cfg_attr(windows, allow(dead_code))]
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// O texto da ficha `notes/projeto.md`, no mesmo formato das fichas criadas na instalação.
pub fn project_card(title: &str, origins: &[String], description: &str, date: &str) -> String {
    let origin = if description.trim().is_empty() {
        format!("Projeto criado no Rizoma Desktop em {date}.")
    } else {
        description.trim().to_owned()
    };
    let mut body = format!("# {title}\n\n## Origem\n\n{origin}\n");
    if !origins.is_empty() {
        body.push_str(&format!("\nOnde o trabalho acontece: {}.\n", origins.join(", ")));
    }
    body.push_str(&format!(
        "\n## Continuidade\n\nFicha criada no Rizoma Desktop em {date}. Acrescente decisões, entregas e pendências com a fonte quando o projeto avançar.\n"
    ));
    body
}

pub fn hidden(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    if Path::new(command.get_program()).file_stem().is_some_and(|nome| nome.eq_ignore_ascii_case("git")) {
        let herdado: Vec<(String, String)> = env::vars().collect();
        for (chave, valor) in crate::gitops::config_git_do_rizoma(&herdado) {
            command.env(chave, valor);
        }
    }
    command
}

impl Local {
    pub fn load() -> Result<Self> {
        let root = match env::var_os("RIZOMA_LOCAL_DIR") {
            Some(path) => PathBuf::from(path),
            None => PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA ausente")?)
                .join("Rizoma")
                .join("desktop"),
        };
        let raw = fs::read_to_string(root.join("settings.json"))
            .map_err(|e| format!("Configuração local do Rizoma indisponível: {e}"))?;
        Ok(Self {
            root,
            config: Arc::new(serde_json::from_str(raw.trim_start_matches('\u{feff}'))?),
            startup: Arc::new(Mutex::new(())),
        })
    }

    pub fn vault(&self) -> &Path {
        &self.config.vault
    }

    pub fn data_path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn inventory(&self) -> Result<Inventory> {
        let raw = fs::read_to_string(self.root.join("inventory.json"))?;
        Ok(serde_json::from_str(raw.trim_start_matches('\u{feff}'))?)
    }

    fn knowledge_path(&self) -> PathBuf {
        self.vault()
            .join(".obsidian/plugins/rizoma-agents/knowledge.py")
    }

    fn vault_call<T: DeserializeOwned>(&self, args: &[&str]) -> Result<T> {
        let mut command = Command::new(&self.config.python);
        command
            .args(["-B", "-X", "utf8"])
            .arg(self.knowledge_path())
            .env("OBSIDIAN_VAULT_PATH", self.vault())
            .args(args);
        parse(&run(command, None)?)
    }

    pub fn vault_status(&self) -> Result<Value> {
        self.vault_call(&["status"])
    }

    pub fn vault_search(&self, query: &str) -> Result<Vec<Hit>> {
        validate_query(query)?;
        self.vault_call(&["search", "--limit", "20", "--", query])
    }

    pub fn vault_read(&self, path: &str, start: u32) -> Result<Note> {
        self.checked_note(path)?;
        self.vault_call(&[
            "read",
            "--start",
            &start.max(1).to_string(),
            "--lines",
            "140",
            "--",
            path,
        ])
    }

    pub fn capture(&self, title: &str, body: &str, source: &str) -> Result<String> {
        validate_content(title, body)?;
        if source.len() > 1000 {
            return Err("A origem deve ter até 1000 bytes.".into());
        }
        let name = self.root.join(format!("capture-{}.md", unique_id()));
        let file = TempCapture(name);
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&file.0)?
            .write_all(body.as_bytes())?;
        let args = [
            "capture",
            &format!("--title={title}"),
            "--body-file",
            file.0.to_str().ok_or("Caminho da captura inválido.")?,
            &format!("--source={source}"),
            "--engine",
            "rizoma",
        ];
        let saved: Value = self.vault_call(&args)?;
        Ok(saved["path"]
            .as_str()
            .ok_or("A captura não retornou um caminho.")?
            .to_owned())
    }

    fn checked_note(&self, path: &str) -> Result<PathBuf> {
        let relative = Path::new(path);
        if relative.components().any(
            |part| !matches!(part, Component::Normal(p) if !p.to_string_lossy().starts_with('.')),
        ) || relative
            .extension()
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("md"))
        {
            return Err("Selecione um caminho relativo de nota Markdown.".into());
        }
        let vault = self.vault().canonicalize()?;
        let file = vault.join(relative).canonicalize()?;
        if !file.starts_with(&vault) || !file.is_file() {
            return Err("O caminho não identifica uma nota dentro do vault.".into());
        }
        Ok(file)
    }

    pub fn open_note(&self, path: &str) -> Result<()> {
        let file = self.checked_note(path)?;
        let name = file.to_string_lossy();
        let plain = name.strip_prefix(r"\\?\").unwrap_or(&name);
        let uri = format!("obsidian://open?path={}", percent_encode(plain));
        Command::new("explorer.exe").arg(uri).spawn()?;
        Ok(())
    }

    pub fn openbot_exe() -> Option<PathBuf> {
        let app = PathBuf::from(env::var_os("LOCALAPPDATA")?).join("Programs/OpenBot/OpenBot.exe");
        app.is_file().then_some(app)
    }

    /// Abre o OpenBot ou traz a janela dele para a frente (o app só roda uma instância).
    pub fn open_openbot(&self) -> Result<()> {
        let app = Self::openbot_exe().ok_or("O executável do OpenBot não está no local inventariado.")?;
        Command::new(app).spawn()?;
        Ok(())
    }

    /// Coloca a passagem na conversa do bot e abre o OpenBot. Se o app estiver fechado ou tiver
    /// reiniciado, abre o app e tenta de novo por até 40 s com a mesma chave, sem duplicar a mensagem.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn send_to_openbot(&self, bot: &str, text: &str) -> Result<crate::openbot::Sent> {
        self.send_to_openbot_with(bot, text, true)
    }

    /// Como [`Self::send_to_openbot`]; com `bring_front` falso, o OpenBot só é aberto se estiver fechado.
    pub fn send_to_openbot_with(&self, bot: &str, text: &str, bring_front: bool) -> Result<crate::openbot::Sent> {
        use crate::openbot::{self, Failure};
        let dir = openbot::automation_dir()?;
        let key = format!("rizoma-{}", unique_id());
        let attempt = || openbot::connection(&dir).and_then(|target| openbot::send(&target, bot, text, &key));
        let sent = match attempt() {
            Ok(sent) => sent,
            Err(Failure::Refused(reason)) => return Err(reason.into()),
            Err(_) => {
                self.open_openbot()?;
                let mut last = Failure::Unreachable("O OpenBot não respondeu.".into());
                let mut found = None;
                for _ in 0..40 {
                    thread::sleep(Duration::from_secs(1));
                    match attempt() {
                        Ok(sent) => {
                            found = Some(sent);
                            break;
                        }
                        Err(Failure::Refused(reason)) => return Err(reason.into()),
                        Err(other) => last = other,
                    }
                }
                found.ok_or_else(|| format!("{last} Abra o OpenBot e tente de novo."))?
            }
        };
        if bring_front {
            self.open_openbot()?;
        }
        Ok(sent)
    }

    fn engine(&self, action: &str) -> Command {
        let mut command = Command::new(self.root.join("ai-memory.exe"));
        command
            .arg(action)
            .arg("--data-dir")
            .arg(self.root.join("ai-memory"))
            .current_dir(&self.root);
        for (key, _) in env::vars_os() {
            if key.to_string_lossy().starts_with("AI_MEMORY_") {
                command.env_remove(key);
            }
        }
        command
    }

    fn ensure_engine(&self) -> Result<()> {
        let _lock = self
            .startup
            .lock()
            .map_err(|_| "Falha ao verificar o AI Memory.")?;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.config.port));
        let ready = || TcpStream::connect_timeout(&address, Duration::from_millis(125)).is_ok();
        if ready() {
            return Ok(());
        }
        let log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root.join("ai-memory.log"))?;
        let mut command = self.engine("serve");
        command
            .args([
                "--transport",
                "http",
                "--bind",
                &address.to_string(),
                "--no-watcher",
                "--workspace",
                "local",
                "--project",
                "rizoma",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log);
        let mut child = hidden(&mut command).spawn()?;
        for _ in 0..40 {
            if ready() {
                return Ok(());
            }
            if child.try_wait()?.is_some() {
                thread::sleep(Duration::from_millis(250));
                if ready() {
                    return Ok(());
                }
                break;
            }
            thread::sleep(Duration::from_millis(125));
        }
        Err(
            "O AI Memory não iniciou em 127.0.0.1. Confira ai-memory.log na pasta local do Rizoma."
                .into(),
        )
    }

    fn scoped_engine(&self, action: &str, project: &str) -> Result<Command> {
        valid_project_id(project)?;
        self.ensure_engine()?;
        let mut command = self.engine(action);
        command.args(["--workspace", "local", "--project", project]);
        Ok(command)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn python(&self) -> &Path {
        &self.config.python
    }

    fn python_json<T: DeserializeOwned>(&self, code: &str) -> Result<T> {
        let mut command = Command::new(&self.config.python);
        command.args(["-I", "-X", "utf8", "-c", code]);
        parse(&run(command, None)?)
    }

    /// Bots, rotinas, esteiras, uso e assinaturas, tudo em modo somente leitura.
    pub fn fontes(&self) -> Result<crate::fontes::Fontes> {
        self.python_json(crate::fontes::PROBE_PY)
    }

    /// Todas as notas do índice local do vault, com tipo, tags e data.
    pub fn acervo(&self) -> Result<Vec<crate::acervo::Doc>> {
        self.python_json(crate::acervo::ACERVO_PY)
    }

    pub fn acervo_index() -> Option<PathBuf> {
        Some(PathBuf::from(env::var_os("LOCALAPPDATA")?).join("Rizoma/knowledge/index.sqlite"))
    }

    /// Muda modelo, esforço e runtime de um bot pela API local.
    pub fn bot_settings(&self, agent_id: &str, model: &str, effort: Option<&str>, provider: Option<&str>) -> Result<String> {
        let dir = crate::openbot::automation_dir()?;
        let target = crate::openbot::connection(&dir)?;
        Ok(crate::openbot::set_settings(&target, agent_id, model, effort, provider)?)
    }

    /// Começa um chat novo no bot pela API local.
    pub fn bot_new_chat(&self, agent_id: &str) -> Result<()> {
        let dir = crate::openbot::automation_dir()?;
        let target = crate::openbot::connection(&dir)?;
        Ok(crate::openbot::clear_context(&target, agent_id)?)
    }

    /// Dispara uma rotina agora, pela API local. Devolve o id da entrega para acompanhar.
    pub fn run_routine(&self, agent_id: &str, routine_id: &str) -> Result<String> {
        let dir = crate::openbot::automation_dir()?;
        let target = crate::openbot::connection(&dir)?;
        Ok(crate::openbot::run_routine(&target, agent_id, routine_id)?)
    }

    /// Quantas perguntas ou aprovações do bot esperam uma pessoa no OpenBot.
    pub fn openbot_pending(&self, agent_id: &str) -> Result<usize> {
        let dir = crate::openbot::automation_dir()?;
        let target = crate::openbot::connection(&dir)?;
        Ok(crate::openbot::pending(&target, agent_id)?)
    }

    /// A situação de uma mensagem enviada a um bot: status e, ao terminar, a resposta.
    pub fn openbot_delivery(&self, agent_id: &str, delivery: &str) -> Result<crate::openbot::Delivery> {
        let dir = crate::openbot::automation_dir()?;
        let target = crate::openbot::connection(&dir)?;
        Ok(crate::openbot::delivery(&target, agent_id, delivery)?)
    }

    pub fn projects(&self) -> Vec<Project> {
        fs::read_to_string(self.root.join("projects.json"))
            .ok()
            .and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    }

    fn save_projects(&self, list: &[Project]) -> Result<()> {
        let staging = self.root.join("projects.tmp");
        fs::write(&staging, serde_json::to_string_pretty(list)?)?;
        fs::rename(&staging, self.root.join("projects.json"))?;
        Ok(())
    }

    /// Cria a ficha `notes/projeto.md` do projeto no AI Memory e acrescenta o projeto à lista.
    /// Nunca sobrescreve: recusa um identificador já listado ou com ficha existente.
    pub fn create_project(
        &self,
        title: &str,
        id: &str,
        origins: &[String],
        description: &str,
    ) -> Result<Project> {
        let title = title.trim();
        if title.is_empty() || title.contains(['\r', '\n']) || title.chars().count() > 120 {
            return Err("Dê ao projeto um nome de até 120 caracteres, em uma linha.".into());
        }
        valid_project_id(id)?;
        let mut list = self.projects();
        if let Some(existing) = list.iter().find(|p| p.id == id) {
            return Err(format!("O identificador {id} já é do projeto {}.", existing.title).into());
        }
        let mut read = self.scoped_engine("read-page", id)?;
        read.args(["--json", "--path=notes/projeto.md"]);
        if run(read, None).is_ok() {
            return Err(format!(
                "O AI Memory já tem uma ficha em local/{id}. Escolha outro identificador."
            )
            .into());
        }
        let body = project_card(title, origins, description, &today());
        validate_content(title, &body)?;
        let mut write = self.scoped_engine("write-page", id)?;
        write.args([
            "--path",
            "notes/projeto.md",
            &format!("--title={title}"),
            "--kind",
            "fact",
            "--body",
            "-",
        ]);
        run(write, Some(&body))?;
        let project = Project {
            id: id.to_owned(),
            title: title.to_owned(),
            origins: origins.to_vec(),
        };
        list.push(project.clone());
        self.save_projects(&list)?;
        Ok(project)
    }

    pub fn memory_status(&self) -> Result<Value> {
        self.ensure_engine()?;
        let mut command = self.engine("status");
        command.arg("--json");
        parse(&run(command, None)?)
    }

    pub fn memory_search(&self, project: &str, query: &str) -> Result<Vec<Hit>> {
        validate_query(query)?;
        let terms: Vec<_> = query
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|term| !term.is_empty())
            .map(|term| format!("\"{term}\""))
            .collect();
        if terms.is_empty() {
            return Err("Digite pelo menos uma palavra.".into());
        }
        let mut command = self.scoped_engine("search", project)?;
        command.args(["--json", "--limit", "20", "--", &terms.join(" AND ")]);
        parse(&run(command, None)?)
    }

    pub fn memory_read(&self, project: &str, path: &str) -> Result<Note> {
        let mut command = self.scoped_engine("read-page", project)?;
        command.args(["--json", &format!("--path={path}")]);
        parse(&run(command, None)?)
    }

    pub fn memory_write(
        &self,
        project: &str,
        title: &str,
        body: &str,
        kind: &str,
    ) -> Result<String> {
        validate_content(title, body)?;
        if !matches!(kind, "fact" | "rule" | "decision" | "gotcha") {
            return Err("Tipo de memória inválido.".into());
        }
        let path = format!("notes/rizoma-{}.md", unique_id());
        let mut command = self.scoped_engine("write-page", project)?;
        command.args([
            "--path",
            &path,
            &format!("--title={title}"),
            "--kind",
            kind,
            "--tier",
            "working",
            "--body",
            "-",
        ]);
        run(command, Some(body))?;
        Ok(path)
    }
}

fn validate_query(query: &str) -> Result<()> {
    if query.trim().is_empty() || query.len() > 500 {
        return Err("Digite uma busca de até 500 bytes.".into());
    }
    Ok(())
}

fn validate_content(title: &str, body: &str) -> Result<()> {
    if title.trim().is_empty() || body.trim().is_empty() || title.contains(['\r', '\n']) {
        return Err("Preencha o título em uma linha e o conteúdo.".into());
    }
    if title.len() > 250 || body.len() > 60_000 {
        return Err("Título ou conteúdo acima do limite. Envie um trecho menor.".into());
    }
    Ok(())
}

fn parse<T: DeserializeOwned>(raw: &str) -> Result<T> {
    Ok(serde_json::from_str(raw.trim_start_matches('\u{feff}'))?)
}

fn run(mut command: Command, input: Option<&str>) -> Result<String> {
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = hidden(&mut command).spawn()?;
    if let Some(text) = input {
        let writer = child
            .stdin
            .take()
            .ok_or("Não foi possível abrir a entrada do processo.")?;
        let bytes = text.as_bytes().to_vec();
        let send = thread::spawn(move || {
            let mut writer = writer;
            writer.write_all(&bytes)
        });
        let output = child.wait_with_output()?;
        if output.status.success() {
            send.join().map_err(|_| "Falha ao enviar conteúdo.")??;
        }
        return output_text(output);
    }
    output_text(child.wait_with_output()?)
}

fn output_text(output: std::process::Output) -> Result<String> {
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        let lines: Vec<_> = message
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let summary = lines.last().copied().unwrap_or("O comando não concluiu.");
        return Err(summary.chars().take(450).collect::<String>().into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn unique_id() -> String {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{stamp}-{}", std::process::id())
}

fn percent_encode(text: &str) -> String {
    let mut escaped = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            escaped.push(char::from(byte));
        } else {
            escaped.push_str(&format!("%{byte:02X}"));
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("rizoma-local-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_local(root: &Path) -> Local {
        Local {
            root: root.to_path_buf(),
            config: Arc::new(Config {
                vault: root.to_path_buf(),
                python: PathBuf::from("python"),
                port: 1,
            }),
            startup: Arc::new(Mutex::new(())),
        }
    }

    #[test]
    fn identificador_a_partir_do_nome() {
        assert_eq!(slugify("Pitangui Fernandes Engenharia"), "pitangui-fernandes-engenharia");
        assert_eq!(slugify("  Casa de Umbanda — Xangô & Iemanjá! "), "casa-de-umbanda-xango-iemanja");
        assert_eq!(slugify("Ação 360°"), "acao-360");
        assert_eq!(slugify("---"), "");
        assert_eq!(slugify(&"a".repeat(90)).len(), 64);
        assert!(valid_project_id(&slugify("Sabor na Brasa")).is_ok());
        assert!(valid_project_id("-x").is_err() && valid_project_id("a/b").is_err() && valid_project_id("").is_err());
    }

    #[test]
    fn ficha_do_projeto_tem_origem_e_continuidade() {
        let origins = vec!["OpenBot".to_owned(), "Claude Code".to_owned()];
        let card = project_card("Loja Nova", &origins, "Site e automações da loja.", "17/11/2026");
        assert!(card.starts_with("# Loja Nova\n\n## Origem\n\nSite e automações da loja.\n"));
        assert!(card.contains("Onde o trabalho acontece: OpenBot, Claude Code."));
        assert!(card.contains("## Continuidade"));
        let empty = project_card("X", &[], "  ", "01/01/2027");
        assert!(empty.contains("Projeto criado no Rizoma Desktop em 01/01/2027."));
        assert!(!empty.contains("Onde o trabalho acontece"));
    }

    #[test]
    fn data_civil_a_partir_dos_dias() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_409), (2025, 11, 17));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
    }

    #[test]
    fn lista_de_projetos_e_gravada_e_lida_de_volta() {
        let root = scratch("lista");
        let local = fake_local(&root);
        assert!(local.projects().is_empty());
        let list = vec![Project {
            id: "rizoma".into(),
            title: "Rizoma".into(),
            origins: vec!["Obsidian".into()],
        }];
        local.save_projects(&list).unwrap();
        assert_eq!(local.projects(), list);
        assert!(!root.join("projects.tmp").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recusa_projeto_repetido_ou_mal_nomeado_antes_de_tocar_no_ai_memory() {
        let root = scratch("repetido");
        let local = fake_local(&root);
        local
            .save_projects(&[Project {
                id: "rizoma".into(),
                title: "Rizoma".into(),
                origins: vec![],
            }])
            .unwrap();
        let repeated = local.create_project("Outro", "rizoma", &[], "").unwrap_err();
        assert!(repeated.to_string().contains("já é do projeto Rizoma"));
        assert!(local.create_project("  ", "novo", &[], "").is_err());
        assert!(local.create_project("Linha\nquebrada", "novo", &[], "").is_err());
        assert!(local.create_project("Ok", "com espaço", &[], "").is_err());
        assert_eq!(local.projects().len(), 1, "nada foi acrescentado");
        let _ = fs::remove_dir_all(&root);
    }

    /// Cria um projeto de verdade num AI Memory isolado: servidor próprio, numa porta livre e numa pasta
    /// temporária, sem tocar no servidor nem nos projetos reais. Depois do teste, encerre o servidor
    /// temporário (linha de comando com `rizoma-local-ai-memory`).
    /// `cargo test --release -- --ignored cria_projeto_real`
    #[test]
    #[ignore = "sobe um servidor ai-memory.exe real isolado"]
    fn cria_projeto_real_num_ai_memory_isolado() {
        let real = Local::load().unwrap();
        let root = scratch("ai-memory");
        // Cópia, não hard link: um link para o executável em uso pelo servidor real não pode ser apagado.
        fs::copy(real.root.join("ai-memory.exe"), root.join("ai-memory.exe")).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert_ne!(port, real.config.port);
        fs::create_dir_all(root.join("ai-memory")).unwrap();
        fs::write(
            root.join("ai-memory/config.toml"),
            format!(
                "language = \"pt-BR\"\nbind = \"127.0.0.1:{port}\"\nallowed_hosts = [\"127.0.0.1\", \"localhost\"]\nembedding_provider = \"none\"\n"
            ),
        )
        .unwrap();
        let local = Local {
            root: root.clone(),
            config: Arc::new(Config {
                vault: real.config.vault.clone(),
                python: real.config.python.clone(),
                port,
            }),
            startup: Arc::new(Mutex::new(())),
        };
        let origins = vec!["OpenBot".to_owned()];
        let project = local
            .create_project("Projeto de Teste Rizoma", "teste-rizoma", &origins, "Criado pelo teste.")
            .unwrap();
        assert_eq!(project.id, "teste-rizoma");
        let card = local.memory_read("teste-rizoma", "notes/projeto.md").unwrap();
        assert!(card.text.contains("Criado pelo teste."));
        assert_eq!(local.projects(), vec![project]);
        let again = local
            .create_project("Outro nome", "teste-rizoma", &origins, "")
            .unwrap_err();
        assert!(again.to_string().contains("já é do projeto"));
        assert!(card.text.contains(&today()), "a ficha usa a data local");
        drop(local);
        // Encerra o servidor temporário que o teste abriu; o servidor real não tem esta pasta.
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Get-CimInstance Win32_Process -Filter \"Name='ai-memory.exe'\" | Where-Object {{ $_.CommandLine -like '*{}*' }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force }}",
                    root.file_name().unwrap().to_string_lossy()
                ),
            ])
            .status();
        thread::sleep(Duration::from_millis(800));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn data_local_tem_formato_brasileiro() {
        let date = today();
        let parts: Vec<_> = date.split('/').collect();
        assert_eq!(parts.len(), 3, "{date}");
        assert_eq!((parts[0].len(), parts[1].len(), parts[2].len()), (2, 2, 4), "{date}");
    }

    /// Envio real, só manual, porque coloca uma mensagem na conversa de um bot:
    /// `RIZOMA_TESTE_BOT=Sett cargo test --release -- --ignored envio_real`
    #[test]
    #[ignore = "envio real para bot do OpenBot (requer RIZOMA_TESTE_BOT)"]
    fn envio_real_para_um_bot_do_openbot() {
        let bot = std::env::var("RIZOMA_TESTE_BOT").expect("defina RIZOMA_TESTE_BOT");
        let local = super::Local::load().unwrap();
        let sent = local
            .send_to_openbot(
                &bot,
                "Teste automático do Rizoma Desktop: esta mensagem chegou pelo botão Enviar da aba Passagens. Responda só “recebido”, sem outra ação.",
            )
            .unwrap();
        assert_eq!(sent.agent, bot);
        assert!(!sent.delivery.is_empty());
    }
}

struct TempCapture(PathBuf);

impl Drop for TempCapture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
