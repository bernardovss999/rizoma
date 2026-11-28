use super::*;

// A conversa do Claude Code guardou um modelo do Codex e deixou de responder.
#[test]
fn claude_usa_o_padrao_quando_a_conversa_guardou_um_gpt() {
    let mut req = Request::new(Provider::ClaudeCode, PathBuf::from("claude"), "teste",
        std::env::current_dir().unwrap());
    req.model = Some("gpt-6.2-sol".into());
    assert!(!build_args(&req).iter().any(|arg| arg == "--model"));

    req.model = Some("claude-sonnet-5-5".into());
    assert!(build_args(&req).iter().any(|arg| arg == "claude-sonnet-5-5"));
}
