// O shell do OpenCode marca a ferramenta como concluída mesmo com exit diferente de zero.
#[test]
fn shell_do_opencode_com_exit_1_vira_falha_de_ferramenta() {
    let linha = r#"{"type":"tool_use","part":{"tool":"bash","state":{"status":"completed","input":{"command":"false"},"metadata":{"exit":1}}}}"#;
    let eventos = crate::sessions::parse_opencode_line(linha);
    assert!(eventos.iter().any(|e| matches!(e, crate::sessions::Event::ToolFailure)), "{eventos:?}");
    assert!(eventos.iter().any(|e| matches!(e, crate::sessions::Event::Tool { name, .. } if name == "bash")));
}
