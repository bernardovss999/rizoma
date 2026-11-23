// String.truncate, Struct.deepMerge, contagem do diff, TTL do snapshot, rótulos de terminal e respostas a perguntas
// (portes do String.test.ts, terminalLabels.test.ts e userInput.test.ts do T3).
use crate::contratos::utilitarios_pequenos::*;
use serde_json::json;

#[test]
fn truncate_por_ponto_de_codigo_e_merge_profundo() {
    assert_eq!(truncate("👍👍👍", 5), "👍👍👍");
    assert_eq!(truncate("👍👍👍👍", 3), "👍👍👍...");
    assert_eq!(truncate("  hello  ", 5), "hello");
    assert_eq!(
        deep_merge(&json!({"a": {"x": 1, "y": 2}, "b": [1, 2], "c": 1}), &json!({"a": {"y": 3}, "b": [9], "d": true})),
        json!({"a": {"x": 1, "y": 3}, "b": [9], "c": 1, "d": true})
    );
    assert_eq!(deep_merge(&json!(1), &json!({"a": 1})), json!({"a": 1}));
    assert_eq!(format_diff_count(1234567), "1.234.567");
    assert_eq!(format_diff_count(-12), "-12");
    assert!(!snapshot_expirado(0, 299_999));
    assert!(snapshot_expirado(0, 300_000));
}

#[test]
fn rotulos_e_proximo_id_de_terminal() {
    assert_eq!(next_terminal_id(&["default", "term-2", "term-3"], None), "term-1");
    assert_eq!(next_terminal_id(&["term-1", "term-2", "term-3"], None), "term-4");
    assert_eq!(next_terminal_id(&["term-1", "term-3"], None), "term-2");
    let first = next_terminal_id(&[], Some("783c91cc-a413-47c7-8312-c2a5a1f05e40"));
    let second = next_terminal_id(&[&first], Some("102315fc-ceef-45c4-b978-c4d4947d3c26"));
    assert_ne!(first, second);
    assert_eq!(get_terminal_label(&second), "Terminal 2");
    assert_eq!(next_terminal_id(&[&first, &second], None), "term-3");
    assert_eq!(get_terminal_label("Terminal-7"), "Terminal 7");
    assert_eq!(get_terminal_label("term-7-xyz"), "term-7-xyz");
    let jp = |n: &str| format!("ターミナル {n}");
    assert_eq!(resolve_terminal_session_label("term-2", Some(("Terminal 2", false)), jp), "ターミナル 2");
    assert_eq!(resolve_terminal_session_label("term-2", Some((" ", false)), jp), "ターミナル 2");
    assert_eq!(resolve_terminal_session_label("term-2", Some(("sleep", true)), jp), "sleep");
    assert_eq!(resolve_terminal_session_label("term-2", Some(("Terminal 2", true)), jp), "Terminal 2");
}

#[test]
fn resposta_de_pergunta_sem_envelope_de_contexto() {
    let resposta = [
        "See my note: [Review comment: notes.md L2; ref=review-comment_c1]",
        "",
        "<t3_context version=\"1\">",
        "<context kind=\"review-comment\" id=\"review-comment_c1\">",
        "file: notes.md",
        "comment:",
        "  Rename this",
        "</context>",
        "</t3_context>",
    ]
    .join("\n");
    assert_eq!(get_question_answer_text(&json!(resposta)), "See my note: [Review comment: notes.md L2]");
    let mut r = RespostaPergunta::default();
    r.answers.insert("q1".into(), json!(resposta));
    r.question_text_by_id.insert("q1".into(), "What  should\nchange?".into());
    let p = get_question_answer_preview(&r);
    assert!(p.contains("See my note:") && !p.contains("<t3_context"), "{p}");
    assert_eq!(get_question_text_preview(&r), "What should change?");
    assert!(has_question_answer(&r));
    let xml = "Use this XML literally: <t3_context version=\"1\"><context kind=\"review-comment\" id=\"example\">keep me</context></t3_context>";
    assert_eq!(get_question_answer_text(&json!(xml)), xml);
    let mut so_anexo = RespostaPergunta::default();
    so_anexo.answers.insert("q".into(), json!({"answers": ["", ""]}));
    so_anexo.attachments_by_question_id.insert("q".into(), vec!["a.png".into(), "b.png".into()]);
    assert_eq!(get_question_answer_preview(&so_anexo), "a.png, b.png");
    assert!(has_question_answer(&so_anexo));
}
