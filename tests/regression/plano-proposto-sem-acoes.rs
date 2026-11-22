//! O plano proposto não tinha título, prévia, arquivo, cópia nem o pedido de implementar.
use super::*;

#[test]
fn plano_do_claude_nao_encolhe_em_duzentos_caracteres() {
    let longo = "Migrar a atividade.\n".repeat(40);
    let linha = serde_json::json!({
        "type": "assistant",
        "message": { "content": [{ "type": "tool_use", "name": "ExitPlanMode", "input": { "plan": longo } }] }
    }).to_string();
    let eventos = crate::sessions::parse_claude_line(&linha);
    match &eventos[0] {
        crate::sessions::Event::Tool { name, output, .. } => {
            assert!(eh_plano(name), "{name}");
            assert!(output.len() > 200, "{}", output.len());
            assert!(output.contains("Migrar a atividade"));
        }
        outro => panic!("{outro:?}"),
    }
}

#[test]
fn plano_tem_titulo_previa_arquivo_e_pedido_de_implementar() {
    let md = "# Migrar a atividade\n\n## Summary\n\ncurto\n\n## Passos\n\n1. Um\n";
    assert_eq!(titulo_plano(md), "Migrar a atividade");
    assert!(eh_plano("proposed_plan"));
    assert!(eh_plano("ExitPlanMode"));
    assert!(!eh_plano("Bash"));
    let longo = format!("# Plano\n\n{}", "linha do plano\n".repeat(30));
    assert!(pode_recolher(&longo));
    let previa = previa_recolhida(&longo, 10);
    assert!(previa.ends_with("..."), "{previa}");
    assert_eq!(nome_do_arquivo(md), "migrar-a-atividade.md");
    let pedido = prompt_implementar(md);
    assert!(pedido.starts_with(PROMPT_IMPLEMENTAR));
    assert_eq!(caminho_relativo_seguro("docs/plano.md").as_deref(), Some("docs/plano.md"));
    assert!(caminho_relativo_seguro("../segredo.md").is_none());
    assert!(markdown_para_gravar("a").ends_with('\n'));
}
