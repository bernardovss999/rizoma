//! Erro de processo do controle de versão.
//! Espelha as mensagens de `packages/contracts/src/vcs.ts`.
//! Autenticação, limite e recurso ausente trocam o detalhe. O resto fica genérico.

pub fn vcs_spawn_message(operation: &str, command: &str, cwd: &str) -> String {
    format!("VCS process failed to spawn in {operation}: {command} ({cwd})")
}

pub fn vcs_exit_detail(kind: &str, not_found_detail: Option<&str>) -> String {
    match kind {
        "authentication" => "Authentication failed.".to_owned(),
        "rate-limited" => "API rate limit exceeded.".to_owned(),
        "not-found" => not_found_detail.unwrap_or("VCS resource not found.").to_owned(),
        _ => "Process exited with a non-zero status.".to_owned(),
    }
}

pub fn vcs_exit_message(operation: &str, command: &str, cwd: &str, exit_code: i64, detail: &str) -> String {
    format!("VCS process failed in {operation}: {command} ({cwd}) exited with {exit_code} - {detail}")
}
