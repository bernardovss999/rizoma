// AltGr não vira Ctrl+Alt, o handoff recusa continuação enorme e o scope sobe o OOM score.
use crate::contratos::atalho_evento::{matches_shortcut, shortcut_key_from_event, Shortcut, ShortcutEvent};
use crate::contratos::escopo_agente::{agent_scope_command, agent_scope_launcher_script, AGENT_OOM_SCORE_ADJ};
use crate::contratos::worktree_mcp::{decode_failure_code, decode_handoff_input};

fn event(key: &str, code: Option<&str>, alt_graph: bool, ctrl: bool, meta: bool) -> ShortcutEvent {
    ShortcutEvent { key: key.into(), code: code.map(str::to_owned), meta, ctrl, shift: false, alt: false, alt_graph }
}

fn shortcut(key: &str, mod_key: bool) -> Shortcut {
    Shortcut { key: key.into(), meta: false, ctrl: false, shift: false, alt: false, mod_key }
}

#[test]
fn altgr_mod_e_mais() {
    let plus = event("+", Some("BracketRight"), false, false, false);
    assert_eq!(shortcut_key_from_event(&plus), "+");
    assert!(!matches_shortcut(&event("+", Some("BracketRight"), true, true, false), &shortcut("+", false), "Win32"));
    assert!(matches_shortcut(&event("k", Some("KeyK"), false, true, false), &shortcut("k", true), "Win32"));
    assert!(!matches_shortcut(&event("k", Some("KeyK"), false, true, false), &shortcut("k", true), "MacIntel"));
    assert!(matches_shortcut(&event("k", Some("KeyK"), false, false, true), &shortcut("k", true), "MacIntel"));
    assert_eq!(shortcut_key_from_event(&event("Esc", None, false, false, false)), "escape");
}

#[test]
fn scope_e_handoff() {
    let launch = agent_scope_command("/bin/echo", &["a b".into()], None);
    assert_eq!(launch.command, "/bin/sh");
    assert!(launch.args[1].contains(&AGENT_OOM_SCORE_ADJ.to_string()));
    assert_eq!(launch.args[3], "/bin/echo");
    assert_eq!(launch.args[4], "a b");
    let script = agent_scope_launcher_script(&launch);
    assert!(script.starts_with("#!/bin/sh\nexec "));
    assert!(script.contains("'a b'"));
    let handoff = decode_handoff_input(&serde_json::json!({"branch":" feature ","startFromOrigin":true})).unwrap();
    assert_eq!(handoff.branch, "feature");
    assert_eq!(handoff.start_from_origin, Some(true));
    let mut huge = serde_json::json!({"branch":"feature","continuationPrompt":""});
    huge["continuationPrompt"] = serde_json::Value::String("x".repeat(120_001));
    assert!(decode_handoff_input(&huge).is_none());
    assert_eq!(decode_failure_code(&serde_json::json!({"code":"already_in_worktree","message":"no"})).as_deref(), Some("already_in_worktree"));
    assert!(decode_failure_code(&serde_json::json!({"code":"user_input","message":"no"})).is_none());
}
