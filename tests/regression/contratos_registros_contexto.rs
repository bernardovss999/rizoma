// Rótulos e cortes dos registros de contexto do compositor: revisão, resumo de PR com o termo do host, anotação, resposta e corte no limite do fio (porte de composerContextRecords.test.ts do T3).
use crate::contratos::registros_contexto::*;

fn selecao(secao: &str) -> ComentarioRevisao {
    ComentarioRevisao {
        section_id: secao.into(),
        section_title: "Review".into(),
        file_path: "apps/web/src/page.tsx".into(),
        range_label: "+12 to +18".into(),
        ..Default::default()
    }
}

fn resumo(url: &str, rascunho: bool) -> ComentarioRevisao {
    ComentarioRevisao {
        section_id: "pull-request:7".into(),
        section_title: "PR #7".into(),
        file_path: "PR #7".into(),
        range_label: "Title".into(),
        diff: String::new(),
        pull_request: Some(PrDoContexto { number: 7, url: url.into(), state: "open".into(), is_draft: rascunho }),
    }
}

#[test]
fn nomeia_o_pr_de_onde_a_selecao_veio() {
    assert_eq!(review_comment_context_label(&selecao("pull-request:42"), None), "#42 page.tsx L12 to L18");
    assert_eq!(review_comment_context_label(&selecao("turn-diff"), None), "page.tsx L12 to L18");
    assert_eq!(review_comment_context_label(&selecao("turn-diff"), Some(true)), "page.tsx L12 a L18");
    let mut antes = selecao("turn-diff");
    antes.range_label = "-3".into();
    assert_eq!(review_comment_context_label(&antes, None), "page.tsx L3 (before)");
    assert_eq!(review_comment_context_label(&antes, Some(true)), "page.tsx L3 (antes)");
    let mut misto = selecao("turn-diff");
    misto.range_label = "+3 to -4".into();
    assert_eq!(review_comment_context_label(&misto, None), "page.tsx +3 to -4", "sinais diferentes não são faixa");
    let mut win = selecao("x");
    win.file_path = "C:\\repo\\a.rs".into();
    assert_eq!(review_comment_context_label(&win, None), "a.rs L12 to L18");
}

#[test]
fn resumo_do_pr_vira_o_numero() {
    assert_eq!(review_comment_context_label(&resumo("https://github.com/acme/app/pull/7", false), None), "#7");
    let legado = ComentarioRevisao { pull_request: None, ..resumo("", false) };
    assert!(is_pull_request_summary_context(&legado));
    assert_eq!(review_comment_context_label(&legado, None), "#7");
    let com_diff = ComentarioRevisao { diff: "@@".into(), ..legado };
    assert!(!is_pull_request_summary_context(&com_diff));
}

#[test]
fn nomeia_o_pedido_como_o_host_nomeia() {
    assert_eq!(pull_request_context_kind_label(&resumo("https://github.com/acme/app/pull/7", false), false), "Open pull request");
    assert_eq!(pull_request_context_kind_label(&resumo("https://gitlab.com/acme/app/-/merge_requests/7", true), false), "Draft merge request");
    assert_eq!(pull_request_context_kind_label(&resumo("https://gitlab.com/acme/app/-/merge_requests/7", true), true), "Merge request em rascunho");
    let mut mesclado = resumo("https://github.com/acme/app/pull/7", false);
    mesclado.pull_request.as_mut().unwrap().state = "merged".into();
    assert_eq!(pull_request_context_kind_label(&mesclado, false), "Merged pull request");
    assert_eq!(pull_request_context_kind_label(&mesclado, true), "Pull request mesclado");
    assert_eq!(pull_request_context_kind_label(&selecao("x"), false), "Pull request");
    assert_eq!(pull_request_context_display_state(&selecao("x")), None);
    assert_eq!(change_request_term_kind("change request"), "cr");
}

#[test]
fn encurta_o_comentario_da_anotacao_sem_partir_emoji() {
    let c = format!("{}😀 and make the button bigger", "a".repeat(46));
    assert_eq!(preview_annotation_context_label(&c, None, false), format!("{}…", "a".repeat(46)));
    assert_eq!(preview_annotation_context_label("  move   it  ", None, false), "move it");
    assert_eq!(preview_annotation_context_label("  ", Some(" Página "), false), "Página");
    assert_eq!(preview_annotation_context_label("", None, false), "Preview annotation");
    assert_eq!(preview_annotation_context_label("", None, true), "Anotação da prévia");
}

#[test]
fn encurta_o_rotulo_da_resposta_sem_partir_emoji() {
    let t = format!("{}😀 trailing", "a".repeat(63));
    assert_eq!(response_context_label(&t), "a".repeat(63));
    assert_eq!(response_context_label("curta"), "curta");
}

#[test]
fn corta_selecoes_grandes_no_limite_do_fio() {
    let grande = "x".repeat(COMPOSER_CONTEXT_REVIEW_TEXT_MAX_CHARS + 10);
    let cortado = clamp_context_text(&grande, COMPOSER_CONTEXT_REVIEW_TEXT_MAX_CHARS);
    assert_eq!(cortado.encode_utf16().count(), COMPOSER_CONTEXT_REVIEW_TEXT_MAX_CHARS);
    assert!(cortado.ends_with("\n… truncated …"));
    assert_eq!(clamp_context_text("pequeno", 10), "pequeno");
    // Nunca termina num substituto alto sozinho.
    let marca = "\n… truncated …".encode_utf16().count();
    let s = format!("{}😀{}", "a".repeat(5), "b".repeat(30));
    let c = clamp_context_text(&s, 6 + marca);
    assert_eq!(c, format!("{}\n… truncated …", "a".repeat(5)));
}

#[test]
fn textos_da_tela_para_secao_faixa_e_alvo_da_anotacao() {
    assert_eq!(review_comment_section_text("File comment"), "Comentário de arquivo");
    assert_eq!(review_comment_section_text("Review guide"), "Guia de revisão");
    assert_eq!(review_comment_section_text("PR #12 review"), "Revisão do PR #12");
    assert_eq!(review_comment_section_text("Outra"), "Outra");
    assert_eq!(review_comment_range_text("+12 to +15"), "+12 a +15");
    assert_eq!(review_comment_range_text("L3 to L9"), "L3 a L9");
    assert_eq!(review_comment_range_text("Title"), "Title");
    let a = AlvoAnotacao { target_summary: "3 selected elements".into(), element_ids: Some(1), region_count: Some(1), stroke_count: Some(2) };
    assert_eq!(preview_annotation_target_text(&a), "3 elementos selecionados, 1 região marcada, 2 desenhos");
    let b = AlvoAnotacao { target_summary: "Header".into(), element_ids: Some(1), ..Default::default() };
    assert_eq!(preview_annotation_target_text(&b), "1 elemento selecionado");
    let c = AlvoAnotacao { target_summary: "Old summary".into(), ..Default::default() };
    assert_eq!(preview_annotation_target_text(&c), "Old summary");
}
