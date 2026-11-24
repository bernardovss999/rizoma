// Referências t3-context do compositor e apresentação da mensagem do usuário (porte do userMessage.test.ts e parte do composerContextReferences.test.ts).
use crate::contratos::mensagem_usuario::*;

fn eu(t: &str) -> MensagemUsuario {
    MensagemUsuario { role: "user".into(), text: t.into(), ..Default::default() }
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

