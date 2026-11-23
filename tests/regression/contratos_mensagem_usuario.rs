// Referências t3-context do compositor e apresentação da mensagem do usuário (porte do userMessage.test.ts e parte do composerContextReferences.test.ts).
use crate::contratos::mensagem_usuario::*;

fn eu(t: &str) -> MensagemUsuario {
    MensagemUsuario { role: "user".into(), text: t.into(), ..Default::default() }
}

#[test]
fn agrupa_so_mensagens_proprias_vizinhas() {
    let own = eu("hello");
    let g = resolve_user_message_grouping(Some(&own), Some(&own), Some(&own));
    assert_eq!(g, AgrupamentoMensagem { grouped_with_previous: true, grouped_with_next: true, continues_steer: false });
    let g = resolve_user_message_grouping(Some(&own), None, Some(&own));
    assert!(!g.grouped_with_previous && g.grouped_with_next);
    let nada = AgrupamentoMensagem { grouped_with_previous: false, grouped_with_next: false, continues_steer: false };
    let fronteiras = [
        None,
        Some(MensagemUsuario { role: "assistant".into(), ..own.clone() }),
        Some(MensagemUsuario { created_by: Some("agent".into()), ..own.clone() }),
        Some(MensagemUsuario { created_by: Some("agent".into()), creation_source: Some("server".into()), ..own.clone() }),
        Some(MensagemUsuario { scheduled_task_id: Some("task".into()), ..own.clone() }),
        Some(MensagemUsuario { guest: Some(("Sam".into(), "hi".into())), ..own.clone() }),
    ];
    for b in &fronteiras {
        assert_eq!(resolve_user_message_grouping(Some(&own), b.as_ref(), b.as_ref()), nada);
        assert_eq!(resolve_user_message_grouping(b.as_ref(), Some(&own), Some(&own)), nada);
    }
    for intent in ["steer", "promoted_queued_to_steer"] {
        let steer = MensagemUsuario { input_intent: Some(intent.into()), ..own.clone() };
        let ant1 = MensagemUsuario { input_intent: Some("steer".into()), ..own.clone() };
        let ant2 = MensagemUsuario { input_intent: Some("promoted_queued_to_steer".into()), ..own.clone() };
        assert!(resolve_user_message_grouping(Some(&steer), Some(&ant1), None).continues_steer);
        assert!(resolve_user_message_grouping(Some(&steer), Some(&ant2), None).continues_steer);
        assert!(!resolve_user_message_grouping(Some(&steer), Some(&own), None).continues_steer);
        assert!(!resolve_user_message_grouping(Some(&own), Some(&steer), None).continues_steer);
    }
}

#[test]
fn quem_escreveu_a_mensagem() {
    let legado = "[Triggered by schedule task: Daily audit]\n\nCheck for crashes.\n";
    for m in [
        MensagemUsuario { created_by: Some("user".into()), ..eu(legado) },
        eu(legado),
        MensagemUsuario { role: "assistant".into(), created_by: Some("agent".into()), ..eu(legado) },
    ] {
        assert_eq!(resolve_user_message_presentation(&m), ApresentacaoMensagem { text: legado.into(), attribution: None, scheduled_task_id: None, guest_name: None });
    }
    for t in [ATTACHMENT_ONLY_BOOTSTRAP_PROMPT.to_owned(), format!("Ultrathink:\n{ATTACHMENT_ONLY_BOOTSTRAP_PROMPT}")] {
        assert_eq!(resolve_user_message_presentation(&eu(&t)).text, "");
    }
    let convidado = MensagemUsuario { created_by: Some("user".into()), guest: Some(("Sam".into(), "Why?".into())), ..eu("Message from guest Sam, sent by the owner:\n\nWhy?") };
    assert_eq!(
        resolve_user_message_presentation(&convidado),
        ApresentacaoMensagem { text: "Why?".into(), attribution: Some(Atribuicao::Guest), scheduled_task_id: None, guest_name: Some("Sam".into()) }
    );
    let srv = MensagemUsuario { created_by: Some("agent".into()), creation_source: Some("server".into()), ..eu("Note: the T3 server restarted.") };
    assert_eq!(resolve_user_message_presentation(&srv).attribution, Some(Atribuicao::T3code));
    for fonte in ["mcp", "provider"] {
        let m = MensagemUsuario { created_by: Some("agent".into()), creation_source: Some(fonte.into()), ..eu("x") };
        assert_eq!(resolve_user_message_presentation(&m).attribution, Some(Atribuicao::Agent));
    }
    for gatilho in ["scheduled", "manual"] {
        let m = MensagemUsuario { id: Some(format!("scheduled-task-message:task:daily-audit:1788661140000:{gatilho}")), created_by: Some("user".into()), ..eu(legado) };
        assert_eq!(
            resolve_user_message_presentation(&m),
            ApresentacaoMensagem { text: "Check for crashes.\n".into(), attribution: Some(Atribuicao::Automation), scheduled_task_id: Some("task:daily-audit".into()), guest_name: None }
        );
    }
}

fn anexo(id: &str, tipo: &str, name: &str, mime: &str) -> AnexoMensagem {
    AnexoMensagem { id: id.into(), tipo: tipo.into(), name: name.into(), mime_type: mime.into() }
}

#[test]
fn cartoes_de_arquivo_e_referencias_de_contexto() {
    let pdf = anexo("a1", "file", "spec.pdf", "application/pdf");
    let ref_pdf = format_composer_context_reference("file", "file_a1", "spec.pdf");
    assert_eq!(ref_pdf, "[spec.pdf](t3-context://v1/file/file_a1)");
    let reg = vec![("file_a1".to_owned(), "a1".to_owned())];
    assert_eq!(resolve_user_message_file_cards("", std::slice::from_ref(&pdf), &reg).map(|v| v.len()), Some(1));
    assert_eq!(resolve_user_message_file_cards(&format!(" {ref_pdf} "), std::slice::from_ref(&pdf), &reg).map(|v| v.len()), Some(1));
    assert!(resolve_user_message_file_cards(&format!("veja {ref_pdf}"), std::slice::from_ref(&pdf), &reg).is_none());
    assert!(resolve_user_message_file_cards(&ref_pdf, std::slice::from_ref(&pdf), &[]).is_none());
    let img = anexo("i", "file", "a.png", "image/png");
    assert!(resolve_user_message_file_cards("", &[pdf.clone(), img], &reg).is_none());
    assert!(resolve_user_message_file_cards("", &[], &reg).is_none());
    // referências
    let t = "a ![shot.png](t3-context://v1/image/img_1) b [x](t3-context://v1/Bad/x) c [](t3-context://v1/file/f1)";
    let r = collect_composer_context_references(t);
    assert_eq!(r.len(), 2);
    assert!(r[0].image && r[0].kind == "image" && r[0].label == "shot.png");
    assert_eq!(r[1].label, "file");
    assert_eq!(replace_composer_context_references(t, |o| format!("<{}>", o.context_id)), "a <img_1> b [x](t3-context://v1/Bad/x) c <f1>");
    assert!(is_image_references_only(" ![a](t3-context://v1/image/i1)\n![b](t3-context://v1/image/i2) "));
    assert!(!is_image_references_only("![a](t3-context://v1/image/i1) texto"));
    assert_eq!(sanitize_composer_context_label(" [a]\\b\n c ", "file"), "a b c");
    assert_eq!(sanitize_composer_context_label(&"é".repeat(300), "file").chars().count(), 200);
    assert_eq!(to_composer_context_id("ok_id-1"), "ok_id-1");
    let id = to_composer_context_id("src/main file.rs");
    assert!(id.starts_with("src-main-file-rs-") && id.len() == "src-main-file-rs-".len() + 16, "{id}");
    assert_ne!(to_composer_context_id("a b"), to_composer_context_id("a/b"));
    assert_eq!(parse_composer_context_href("t3-context://v1/file/x/y"), None);
    assert_eq!(restore_attachment_only_bootstrap_prompt("  ", true), ATTACHMENT_ONLY_BOOTSTRAP_PROMPT);
    assert_eq!(restore_attachment_only_bootstrap_prompt("ultrathink: ", true), format!("Ultrathink:\n{ATTACHMENT_ONLY_BOOTSTRAP_PROMPT}"));
    assert_eq!(restore_attachment_only_bootstrap_prompt("oi", true), "oi");
    assert_eq!(restore_attachment_only_bootstrap_prompt("", false), "");
}
