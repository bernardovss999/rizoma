//! Os harnesses deste computador que podem receber uma passagem.
//!
//! Três formas de entrega:
//! - **OpenBot**: a passagem entra na conversa do bot pela API local (`openbot.rs`).
//! - **CLI**: o harness abre num terminal novo, na pasta do vault, já com a passagem como primeiro pedido.
//! - **App**: aplicativos de desktop sem entrada de prompt externa. A passagem é copiada e o app é aberto.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Como cada CLI recebe o primeiro pedido de uma sessão interativa (conferido no `--help` de cada um).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// `claude "<pedido>"`
    Claude,
    /// `codex "<pedido>"`
    Codex,
    /// `hermes chat --query=<pedido>`: num terminal real o pedido abre a sessão interativa.
    Hermes,
    /// `agy --prompt-interactive "<pedido>"`
    Antigravity,
    /// `opencode --prompt "<pedido>" <pasta>`
    OpenCode,
    /// `grok "<pedido>"` na sessão interativa. O turno do Rizoma usa o headless em `sessions.rs`.
    Grok,
    /// Pedido posicional. O Rizoma ainda não conduz o turno; o seletor só mostra se o CLI existe.
    Cursor,
    Gemini,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open {
    Exe(PathBuf),
    /// Um app registrado no menu Iniciar, aberto por `shell:AppsFolder\<AppID>`.
    Shell(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delivery {
    OpenBot,
    Cli { exe: PathBuf, style: Style },
    App(Open),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Harness {
    pub label: String,
    pub delivery: Delivery,
}

impl Harness {
    /// O harness abre já com o pedido, sem colar.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn sends_prompt(&self) -> bool {
        !matches!(self.delivery, Delivery::App(_))
    }
}

/// Onde procurar. Separado do ambiente para os testes usarem pastas falsas.
pub struct Roots {
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub home: PathBuf,
    pub path: Vec<PathBuf>,
}

impl Roots {
    pub fn from_env() -> Self {
        let var = |name| std::env::var_os(name).map(PathBuf::from).unwrap_or_default();
        Self {
            local: var("LOCALAPPDATA"),
            roaming: var("APPDATA"),
            home: std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(PathBuf::from)
                .unwrap_or_default(),
            path: std::env::var_os("PATH")
                .map(|path| std::env::split_paths(&path).collect())
                .unwrap_or_default(),
        }
    }

    fn on_path(&self, exe: &str) -> Option<PathBuf> {
        // ENCAIXE paridade-b (T3 #40634): a listagem de cada pasta do PATH é reaproveitada entre as buscas.
        crate::t3::paridade_b::lista_path::achar_no_path(&self.path, exe)
    }
}

fn first_file(candidates: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    candidates.into_iter().find(|file| file.is_file())
}

/// O `codex.exe` mais recente que o Codex Desktop instalou, numa pasta com o hash da versão.
fn newest_codex(local: &Path) -> Option<PathBuf> {
    fs::read_dir(local.join("OpenAI/Codex/bin"))
        .ok()?
        .filter_map(|entry| {
            let file = entry.ok()?.path().join("codex.exe");
            let modified = file.metadata().ok()?.modified().ok()?;
            Some((modified, file))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, file)| file)
}

/// Os harnesses encontrados, na ordem da tela: OpenBot, CLIs que recebem o pedido, apps.
pub fn catalog(roots: &Roots, openbot: bool) -> Vec<Harness> {
    let (local, roaming) = (&roots.local, &roots.roaming);
    let mut found = Vec::new();
    if openbot {
        found.push(Harness {
            label: "OpenBot".into(),
            delivery: Delivery::OpenBot,
        });
    }
    let clis = [
        (
            "Claude Code",
            Style::Claude,
            first_file([roaming.join("npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe")])
                .or_else(|| roots.on_path("claude.exe")),
        ),
        (
            "Codex CLI",
            Style::Codex,
            newest_codex(local).or_else(|| roots.on_path("codex.exe")),
        ),
        (
            "Hermes Agent",
            Style::Hermes,
            first_file([local.join("hermes/bin/hermes.exe")]).or_else(|| roots.on_path("hermes.exe")),
        ),
        (
            "Antigravity CLI",
            Style::Antigravity,
            first_file([local.join("agy/bin/agy.exe")]).or_else(|| roots.on_path("agy.exe")),
        ),
        (
            "OpenCode CLI",
            Style::OpenCode,
            first_file([local.join("Programs/@opencodedesktop/resources/opencode-cli.exe")])
                .or_else(|| roots.on_path("opencode.exe")),
        ),
        (
            "Grok CLI",
            Style::Grok,
            first_file([roots.home.join(".grok/bin/grok.exe")]).or_else(|| roots.on_path("grok.exe")),
        ),
    ];
    for (label, style, exe) in clis {
        if let Some(exe) = exe {
            found.push(Harness {
                label: label.into(),
                delivery: Delivery::Cli { exe, style },
            });
        }
    }
    let opcionais = [
        (
            "Cursor CLI",
            Style::Cursor,
            first_file([
                roots.home.join(".local/bin/cursor-agent.exe"),
                roots.home.join(".local/bin/cursor-agent.cmd"),
                local.join("cursor-agent/cursor-agent.exe"),
            ])
            .or_else(|| roots.on_path("cursor-agent.exe"))
            .or_else(|| roots.on_path("cursor-agent.cmd")),
        ),
        (
            "Gemini CLI",
            Style::Gemini,
            first_file([roaming.join("npm/gemini.cmd"), roaming.join("npm/gemini.exe")])
                .or_else(|| roots.on_path("gemini.exe"))
                .or_else(|| roots.on_path("gemini.cmd")),
        ),
    ];
    for (label, style, exe) in opcionais {
        if let Some(exe) = exe {
            found.push(Harness {
                label: label.into(),
                delivery: Delivery::Cli { exe, style },
            });
        }
    }
    let apps = [
        (
            "Grok Bot",
            first_file([local.join("Programs/Grok Bot/Grok Bot.exe")]).map(Open::Exe),
        ),
        (
            "DeepSeek Harness",
            first_file([local.join("Programs/DeepSeek Harness/DeepSeek Harness.exe")]).map(Open::Exe),
        ),
        (
            "OpenCode Desktop",
            first_file([local.join("Programs/@opencodedesktop/OpenCode.exe")]).map(Open::Exe),
        ),
        (
            "Hermes Desktop",
            roaming
                .join("Microsoft/Windows/Start Menu/Programs/Hermes.lnk")
                .is_file()
                .then(|| Open::Shell("com.nousresearch.hermes".into())),
        ),
        (
            "Claude Desktop",
            local
                .join("Packages/Claude_pzs8sxrjxfjjc")
                .is_dir()
                .then(|| Open::Shell("Claude_pzs8sxrjxfjjc!Claude".into())),
        ),
        (
            "ChatGPT / Codex",
            local
                .join("Packages/OpenAI.Codex_2p2nqsd0c76g0")
                .is_dir()
                .then(|| Open::Shell("OpenAI.Codex_2p2nqsd0c76g0!App".into())),
        ),
        (
            "Microsoft Copilot",
            local
                .join("Packages/Microsoft.Copilot_8wekyb3d8bbwe")
                .is_dir()
                .then(|| Open::Shell("Microsoft.Copilot_8wekyb3d8bbwe!App".into())),
        ),
    ];
    for (label, open) in apps {
        if let Some(open) = open {
            found.push(Harness {
                label: label.into(),
                delivery: Delivery::App(open),
            });
        }
    }
    found
}

/// O Windows aceita até 32.767 caracteres na linha de comando inteira.
const COMMAND_LINE_LIMIT: usize = 30_000;

/// Os argumentos que abrem a sessão interativa com o pedido. O pedido vai inteiro num único argumento.
pub fn cli_args(style: Style, prompt: &str, dir: &Path) -> Vec<OsString> {
    let prompt = OsString::from(prompt);
    match style {
        Style::Claude | Style::Codex => vec![prompt],
        Style::Hermes => {
            let mut query = OsString::from("--query=");
            query.push(&prompt);
            vec!["chat".into(), query]
        }
        Style::Antigravity => vec!["--prompt-interactive".into(), prompt],
        Style::OpenCode => vec!["--prompt".into(), prompt, dir.into()],
        Style::Grok | Style::Cursor | Style::Gemini => vec![prompt],
    }
}

/// Abre o CLI num terminal novo, na pasta do vault, já com o pedido.
pub fn launch_cli(exe: &Path, style: Style, prompt: &str, dir: &Path) -> crate::local::Result<()> {
    if prompt.trim().is_empty() {
        return Err("A passagem está vazia.".into());
    }
    if prompt.encode_utf16().count() > COMMAND_LINE_LIMIT {
        return Err("A passagem é longa demais para abrir no terminal. Use Copiar contexto.".into());
    }
    let mut command = Command::new(exe);
    command.args(cli_args(style, prompt, dir)).current_dir(dir);
    #[cfg(windows)]
    command.creation_flags(0x0000_0010); // CREATE_NEW_CONSOLE: terminal próprio, com TTY real.
    command.spawn()?;
    Ok(())
}

/// Abre o CLI num terminal novo, na pasta dada, sem pedido: a sessão interativa normal.
pub fn open_cli(exe: &Path, dir: &Path) -> crate::local::Result<()> {
    let mut command = Command::new(exe);
    command.current_dir(dir);
    #[cfg(windows)]
    command.creation_flags(0x0000_0010);
    command.spawn()?;
    Ok(())
}

/// Abre o Claude Code interativo num terminal novo, retomando a sessão da thread, com a conta dela.
pub fn resume_cli(exe: &Path, dir: &Path, session: &str, env: &[(String, String)]) -> crate::local::Result<()> {
    if session.is_empty() || !session.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Sessão inválida.".into());
    }
    let mut command = Command::new(exe);
    command.args(["--resume", session]).current_dir(dir);
    for (k, v) in env {
        command.env(k, v);
    }
    #[cfg(windows)]
    command.creation_flags(0x0000_0010);
    command.spawn()?;
    Ok(())
}

/// O runtime do OpenBot que corresponde a este harness (campo `provider` dos bots).
pub fn runtime_of(label: &str) -> Option<&'static str> {
    let label = label.to_lowercase();
    match () {
        _ if label.starts_with("claude") => Some("claude"),
        _ if label.contains("codex") || label.contains("chatgpt") => Some("codex"),
        _ if label.contains("opencode") => Some("opencode"),
        // O Grok Bot (app) não tem conta nem uso registrados aqui; a conta Grok é a do Grok normal.
        _ if label.contains("grok bot") => None,
        _ if label.contains("grok") => Some("grok"),
        _ if label.contains("antigravity") => Some("antigravity"),
        _ if label.contains("hermes") => Some("hermes"),
        _ => None,
    }
}

pub fn launch_app(open: &Open) -> crate::local::Result<()> {
    match open {
        Open::Exe(exe) => Command::new(exe).spawn()?,
        Open::Shell(app_id) => Command::new("explorer.exe")
            .arg(format!(r"shell:AppsFolder\{app_id}"))
            .spawn()?,
    };
    Ok(())
}

/// O estilo de cada CLI pelo rótulo (para aceitar um executável escolhido à mão que o Rizoma não tinha achado).
pub fn style_of(label: &str) -> Option<Style> {
    Some(match label {
        "Claude Code" => Style::Claude,
        "Codex CLI" => Style::Codex,
        "Hermes Agent" => Style::Hermes,
        "Antigravity CLI" => Style::Antigravity,
        "OpenCode CLI" => Style::OpenCode,
        "Grok CLI" => Style::Grok,
        "Cursor CLI" => Style::Cursor,
        "Gemini CLI" => Style::Gemini,
        _ => return None,
    })
}

/// Os sete CLIs das Configurações, na ordem da tela.
pub const CLIS: [&str; 8] = ["Claude Code", "Codex CLI", "Grok CLI", "OpenCode CLI", "Hermes Agent", "Cursor CLI", "Gemini CLI", "Antigravity CLI"];

/// Põe por cima do que foi achado os executáveis escolhidos à mão (só os que existem como arquivo). Um CLI que não
/// foi achado mas tem caminho válido passa a existir. Faz `is_file`: chame fora da thread da janela.
pub fn apply_overrides(list: &mut Vec<Harness>, overrides: &std::collections::BTreeMap<String, String>) {
    for (label, path) in overrides {
        let file = PathBuf::from(path.trim());
        let Some(style) = style_of(label) else { continue };
        if !file.is_file() {
            continue;
        }
        match list.iter_mut().find(|h| &h.label == label) {
            Some(h) => h.delivery = Delivery::Cli { exe: file, style },
            None => list.push(Harness { label: label.clone(), delivery: Delivery::Cli { exe: file, style } }),
        }
    }
}

/// A primeira linha de `exe --version`, com limite de 6 s (mata o processo que não responde). Fora da thread da janela.
pub fn version_of(exe: &Path) -> String {
    let mut command = std::process::Command::new(exe);
    command.arg("--version").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    let Ok(mut child) = crate::local::hidden(&mut command).spawn() else { return String::new() };
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > std::time::Duration::from_secs(6) => {
                crate::sessions::kill_tree(child.id());
                let _ = child.wait();
                return String::new();
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(40)),
            Err(_) => return String::new(),
        }
    }
    let mut text = String::new();
    if let Some(mut out) = child.stdout.take() {
        use std::io::Read;
        let _ = out.read_to_string(&mut text);
    }
    text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(80).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn scratch(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("rizoma-harness-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn touch(file: PathBuf) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, b"").unwrap();
    }

    #[test]
    fn pedido_vai_inteiro_em_um_unico_argumento() {
        let prompt = "Destino: Codex CLI\nObjetivo: \"animações\" & mais -- teste\n\n---\nnota";
        let dir = Path::new(r"G:\Vault");
        assert_eq!(cli_args(Style::Claude, prompt, dir), vec![OsString::from(prompt)]);
        assert_eq!(cli_args(Style::Codex, prompt, dir), vec![OsString::from(prompt)]);
        assert_eq!(
            cli_args(Style::Hermes, prompt, dir),
            vec![OsString::from("chat"), OsString::from(format!("--query={prompt}"))]
        );
        assert_eq!(
            cli_args(Style::Antigravity, prompt, dir),
            vec![OsString::from("--prompt-interactive"), OsString::from(prompt)]
        );
        assert_eq!(
            cli_args(Style::OpenCode, prompt, dir),
            vec![OsString::from("--prompt"), OsString::from(prompt), OsString::from(dir)]
        );
    }

    #[test]
    fn encontra_so_o_que_esta_instalado_na_ordem_da_tela() {
        let root = scratch("catalogo");
        let local = root.0.join("Local");
        let roaming = root.0.join("Roaming");
        touch(roaming.join("npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe"));
        touch(local.join("OpenAI/Codex/bin/abc123/codex.exe"));
        touch(local.join("agy/bin/agy.exe"));
        touch(local.join("Programs/Grok Bot/Grok Bot.exe"));
        fs::create_dir_all(local.join("Packages/Claude_pzs8sxrjxfjjc")).unwrap();
        let roots = Roots {
            local: local.clone(),
            roaming,
            home: root.0.join("Home"),
            path: vec![],
        };
        let found = catalog(&roots, true);
        let labels: Vec<_> = found.iter().map(|h| h.label.as_str()).collect();
        assert_eq!(
            labels,
            ["OpenBot", "Claude Code", "Codex CLI", "Antigravity CLI", "Grok Bot", "Claude Desktop"]
        );
        assert!(found[..4].iter().all(Harness::sends_prompt));
        assert!(!found[4].sends_prompt() && !found[5].sends_prompt());
        assert_eq!(
            found[2].delivery,
            Delivery::Cli {
                exe: local.join("OpenAI/Codex/bin/abc123/codex.exe"),
                style: Style::Codex
            }
        );
        assert_eq!(
            found[5].delivery,
            Delivery::App(Open::Shell("Claude_pzs8sxrjxfjjc!Claude".into()))
        );
        assert!(catalog(&roots, false).iter().all(|h| h.label != "OpenBot"));
    }

    #[test]
    fn usa_o_path_quando_nao_ha_instalacao_conhecida() {
        let root = scratch("path");
        touch(root.0.join("bin/hermes.exe"));
        let roots = Roots {
            local: root.0.join("vazio"),
            roaming: root.0.join("vazio"),
            home: root.0.join("Home"),
            path: vec![root.0.join("bin")],
        };
        let found = catalog(&roots, false);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].label, "Hermes Agent");
        assert!(catalog(&roots, false).iter().all(|h| h.label != "Cursor CLI" && h.label != "Gemini CLI"));
    }

    #[test]
    fn grok_cursor_e_gemini_aparecem_quando_o_executavel_existe() {
        let root = scratch("opcionais");
        touch(root.0.join("Home/.grok/bin/grok.exe"));
        touch(root.0.join("bin/cursor-agent.cmd"));
        touch(root.0.join("Roaming/npm/gemini.cmd"));
        let roots = Roots {
            local: root.0.join("Local"),
            roaming: root.0.join("Roaming"),
            home: root.0.join("Home"),
            path: vec![root.0.join("bin")],
        };
        let found = catalog(&roots, false);
        let grok = found.iter().find(|h| h.label == "Grok CLI").unwrap();
        assert_eq!(
            grok.delivery,
            Delivery::Cli { exe: root.0.join("Home/.grok/bin/grok.exe"), style: Style::Grok }
        );
        assert!(matches!(found.iter().find(|h| h.label == "Cursor CLI").unwrap().delivery, Delivery::Cli { style: Style::Cursor, .. }));
        assert!(matches!(found.iter().find(|h| h.label == "Gemini CLI").unwrap().delivery, Delivery::Cli { style: Style::Gemini, .. }));
    }

    #[test]
    fn runtime_do_openbot_de_cada_harness() {
        assert_eq!(runtime_of("Claude Code"), Some("claude"));
        assert_eq!(runtime_of("Claude Desktop"), Some("claude"));
        assert_eq!(runtime_of("ChatGPT / Codex"), Some("codex"));
        assert_eq!(runtime_of("OpenCode Desktop"), Some("opencode"));
        assert_eq!(runtime_of("Grok Bot"), None, "o app Grok Bot não tem conta registrada");
        assert_eq!(runtime_of("Grok"), Some("grok"));
        assert_eq!(runtime_of("DeepSeek Harness"), None);
    }

    #[test]
    fn recusa_pedido_vazio_ou_longo_demais_sem_abrir_nada() {
        let missing = Path::new(r"C:\nao-existe\harness.exe");
        let dir = std::env::temp_dir();
        assert!(launch_cli(missing, Style::Claude, "  ", &dir).is_err());
        let long = "a".repeat(COMMAND_LINE_LIMIT + 1);
        let error = launch_cli(missing, Style::Claude, &long, &dir).unwrap_err();
        assert!(error.to_string().contains("longa demais"));
    }
}
