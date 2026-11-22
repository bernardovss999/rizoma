// Checkout principal e submódulo não são worktree ligada; a pasta .t3 pode ainda não existir.
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::contratos::apps_mcp::{decode_mcp_app_call, mcp_app_request_message};
use crate::contratos::casa_dev::{points_at_linked_worktree, resolve_git_worktree_path, resolve_worktree_t3_home};
use crate::contratos::elo_simbolico::{follow_symlink, LinkRead};
use crate::contratos::id_limite_uso::UsageLimitSourceId;
use crate::contratos::runtime_node::{node_runtime_unavailable_message, resolve_node_executable, resolve_self_invocation, self_invocation_args, NodeProbe};

#[test]
fn gitdir_de_worktree() {
    assert!(points_at_linked_worktree("gitdir: /elsewhere/.git/worktrees/x\n"));
    assert!(points_at_linked_worktree("gitdir: /srv/myrepo.git/worktrees/x\n"));
    assert!(!points_at_linked_worktree("gitdir: ../.git/modules/sub\n"));
    assert!(!points_at_linked_worktree("not a gitdir pointer\n"));
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let root = std::env::temp_dir().join(format!("rizoma-devhome-{stamp}"));
    let nested = root.join("apps").join("web");
    fs::create_dir_all(&nested).unwrap();
    fs::write(root.join(".git"), "gitdir: /elsewhere/.git/worktrees/x\n").unwrap();
    let found = resolve_git_worktree_path(&nested).expect("worktree");
    assert_eq!(found.file_name().and_then(|name| name.to_str()), root.file_name().and_then(|name| name.to_str()));
    let home = resolve_worktree_t3_home(&nested).expect("home");
    assert!(home.ends_with(".t3"));
    assert!(!home.exists());
    fs::remove_file(root.join(".git")).unwrap();
    fs::create_dir(root.join(".git")).unwrap();
    assert!(resolve_git_worktree_path(&nested).is_none());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn app_mcp_recusa_com_a_frase_do_t3() {
    assert_eq!(mcp_app_request_message("session-stopped"), Some("The app's thread is not running. Send a message in the thread that created it to use the app again."));
    assert_eq!(mcp_app_request_message("user_input"), None);
    let value = serde_json::json!({"threadId":" t1 ","itemId":"i1","name":" tool ","arguments":{"a":1}});
    let call = decode_mcp_app_call(&value).expect("call");
    assert_eq!(call.name, "tool");
    assert!(decode_mcp_app_call(&serde_json::json!({"threadId":"t","itemId":"i","name":"  ","arguments":{}})).is_none());
    assert_eq!(UsageLimitSourceId::new("codex").0, "codex");
}

#[test]
fn node_empacotado_nao_chama_a_si_mesmo() {
    assert_eq!(node_runtime_unavailable_message("Antigravity"), "Antigravity requires Node.js. Install Node.js and make sure node is on PATH, then retry.");
    let script = resolve_self_invocation("node", false, &["node".into(), "cli.js".into()], |entry| format!("/app/{entry}"));
    assert_eq!(self_invocation_args(&script, &["start".into()]), vec!["/app/cli.js".to_owned(), "start".to_owned()]);
    let probe = NodeProbe { host_executable: "/app/rizoma".into(), packaged: true, resolved_node: Some("/usr/bin/node".into()), node_real: Some("/usr/bin/node".into()), host_dev: Some(1), host_ino: Some(9), node_dev: Some(1), node_ino: Some(9) };
    assert!(resolve_node_executable("Device automation", &probe).is_err());
    let other = NodeProbe { node_ino: Some(3), node_dev: Some(2), ..probe };
    assert_eq!(resolve_node_executable("Device automation", &other).unwrap(), "/usr/bin/node");
}

#[test]
fn link_demais_nao_devolve_o_caminho() {
    assert_eq!(follow_symlink("/repo/file", |_| LinkRead::NotLink, |dir| dir.to_owned()).as_deref(), Some("/repo/file"));
    assert!(follow_symlink("/repo/file", |_| LinkRead::Target("next".into()), |dir| dir.to_owned()).is_none());
    let once = follow_symlink("/repo/link", |path| if path == "/repo/link" { LinkRead::Target("../real".into()) } else { LinkRead::NotLink }, |dir| dir.to_owned());
    assert_eq!(once.as_deref(), Some("/real"));
}
