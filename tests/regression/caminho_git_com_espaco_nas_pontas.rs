// Caminho de git com espaço nas pontas sobrevive; motivo de falha que esta versão não conhece some.
use serde_json::json;

use crate::contratos::git::{decode_git_command_error, decode_git_paths, decode_prepare_pr_thread};

#[test]
fn caminho_git_com_espaco_nas_pontas() {
    let commit = json!({"actionId": "action-1", "cwd": "/repo", "action": "commit", "filePaths": [" leading.txt", "trailing.txt "]});
    assert_eq!(decode_git_paths(&commit).unwrap(), commit);
    let diff = json!({"cwd": "/repo", "oldPath": " leading.txt", "newPath": "trailing.txt "});
    assert_eq!(decode_git_paths(&diff).unwrap(), diff);
    assert!(decode_git_paths(&json!({"oldPath": ""})).is_err());
}

#[test]
fn motivo_git_desconhecido_nao_entra_na_mensagem() {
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

    let mut legacy = json!({
        "pullRequest": {"number": 42},
        "branch": "feature/pr-threads",
        "worktreePath": "/tmp/pr-threads"
    });
    decode_prepare_pr_thread(&mut legacy).unwrap();
    assert_eq!(legacy["isOnPullRequestHead"], true);
}
