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
