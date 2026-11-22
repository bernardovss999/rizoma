//! O passo de shell não mostrava `$`, o realce nem o painel "Sem saída" / "Saída anterior oculta".
use super::*;

#[test]
fn comando_ganha_cifrao_controle_visivel_e_painel_de_saida() {
    let visivel = comando_visivel("echo oi\u{1b}fim");
    assert!(visivel.contains('\u{241b}'), "{visivel}");
    assert_eq!(linguagem_do_comando("Get-Content README.md"), "powershell");
    assert_eq!(linguagem_do_comando("git status"), "shell");
    assert_eq!(painel_saida("", false, false).vazio, true);
    assert_eq!(SEM_SAIDA, "Sem saída");
    let (cauda, cortou) = cortar_saida(&"x".repeat(SAIDA_MAX + 10));
    assert!(cortou && cauda.chars().count() == SAIDA_MAX);
    assert_eq!(SAIDA_OCULTA, "Saída anterior oculta");
    let mut passos = Vec::new();
    registrar(&mut passos, "Comando", "git status", "", false);
    registrar(&mut passos, "", "", "ok\n", false);
    assert_eq!(passos.len(), 1);
    assert_eq!(passos[0].output, "ok\n");
    assert!(painel_saida(&passos[0].output, passos[0].truncated, false).truncada == false);
}

#[test]
fn saida_do_comando_chega_no_evento() {
    let codex = r#"{"type":"item.completed","item":{"type":"command_execution","command":"git status","aggregated_output":"clean\n","exit_code":0,"status":"completed"}}"#;
    match &crate::sessions::parse_codex_line(codex)[0] {
        crate::sessions::Event::Tool { name, output, .. } => {
            assert_eq!(name, "Comando");
            assert_eq!(output, "clean\n");
        }
        outro => panic!("{outro:?}"),
    }
    let opencode = r#"{"type":"tool_use","part":{"tool":"bash","state":{"status":"completed","input":{"command":"echo oi"},"output":"oi\n"}}}"#;
    match &crate::sessions::parse_opencode_line(opencode)[0] {
        crate::sessions::Event::Tool { name, output, .. } => {
            assert_eq!(name, "bash");
            assert_eq!(output, "oi\n");
        }
        outro => panic!("{outro:?}"),
    }
}

#[test]
fn evento_de_ferramenta_antigo_sem_saida_ainda_le() {
    let cru = r#"{"Tool":{"name":"Comando","detail":"git status"}}"#;
    let evento: crate::sessions::Event = serde_json::from_str(cru).unwrap();
    match evento {
        crate::sessions::Event::Tool { name, detail, output, truncated } => {
            assert_eq!((name.as_str(), detail.as_str(), output.as_str(), truncated), ("Comando", "git status", "", false));
        }
        outro => panic!("variante errada: {outro:?}"),
    }
}
