// RPC guardado: preparar PR em worktree e abrir PR empilhado pedem o segundo escopo.
use crate::contratos::permissoes_rpc::client_rpc_required_scopes;
use serde_json::json;

#[test]
fn worktree_e_pr_empilhado_alargam_o_escopo() {
    let prepare = json!({"cwd": "/repo", "reference": "123", "mode": "worktree", "threadId": "thread-1"});
    assert_eq!(
        client_rpc_required_scopes("git.preparePullRequestThread", Some(&prepare)).unwrap(),
        vec!["source-control:write", "orchestration:operate"]
    );
    let local = json!({"cwd": "/repo", "reference": "123", "mode": "local"});
    assert_eq!(
        client_rpc_required_scopes("git.preparePullRequestThread", Some(&local)).unwrap(),
        vec!["source-control:write"]
    );
    let stacked = json!({"actionId": "a", "cwd": "/repo", "action": "create_pr", "threadId": "thread-1"});
    assert_eq!(
        client_rpc_required_scopes("git.runStackedAction", Some(&stacked)).unwrap(),
        vec!["source-control:write", "orchestration:read"]
    );
    assert_eq!(client_rpc_required_scopes("preview.close", None).unwrap(), vec!["preview:operate"]);
    assert!(client_rpc_required_scopes("projects.listEntries", None).unwrap().is_empty());
    assert!(client_rpc_required_scopes("git.preparePullRequestThread", Some(&json!({"cwd": " ", "reference": "1", "mode": "local"}))).is_err());
}
