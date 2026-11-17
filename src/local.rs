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

pub fn hidden(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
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

    pub fn open_graph(&self, native: bool) -> Result<()> {
        let appdata = PathBuf::from(env::var_os("APPDATA").ok_or("APPDATA ausente")?);
        let config: Value = parse(&fs::read_to_string(appdata.join("obsidian/obsidian.json"))?)?;
        let vault = self.vault().canonicalize()?;
        let id = config["vaults"]
            .as_object()
            .and_then(|entries| {
                entries.iter().find_map(|(id, entry)| {
                    let candidate = Path::new(entry["path"].as_str()?).canonicalize().ok()?;
                    (candidate == vault).then_some(id)
                })
            })
            .ok_or("O vault precisa estar registrado no Obsidian.")?;
        let view = if native { "native" } else { "sync" };
        let uri = format!(
            "obsidian://rizoma-graph?vault={}&view={view}",
            percent_encode(id)
        );
        let exe = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA ausente")?)
            .join("Programs/Obsidian/Obsidian.exe");
        if exe.is_file() {
            Command::new(exe).arg(uri).spawn()?;
        } else {
            Command::new("explorer.exe").arg(uri).spawn()?;
        }
        Ok(())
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

    pub fn open_destination(&self, name: &str) -> Result<()> {
        if name == "Claude Code" {
            let mut command = Command::new("cmd.exe");
            command
                .args(["/D", "/K", "claude"])
                .current_dir(self.vault());
            #[cfg(windows)]
            command.creation_flags(0x0000_0010);
            command.spawn()?;
            return Ok(());
        }
        let app_root = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA ausente")?);
        let app = match name {
            "OpenBot" => app_root.join("Programs/OpenBot/OpenBot.exe"),
            "Grok Bot" => app_root.join("Programs/Grok Bot/Grok Bot.exe"),
            _ => return Err("Destino desconhecido.".into()),
        };
        if !app.is_file() {
            return Err(format!("O executável de {name} não está no local inventariado.").into());
        }
        Command::new(app).spawn()?;
        Ok(())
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
        if project.is_empty()
            || project.len() > 64
            || !project
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            || project.starts_with('-')
        {
            return Err(
                "Use um identificador de projeto com letras, números, hífen ou sublinhado.".into(),
            );
        }
        self.ensure_engine()?;
        let mut command = self.engine(action);
        command.args(["--workspace", "local", "--project", project]);
        Ok(command)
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

struct TempCapture(PathBuf);

impl Drop for TempCapture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
