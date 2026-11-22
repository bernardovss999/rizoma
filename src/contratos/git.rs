//! Contratos de git do T3 (`packages/contracts/src/git.ts`) que a validação cobre.
//! Motivo desconhecido some. Caminho de arquivo guarda o espaço das pontas. Resposta antiga de PR assume a cabeça.

use serde_json::{Map, Value};

const FAILURE_REASONS: &[&str] = &[
    "authentication_failed",
    "branch_already_exists",
    "branch_checked_out_in_worktree",
    "config_locked",
    "host_key_unverified",
    "not_a_repository",
    "path_already_exists",
    "push_rejected_by_remote",
    "push_rejected_non_fast_forward",
    "ref_name_conflict",
    "ref_not_found",
    "remote_unreachable",
    "tag_would_be_clobbered",
];

const STACKED_ACTIONS: &[&str] = &["commit", "push", "create_pr", "commit_push", "commit_push_pr"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitCommandError {
    pub operation: String,
    pub command: String,
    pub cwd: String,
    pub detail: String,
    pub reason: Option<String>,
    pub message: String,
}

/// Caminho de git: não pode ser vazio, mas o espaço das pontas faz parte do nome.
pub fn git_file_path(value: &str) -> Result<String, &'static str> {
    if value.is_empty() { Err("caminho vazio") } else { Ok(value.to_owned()) }
}

pub fn decode_git_command_error(value: &Value) -> Result<GitCommandError, String> {
    let operation = value.get("operation").and_then(Value::as_str).unwrap_or("").to_owned();
    let command = value.get("command").and_then(Value::as_str).unwrap_or("").to_owned();
    let cwd = value.get("cwd").and_then(Value::as_str).unwrap_or("").to_owned();
    let detail = value.get("detail").and_then(Value::as_str).unwrap_or("").to_owned();
    if operation.is_empty() || command.is_empty() || detail.is_empty() {
        return Err("GitCommandError".into());
    }
    let reason = value.get("reason").and_then(Value::as_str).filter(|reason| FAILURE_REASONS.contains(reason)).map(str::to_owned);
    let suffix = reason.as_ref().map(|reason| format!(" ({reason})")).unwrap_or_default();
    let message = format!("Git command failed in {operation} ({cwd}): {detail}{suffix}");
    Ok(GitCommandError { operation, command, cwd, detail, reason, message })
}

/// Sem `isOnPullRequestHead`, a resposta antiga vale como cabeça do PR.
pub fn decode_prepare_pr_thread(value: &mut Value) -> Result<(), String> {
    let object = value.as_object_mut().ok_or("objeto")?;
    if !object.get("pullRequest").is_some_and(Value::is_object) {
        return Err("pullRequest".into());
    }
    let branch = object.get("branch").and_then(Value::as_str).unwrap_or("");
    if branch.trim().is_empty() {
        return Err("branch".into());
    }
    match object.get("worktreePath") {
        Some(Value::Null) => {}
        Some(Value::String(path)) if !path.trim().is_empty() => {}
        _ => return Err("worktreePath".into()),
    }
    if !object.contains_key("isOnPullRequestHead") {
        object.insert("isOnPullRequestHead".to_owned(), Value::Bool(true));
    }
    Ok(())
}

fn require_text(object: &Map<String, Value>, key: &str) -> Result<(), String> {
    let text = object.get(key).and_then(Value::as_str).ok_or_else(|| key.to_owned())?;
    if text.trim().is_empty() {
        return Err(key.to_owned());
    }
    Ok(())
}

/// `filePaths`, `oldPath` e `newPath` voltam com o espaço intacto. Vazio falha.
pub fn decode_git_paths(value: &Value) -> Result<Value, String> {
    let object = value.as_object().ok_or("objeto")?;
    if let Some(paths) = object.get("filePaths") {
        let paths = paths.as_array().ok_or("filePaths")?;
        if paths.is_empty() {
            return Err("filePaths".into());
        }
        for path in paths {
            let text = path.as_str().ok_or("filePaths")?;
            git_file_path(text).map_err(|_| "filePaths".to_owned())?;
        }
        require_text(object, "actionId")?;
        require_text(object, "cwd")?;
        let action = object.get("action").and_then(Value::as_str).unwrap_or("");
        if !STACKED_ACTIONS.contains(&action) {
            return Err("action".into());
        }
    }
    for key in ["oldPath", "newPath"] {
        if object.contains_key(key) {
            let text = object.get(key).and_then(Value::as_str).ok_or(key)?;
            git_file_path(text).map_err(|_| key.to_owned())?;
        }
    }
    Ok(value.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn motivo_novo_some_e_espaco_do_caminho_fica() {
        let error = decode_git_command_error(&json!({
            "_tag": "GitCommandError",
            "operation": "GitVcsDriver.createWorktree",
            "command": "git",
            "cwd": "/repo",
            "detail": "git worktree add failed",
            "reason": "added_by_a_newer_server"
        }))
        .unwrap();
        assert_eq!(error.reason, None);
        assert_eq!(error.message, "Git command failed in GitVcsDriver.createWorktree (/repo): git worktree add failed");

        let known = decode_git_command_error(&json!({
            "operation": "push",
            "command": "git",
            "cwd": "/repo",
            "detail": "rejected",
            "reason": "push_rejected_non_fast_forward"
        }))
        .unwrap();
        assert_eq!(known.reason.as_deref(), Some("push_rejected_non_fast_forward"));
        assert!(known.message.ends_with(" (push_rejected_non_fast_forward)"));

        let mut legacy = json!({
            "pullRequest": {"number": 42, "title": "PR threads", "url": "https://github.com/pingdotgg/codething-mvp/pull/42", "baseBranch": "main", "headBranch": "feature/pr-threads", "state": "open"},
            "branch": "feature/pr-threads",
            "worktreePath": "/tmp/pr-threads"
        });
        decode_prepare_pr_thread(&mut legacy).unwrap();
        assert_eq!(legacy["isOnPullRequestHead"], true);

        let input = json!({
            "actionId": "action-1",
            "cwd": "/repo",
            "action": "commit",
            "filePaths": [" leading.txt", "trailing.txt "]
        });
        assert_eq!(decode_git_paths(&input).unwrap(), input);
        assert!(decode_git_paths(&json!({"oldPath": "", "newPath": "a"})).is_err());
    }
}
