//! Abre links e arquivos do Markdown no programa padrão (sem janela de console).

use super::*;

pub(in crate::desktop) fn spawn_open(program: &str, args: &[String]) -> std::result::Result<(), String> {
    let mut command = std::process::Command::new(program);
    command.args(args);
    hide_console(&mut command);
    command.spawn().map(|_| ()).map_err(|error| format!("{program}: {error}"))
}

/// Abre um destino Markdown. É chamado pelo worker de segundo plano, pois inicia programas do sistema.
pub(in crate::desktop) fn open_markdown_target(target: md::LinkTarget) -> std::result::Result<(), String> {
    match target {
        md::LinkTarget::Browser(url) => {
            #[cfg(windows)]
            { spawn_open("rundll32", &["url.dll,FileProtocolHandler".into(), url]) }
            #[cfg(target_os = "macos")]
            { spawn_open("open", &[url]) }
            #[cfg(all(unix, not(target_os = "macos")))]
            { spawn_open("xdg-open", &[url]) }
        }
        md::LinkTarget::Editor { path, line, column } => {
            let location = match (line, column) {
                (Some(line), Some(column)) => format!("{}:{line}:{column}", path.display()),
                (Some(line), None) => format!("{}:{line}", path.display()),
                _ => path.to_string_lossy().into_owned(),
            };
            for variable in ["RIZOMA_EDITOR", "EDITOR", "VISUAL"] {
                if let Ok(program) = std::env::var(variable) {
                    if !program.trim().is_empty() {
                        let args = if line.is_some() { vec!["--goto".into(), location.clone()] } else { vec![location.clone()] };
                        if spawn_open(&program, &args).is_ok() { return Ok(()); }
                    }
                }
            }
            for (program, args) in [
                ("code", vec!["--goto".to_string(), location.clone()]),
                ("cursor", vec!["--goto".to_string(), location.clone()]),
                ("zed", vec![location.clone()]),
            ] {
                if spawn_open(program, &args).is_ok() { return Ok(()); }
            }
            #[cfg(windows)]
            { spawn_open("explorer.exe", &[path.to_string_lossy().into_owned()]) }
            #[cfg(target_os = "macos")]
            { spawn_open("open", &[path.to_string_lossy().into_owned()]) }
            #[cfg(all(unix, not(target_os = "macos")))]
            { spawn_open("xdg-open", &[path.to_string_lossy().into_owned()]) }
        }
    }
}
