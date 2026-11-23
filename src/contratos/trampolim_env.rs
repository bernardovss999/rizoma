//! `env -C` tira o chdir do spawn bloqueante.
//! Espelha a função pura de `packages/shared/src/envTrampoline.ts`.
//!
//! Não devolve comando quando o `env` leria `NOME=valor` ou `-`.

pub const ENV_BIN: &str = "/usr/bin/env";

pub fn env_trampoline(command: &str, args: &[&str], cwd: Option<&str>) -> Option<(String, Vec<String>)> {
    if command.is_empty() || command == "-" || command.contains('=') {
        return None;
    }
    let mut out = Vec::new();
    if let Some(cwd) = cwd {
        out.push("-C".to_owned());
        out.push(cwd.to_owned());
    }
    out.push("--".to_owned());
    out.push(command.to_owned());
    out.extend(args.iter().map(|arg| (*arg).to_owned()));
    Some((ENV_BIN.to_owned(), out))
}

/// `supportsEnvChdir`: se o `/usr/bin/env` aceita `-C` (coreutils 8.28+; BusyBox não). Testa uma vez,
/// contra `/`, e guarda. No Windows não há `/usr/bin/env`: falso.
pub fn supports_env_chdir() -> bool {
    static CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHE.get_or_init(|| {
        std::path::Path::new(ENV_BIN).exists()
            && std::process::Command::new(ENV_BIN)
                .args(["-C", "/", "--", "/bin/sh", "-c", ":"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
    })
}
