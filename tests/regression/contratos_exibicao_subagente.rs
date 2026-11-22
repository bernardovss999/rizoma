// Cartão de subagente: resumo do grupo, contagem por estado, título, nome do modelo, prévia de 280 e detalhe limpo.
// Porte de packages/client-runtime/src/state/subagentDisplay.test.ts.
use crate::contratos::exibicao_subagente::*;
use StatusItem::*;

#[test]
fn previa_prefere_progresso_vivo_e_resultado_final() {
    assert_eq!(subagent_detail_preview(Running, Some("Found two\n  problems"), Some("Reading files")).as_deref(), Some("Reading files"));
    assert_eq!(subagent_detail_preview(Completed, Some("Found two\n  problems"), Some("Reading files")).as_deref(), Some("Found two problems"));
    assert_eq!(subagent_detail_preview(Failed, Some(" "), Some("Last progress")).as_deref(), Some("Last progress"));
    assert_eq!(subagent_detail_preview(Pending, None, None), None);
}

#[test]
fn previa_respeita_o_limite_de_280() {
    for n in [279, 280, 281] {
        let r = "x".repeat(n);
        let esperado = if n > 280 { "x".repeat(280) + "…" } else { r.clone() };
        assert_eq!(subagent_detail_preview(Completed, Some(&r), None), Some(esperado));
    }
    let progresso = format!("Reading files {}", "x".repeat(300));
    assert_eq!(subagent_detail_preview(Running, None, Some(&progresso)), Some(format!("Reading files {}…", "x".repeat(266))));
    assert_eq!(subagent_detail_preview(Completed, Some(&("x".repeat(280) + " \n\u{2028}")), None), Some("x".repeat(280)));
    assert_eq!(subagent_detail_preview(Completed, Some(&("x".repeat(279) + " \n y")), None), Some("x".repeat(279) + "…"));
    assert_eq!(subagent_detail_preview(Running, Some(" Done "), Some("\u{FEFF}\u{2029}")).as_deref(), Some("Done"));
    assert_eq!(subagent_detail_preview(Failed, Some(&("x".repeat(279) + "😀")), None), Some("x".repeat(279) + "…"));
}

#[test]
fn detalhe_do_cartao_sem_markdown() {
    for (d, e) in [
        ("![screenshot](screenshots/shot.png) Verified", "screenshot Verified"),
        ("[docs](https://en.wikipedia.org/wiki/T3_(protocol))", "docs"),
        ("[report](outputs/report%20(final).md)", "report"),
        ("- usa `cargo test`\n* e pronto", "usa cargo test e pronto"),
    ] {
        assert_eq!(subagent_card_detail(Some(d)).as_deref(), Some(e), "{d}");
    }
    assert_eq!(subagent_card_detail(Some("Child task ended with status failed")), None);
    assert_eq!(subagent_card_detail(Some("")), None);
}

#[test]
fn resumo_e_contagem() {
    let g = subagent_group_summary(&[Running, Completed]);
    assert_eq!(g, ResumoGrupo { rotulo: "Iniciou 2 subagentes".into(), ativo: true, falhou: false });
    let g = subagent_group_summary(&[Failed]);
    assert_eq!((g.rotulo.as_str(), g.ativo, g.falhou), ("Rodou 1 subagente", false, true));
    assert_eq!(summarize_subagent_statuses(&[Running, Waiting, Completed, Interrupted, Idle]), "2 trabalhando · 1 concluído · 1 parado · 1 ocioso");
    assert_eq!(summarize_subagent_statuses(&[]), "");
}

#[test]
fn titulo_e_modelo() {
    assert_eq!(format_subagent_display_title("Subagent: /root/agents/code_reviewer"), "Code Reviewer");
    assert_eq!(format_subagent_display_title("/root/explorar/"), "Explorar");
    assert_eq!(format_subagent_display_title("Revisar PR"), "Revisar PR");
    assert_eq!(format_model_slug_name("claude-opus-4-5"), "Claude Opus 4.5");
    assert_eq!(format_model_slug_name("anthropic/claude-sonnet-4-20250514"), "anthropic/Claude Sonnet 4 20250514");
    assert_eq!(format_model_slug_name("gpt-5-codex"), "GPT-5-Codex");
    assert_eq!(format_model_slug_name("gemini-2.5-pro"), "Gemini 2.5 Pro");
    assert_eq!(format_model_slug_name("llama3"), "llama3");
    let cat = [ModeloCatalogo { slug: "or/x".into(), nome: "OpenRouter: Kimi K2".into(), nome_curto: None, subprovedor: Some("OpenRouter".into()) }];
    let m = resolve_subagent_metadata(&EntradaMetadado { modelo: Some(" or/x "), catalogo: Some(&cat), ..Default::default() });
    assert_eq!(m.rotulo_modelo, "Kimi K2");
    let m = resolve_subagent_metadata(&EntradaMetadado {
        modelo: None,
        projeto_pai: Some("p1"),
        projeto_filho: Some(("p2", "Outro")),
        workspace_pai: Some("C:\\a"),
        worktree_filho: Some("C:\\wt\\feat"),
        branch_filho: Some("feat"),
        ..Default::default()
    });
    assert_eq!(m.rotulo_modelo, "Não informado");
    assert_eq!(m.workspace, vec![("Projeto".to_string(), "Outro".to_string()), ("Branch".to_string(), "feat".to_string())]);
}
