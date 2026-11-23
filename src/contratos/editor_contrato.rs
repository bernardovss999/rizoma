//! Editores externos (T3 `packages/contracts/src/editor.ts` e `packages/shared/src/editor.ts`).
//!
//! A lista de editores (comando, argumentos base, estilo de abertura, esquema de link), o pedido de
//! abertura, os links `<esquema>://file/...` que abrem arquivo local, a URL de abertura remota, os
//! erros do lançador e onde procurar o executável quando ele não está no PATH (Windows, macOS, Linux).

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchStyle {
    DirectPath,
    Goto,
    LineColumn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorDef {
    pub id: &'static str,
    pub label: &'static str,
    pub commands: Option<&'static [&'static str]>,
    pub base_args: &'static [&'static str],
    pub launch_style: LaunchStyle,
    pub remote_scheme: Option<&'static str>,
    pub jetbrains_product_code: Option<&'static str>,
}

const fn ed(id: &'static str, label: &'static str, commands: Option<&'static [&'static str]>, base_args: &'static [&'static str], launch_style: LaunchStyle, remote_scheme: Option<&'static str>, jetbrains_product_code: Option<&'static str>) -> EditorDef {
    EditorDef { id, label, commands, base_args, launch_style, remote_scheme, jetbrains_product_code }
}

use LaunchStyle::*;

/// `EDITORS`, na ordem do T3.
pub const EDITORS: &[EditorDef] = &[
    ed("cursor", "Cursor", Some(&["cursor"]), &["--classic"], Goto, Some("cursor"), None),
    ed("trae", "Trae", Some(&["trae"]), &[], Goto, None, None),
    ed("kiro", "Kiro", Some(&["kiro"]), &["ide"], Goto, None, None),
    ed("vscode", "VS Code", Some(&["code"]), &[], Goto, Some("vscode"), None),
    ed("vscode-insiders", "VS Code Insiders", Some(&["code-insiders"]), &[], Goto, Some("vscode-insiders"), None),
    ed("vscodium", "VSCodium", Some(&["codium"]), &[], Goto, Some("vscodium"), None),
    ed("zed", "Zed", Some(&["zed", "zeditor"]), &[], DirectPath, Some("zed"), None),
    ed("antigravity", "Antigravity", Some(&["antigravity-ide", "agy-ide"]), &[], Goto, None, None),
    ed("idea", "IntelliJ IDEA", Some(&["idea"]), &[], LineColumn, None, Some("IU")),
    ed("aqua", "Aqua", Some(&["aqua"]), &[], LineColumn, None, Some("QA")),
    ed("clion", "CLion", Some(&["clion"]), &[], LineColumn, None, Some("CL")),
    ed("datagrip", "DataGrip", Some(&["datagrip"]), &[], LineColumn, None, Some("DB")),
    ed("dataspell", "DataSpell", Some(&["dataspell"]), &[], LineColumn, None, Some("DS")),
    ed("goland", "GoLand", Some(&["goland"]), &[], LineColumn, None, Some("GO")),
    ed("phpstorm", "PhpStorm", Some(&["phpstorm"]), &[], LineColumn, None, Some("PS")),
    ed("pycharm", "PyCharm", Some(&["pycharm"]), &[], LineColumn, None, Some("PY")),
    ed("rider", "Rider", Some(&["rider"]), &[], LineColumn, None, Some("RD")),
    ed("rubymine", "RubyMine", Some(&["rubymine"]), &[], LineColumn, None, Some("RM")),
    ed("rustrover", "RustRover", Some(&["rustrover"]), &[], LineColumn, None, Some("RR")),
    ed("webstorm", "WebStorm", Some(&["webstorm"]), &[], LineColumn, None, Some("WS")),
    ed("file-manager", "File Manager", None, &[], DirectPath, None, None),
];

pub fn editor(id: &str) -> Option<&'static EditorDef> {
    EDITORS.iter().find(|e| e.id == id)
}

fn esquema_remoto(e: &EditorDef) -> Option<&'static str> {
    e.remote_scheme.or(e.jetbrains_product_code.map(|_| "jetbrains"))
}

/// `REMOTE_CAPABLE_EDITOR_IDS`.
pub fn remote_capable_editor_ids() -> Vec<&'static str> {
    EDITORS.iter().filter(|e| esquema_remoto(e).is_some()).map(|e| e.id).collect()
}

/// `remoteSchemeForEditor`.
pub fn remote_scheme_for_editor(id: &str) -> Option<&'static str> {
    editor(id).and_then(esquema_remoto)
}

/// `LOCAL_FILE_LINK_SCHEMES`: editores "goto" com esquema abrem `<esquema>://file/<caminho>`.
pub fn local_file_link_schemes() -> Vec<&'static str> {
    EDITORS.iter().filter(|e| e.launch_style == Goto).filter_map(|e| e.remote_scheme).collect()
}

/// `isLocalEditorFileUrl`.
pub fn is_local_editor_file_url(url: &str) -> bool {
    let Some((esquema, resto)) = url.split_once("://") else { return false };
    if !local_file_link_schemes().contains(&esquema.to_ascii_lowercase().as_str()) {
        return false;
    }
    let (autoridade, caminho) = match resto.find('/') {
        Some(i) => (&resto[..i], &resto[i..]),
        None => (resto, ""),
    };
    autoridade.eq_ignore_ascii_case("file") && caminho.len() > 1
}

fn codificar(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn codificar_form(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b' ' => out.push('+'),
            b'*' | b'-' | b'.' | b'_' => out.push(b as char),
            _ if b.is_ascii_alphanumeric() => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `buildRemoteOpenUrl`: abre a pasta ou o arquivo de outra máquina pelo SSH do editor.
pub fn build_remote_open_url(editor_id: &str, host: &str, username: Option<&str>, absolute_path: &str, is_file: bool) -> Option<String> {
    let esquema = remote_scheme_for_editor(editor_id)?;
    let e = editor(editor_id)?;
    if let Some(codigo) = e.jetbrains_product_code {
        let mut params = vec![("h", host.to_string()), ("launchIde", "true".into()), ("ideHint", codigo.into()), ("projectHint", absolute_path.replace('\\', "/"))];
        if let Some(u) = username {
            params.push(("u", u.into()));
        }
        let q: Vec<String> = params.iter().map(|(k, v)| format!("{k}={}", codificar_form(v))).collect();
        return Some(format!("{esquema}://gateway/ssh/environment?{}", q.join("&")));
    }
    let posix = absolute_path.replace('\\', "/");
    let enraizado = if posix.starts_with('/') { posix } else { format!("/{posix}") };
    let host_cod = codificar(host);
    if editor_id == "zed" {
        let b = absolute_path.as_bytes();
        let zed = if b.len() >= 3 && (b[0] == b'C' || b[0] == b'c') && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') { enraizado[3..].to_string() } else { enraizado };
        let caminho: Vec<String> = zed.split('/').map(codificar).collect();
        let destino = match username {
            None => host_cod,
            Some(u) => format!("{}@{host_cod}", codificar(u)),
        };
        return Some(format!("{esquema}://ssh/{destino}{}", caminho.join("/")));
    }
    let caminho: Vec<String> = enraizado.split('/').map(codificar).collect();
    let simples = match username {
        None => host.to_string(),
        Some(u) => format!("{u}@{host}"),
    };
    let destino = if simples.contains('+') {
        let json = serde_json::json!({"hostName": host, "user": username}).to_string();
        json.bytes().map(|b| format!("{b:02x}")).collect::<String>()
    } else {
        simples
    };
    Some(format!("{esquema}://vscode-remote/ssh-remote+{}{}{}", codificar(&destino), caminho.join("/"), if is_file { ":1:1" } else { "" }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchEditorInput {
    pub cwd: String,
    pub editor: String,
    /// `Some((None, None))` abre o caminho exato sem posição.
    pub position: Option<(Option<u64>, Option<u64>)>,
    pub project_root: Option<String>,
    pub reveal: Option<bool>,
}

/// `LaunchEditorInput`.
pub fn decode_launch_editor_input(v: &Value) -> Result<LaunchEditorInput, String> {
    let aparado = |k: &str| v.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let cwd = aparado("cwd").ok_or("cwd inválido")?;
    let editor_id = v.get("editor").and_then(Value::as_str).filter(|e| editor(e).is_some()).ok_or("editor inválido")?.to_string();
    let positivo = |p: &Value, k: &str| -> Result<Option<u64>, String> {
        match p.get(k) {
            None => Ok(None),
            Some(n) => n.as_u64().filter(|n| *n >= 1).map(Some).ok_or_else(|| format!("{k} inválido")),
        }
    };
    let position = match v.get("position") {
        None => None,
        Some(p) => Some((positivo(p, "line")?, positivo(p, "column")?)),
    };
    let project_root = match v.get("projectRoot") {
        None => None,
        Some(_) => Some(aparado("projectRoot").ok_or("projectRoot inválido")?),
    };
    let reveal = match v.get("reveal") {
        None => None,
        Some(b) => Some(b.as_bool().ok_or("reveal inválido")?),
    };
    Ok(LaunchEditorInput { cwd, editor: editor_id, position, project_root, reveal })
}

/// `ExternalLauncherError`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExternalLauncherError {
    UnknownEditor { editor: String },
    UnsupportedEditor { editor: String },
    CommandNotFound { editor: String, command: String },
    UnsupportedTarget { editor: String },
    BrowserSpawn { command: String, args: Vec<String>, target: String },
    EditorSpawn { command: String, args: Vec<String>, editor: String, target: String },
}

impl ExternalLauncherError {
    pub fn message(&self) -> String {
        let linha = |c: &str, a: &[String]| std::iter::once(c.to_string()).chain(a.iter().cloned()).collect::<Vec<_>>().join(" ");
        match self {
            Self::UnknownEditor { editor } => format!("Unknown editor: {editor}"),
            Self::UnsupportedEditor { editor } => format!("Unsupported editor: {editor}"),
            Self::CommandNotFound { command, .. } => format!("Editor command not found: {command}"),
            Self::UnsupportedTarget { editor } => format!("{editor} cannot open a path containing line breaks or double quotes"),
            Self::BrowserSpawn { command, args, target } => format!("Failed to launch browser target '{target}' with '{}'", linha(command, args)),
            Self::EditorSpawn { command, args, editor, target } => format!("Failed to launch '{target}' in {editor} with '{}'", linha(command, args)),
        }
    }
}

fn nomes_de_instalacao(e: &EditorDef) -> Vec<&'static str> {
    match e.id {
        "vscode" => vec!["Visual Studio Code"],
        "vscode-insiders" => vec!["Visual Studio Code - Insiders"],
        "antigravity" => vec!["Antigravity IDE"],
        "idea" => vec!["IntelliJ IDEA", "IntelliJ IDEA CE", "IntelliJ IDEA Ultimate"],
        "pycharm" => vec!["PyCharm", "PyCharm CE"],
        "rider" => vec!["Rider", "JetBrains Rider"],
        _ => vec![e.label],
    }
}

fn juntar(a: &str, b: &str, sep: char) -> String {
    let a = a.trim_end_matches(['/', '\\']);
    format!("{a}{sep}{}", b.replace(['/', '\\'], &sep.to_string()))
}

/// Onde procurar o editor fora do PATH no Windows (`resolveEditorCommand`, ramo win32), em ordem.
/// `ler_pasta` lista uma pasta (vazia se não existe). Inclui os scripts do JetBrains Toolbox
/// (`idea1.cmd`, ...) por último.
pub fn windows_editor_candidates(e: &EditorDef, env: &dyn Fn(&str) -> Option<String>, ler_pasta: &dyn Fn(&str) -> Vec<String>) -> Vec<String> {
    let Some(comandos) = e.commands else { return Vec::new() };
    let comando = comandos[0];
    let mut raizes: Vec<String> = Vec::new();
    if let Some(l) = env("LOCALAPPDATA") {
        raizes.push(juntar(&l, "Programs", '\\'));
    }
    for k in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Some(r) = env(k).filter(|r| !r.is_empty()) {
            raizes.push(r);
        }
    }
    let nomes = nomes_de_instalacao(e);
    let mut c: Vec<String> = Vec::new();
    let mut toolbox: Option<String> = None;
    if e.launch_style == LineColumn {
        if let Some(l) = env("LOCALAPPDATA") {
            let dir = juntar(&l, "JetBrains/Toolbox/scripts", '\\');
            c.push(juntar(&dir, &format!("{comando}.cmd"), '\\'));
            toolbox = Some(dir);
        }
        for pasta in raizes.iter().flat_map(|r| [r.clone(), juntar(r, "JetBrains", '\\')]) {
            for entrada in ler_pasta(&pasta) {
                if nomes.iter().any(|n| entrada == *n || entrada.starts_with(&format!("{n} "))) {
                    c.push(juntar(&pasta, &format!("{entrada}\\bin\\{comando}64.exe"), '\\'));
                    c.push(juntar(&pasta, &format!("{entrada}\\bin\\{comando}.exe"), '\\'));
                }
            }
        }
    } else {
        let nome = match e.id {
            "vscode" => "Microsoft VS Code",
            "vscode-insiders" => "Microsoft VS Code Insiders",
            _ => e.label,
        };
        for r in &raizes {
            c.push(juntar(r, &format!("{nome}/resources/app/bin/{comando}.cmd"), '\\'));
            c.push(juntar(r, &format!("{nome}/resources/app/bin/code.cmd"), '\\'));
            c.push(juntar(r, &format!("{nome}/bin/{comando}.cmd"), '\\'));
            c.push(juntar(r, &format!("{nome}/bin/code.cmd"), '\\'));
            if e.id == "zed" {
                c.push(juntar(r, &format!("{nome}/bin/zed.exe"), '\\'));
                c.push(juntar(r, &format!("{nome}/zed.exe"), '\\'));
            }
        }
    }
    if let Some(dir) = toolbox {
        let mut extras: Vec<String> = ler_pasta(&dir)
            .into_iter()
            .filter(|n| n.starts_with(comando) && n.ends_with(".cmd") && {
                let meio = &n[comando.len()..n.len() - 4];
                !meio.is_empty() && meio.bytes().all(|b| b.is_ascii_digit())
            })
            .collect();
        extras.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
        c.extend(extras.into_iter().map(|n| juntar(&dir, &n, '\\')));
    }
    c
}

/// A pasta Zed mais próxima diz o canal: "nightly"/"preview" é pré-lançamento.
pub fn is_prerelease_zed_path(caminho: &str) -> bool {
    let partes: Vec<&str> = caminho.split(['/', '\\']).collect();
    partes[..partes.len().saturating_sub(1)].iter().rev().find(|p| p.to_lowercase().contains("zed")).is_some_and(|p| {
        let l = p.to_lowercase();
        l.contains("nightly") || l.contains("preview")
    })
}

/// Os argumentos base do comando achado: o Kiro do macOS/Windows não leva `ide` fora do PATH.
pub fn base_args_for_resolved(e: &EditorDef, achado_fora_do_path: bool, plataforma: &str) -> Vec<String> {
    if achado_fora_do_path && e.id == "kiro" && (plataforma == "darwin" || plataforma == "win32") {
        return Vec::new();
    }
    e.base_args.iter().map(|s| s.to_string()).collect()
}

fn toolbox_extras(dir: &str, comando: &str, sufixo: &str, ler_pasta: &dyn Fn(&str) -> Vec<String>, sep: char) -> Vec<String> {
    let mut extras: Vec<String> = ler_pasta(dir)
        .into_iter()
        .filter(|n| {
            n.starts_with(comando) && n.ends_with(sufixo) && n.len() >= comando.len() + sufixo.len() && {
                let meio = &n[comando.len()..n.len() - sufixo.len()];
                !meio.is_empty() && meio.bytes().all(|b| b.is_ascii_digit())
            }
        })
        .collect();
    extras.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
    extras.into_iter().map(|n| juntar(dir, &n, sep)).collect()
}

/// `Nome 2024.3.app` do JetBrains Toolbox: só número e ponto entre o nome e `.app`.
fn is_versioned_bundle(entrada: &str, nome: &str) -> bool {
    let Some(resto) = entrada.strip_prefix(&format!("{nome} ")).and_then(|r| r.strip_suffix(".app")) else { return false };
    resto.starts_with(|c: char| c.is_ascii_digit()) && resto.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// Candidatos do macOS (`resolveEditorCommand`, ramo darwin), em ordem: pacotes `.app` em
/// `~/Applications` e `/Applications` (com versões do Toolbox), o script do Toolbox e, para o Zed,
/// os comandos do PATH por último (o OpenZFS também instala um `zed`).
pub fn macos_editor_candidates(e: &EditorDef, home: Option<&str>, ler_pasta: &dyn Fn(&str) -> Vec<String>) -> Vec<String> {
    let Some(comandos) = e.commands else { return Vec::new() };
    let comando = comandos[0];
    let nomes = nomes_de_instalacao(e);
    let jetbrains = e.launch_style == LineColumn;
    let mut c: Vec<String> = Vec::new();
    let mut raizes: Vec<String> = Vec::new();
    if let Some(h) = home {
        raizes.push(juntar(h, "Applications", '/'));
    }
    raizes.push("/Applications".into());
    for raiz in &raizes {
        let mut pacotes: Vec<String> = nomes.iter().map(|n| format!("{n}.app")).collect();
        for entrada in ler_pasta(raiz) {
            if nomes.iter().any(|n| entrada == format!("{n}.app") || is_versioned_bundle(&entrada, n)) && !pacotes.contains(&entrada) {
                pacotes.push(entrada);
            }
        }
        for p in pacotes {
            let contents = juntar(&juntar(raiz, &p, '/'), "Contents", '/');
            if jetbrains || e.id == "zed" {
                c.push(juntar(&contents, &format!("MacOS/{}", if e.id == "zed" { "cli" } else { comando }), '/'));
            } else {
                c.push(juntar(&contents, &format!("Resources/app/bin/{comando}"), '/'));
                c.push(juntar(&contents, "Resources/app/bin/code", '/'));
            }
        }
    }
    let mut toolbox = None;
    if let (Some(h), true) = (home, jetbrains) {
        let dir = juntar(h, "Library/Application Support/JetBrains/Toolbox/scripts", '/');
        c.push(juntar(&dir, comando, '/'));
        toolbox = Some(dir);
    }
    if e.id == "zed" {
        c.extend(comandos.iter().map(|s| s.to_string()));
    }
    if let Some(dir) = toolbox {
        c.extend(toolbox_extras(&dir, comando, "", ler_pasta, '/'));
    }
    c
}

/// Candidatos do Linux (ramo linux): `~/.local/bin`, `/usr/local/bin`, `/usr/bin`, `/snap/bin` e
/// o Toolbox em `$XDG_DATA_HOME`; o Zed procura `zeditor` antes de `zed`.
pub fn linux_editor_candidates(e: &EditorDef, env: &dyn Fn(&str) -> Option<String>, ler_pasta: &dyn Fn(&str) -> Vec<String>) -> Vec<String> {
    let Some(comandos) = e.commands else { return Vec::new() };
    let comando = comandos[0];
    let home = env("HOME");
    let mut dirs: Vec<String> = Vec::new();
    if let Some(h) = &home {
        dirs.push(juntar(h, ".local/bin", '/'));
    }
    dirs.extend(["/usr/local/bin", "/usr/bin", "/snap/bin"].map(String::from));
    let data_home = env("XDG_DATA_HOME").filter(|d| !d.is_empty()).or_else(|| home.as_ref().map(|h| juntar(h, ".local/share", '/')));
    let mut toolbox = None;
    if let (true, Some(d)) = (e.launch_style == LineColumn, data_home) {
        let dir = juntar(&d, "JetBrains/Toolbox/scripts", '/');
        dirs.push(dir.clone());
        toolbox = Some(dir);
    }
    let mut c: Vec<String> = Vec::new();
    if e.id == "zed" {
        for nome in ["zeditor", "zed"] {
            c.push(nome.into());
            c.extend(dirs.iter().map(|d| juntar(d, nome, '/')));
        }
    } else {
        for d in &dirs {
            c.extend(comandos.iter().map(|n| juntar(d, n, '/')));
        }
    }
    if let Some(dir) = toolbox {
        c.extend(toolbox_extras(&dir, comando, "", ler_pasta, '/'));
    }
    c
}

/// Saída de `zed --version` do editor: código 0 e a primeira linha começa com "Zed" (o daemon
/// de eventos do OpenZFS, também `zed`, recusa `--version`).
pub fn is_zed_version_output(exit_code: Option<i32>, stdout: &str) -> bool {
    exit_code == Some(0) && stdout.starts_with("Zed")
}

/// Roda `comando --version` com prazo de 2 s; qualquer falha conta como "não é o Zed".
pub fn is_zed_editor(comando: &str) -> bool {
    is_zed_editor_com_prazo(comando, std::time::Duration::from_secs(2))
}

/// A sonda com prazo explícito (o T3 usa 2 s).
pub fn is_zed_editor_com_prazo(comando: &str, prazo: std::time::Duration) -> bool {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let Ok(mut filho) = Command::new(comando).arg("--version").stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped()).spawn() else { return false };
    let inicio = std::time::Instant::now();
    loop {
        match filho.try_wait() {
            Ok(Some(status)) => {
                let mut saida = String::new();
                if let Some(mut out) = filho.stdout.take() {
                    let _ = out.read_to_string(&mut saida);
                }
                return is_zed_version_output(status.code(), &saida);
            }
            Ok(None) if inicio.elapsed() < prazo => std::thread::sleep(std::time::Duration::from_millis(20)),
            _ => {
                let _ = filho.kill();
                return false;
            }
        }
    }
}
