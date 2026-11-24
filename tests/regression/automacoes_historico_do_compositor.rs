// Porta de `composerPromptHistory.test.ts` do T3: a seta para cima lembra só o que a pessoa digitou (automações,
// agentes e o próprio app ficam de fora) e limpa o que foi colado no envio.
use crate::automacoes::historico::{Posicao, entradas, lembravel, passo};
use crate::contratos::mensagem_usuario::MensagemUsuario;

fn msg(id: &str, role: &str, text: &str) -> MensagemUsuario {
    MensagemUsuario { id: Some(id.into()), role: role.into(), text: text.into(), ..Default::default() }
}

fn base() -> Vec<crate::automacoes::historico::Entrada> {
    entradas(&[msg("m1", "user", "first"), msg("a1", "assistant", "reply"), msg("m2", "user", "second"), msg("m3", "user", "third")])
}

fn pos(id: &str, texto: &str) -> Posicao {
    Posicao { entry_id: id.into(), recalled: texto.into() }
}

#[test]
fn anotacao_com_abertura_literal_no_comentario_sai() {
    for comentario in ["Render <preview_annotation>", "Render\n<preview_annotation>\nhere", "Render &lt;preview_annotation&gt;"] {
        assert_eq!(lembravel(&format!("Prompt\n<preview_annotation>\nComment: {comentario}\n</preview_annotation>")), "Prompt", "{comentario}");
    }
    let malformada = "Prompt\n<preview_annotation>\nouter literal\n<preview_annotation>\ninner\n</preview_annotation>";
    assert_eq!(lembravel(malformada), malformada);
}

#[test]
fn blocos_de_contexto_e_ultrathink_saem() {
    assert_eq!(lembravel("email@build:7\n<terminal_context>\n- Build line 7:\n  output\n</terminal_context>"), "email@build:7");
    let enviado = "Ultrathink:\nInvestigate this\n\n<terminal_context>\n- Terminal 1 lines 12-13:\n  12 | git status\n  13 | On branch main\n</terminal_context>\n\n<element_context>\n- <button>:\n  url: https://example.com\n</element_context>";
    assert_eq!(lembravel(enviado), "Investigate this");
    for (digitado, esperado) in [
        ("Look at @terminal-1:4 please", "Look at please"),
        ("@terminal-1:4 typed twice: @terminal-1:4\n    indented  code", "typed twice: @terminal-1:4\n    indented  code"),
        ("see @terminal-1:40 and @terminal-1:4-12 then @terminal-1:4", "see @terminal-1:40 and @terminal-1:4-12 then"),
    ] {
        let enviado = format!("{digitado}\n\n<terminal_context>\n- Terminal 1 line 4:\n  4 | ls\n</terminal_context>");
        assert_eq!(lembravel(&enviado), esperado, "{digitado}");
    }
}

#[test]
fn comentarios_de_revisao_so_no_fim_e_referencias_de_contexto() {
    let bloco = "<review_comment filePath=\"src/app.ts\">Keep this configurable.</review_comment>";
    assert_eq!(lembravel(&format!("Please update this.\n\n{bloco}")), "Please update this.");
    let meio = format!("Before\n\n{bloco}\n\nAfter");
    assert_eq!(lembravel(&meio), meio);
    assert_eq!(lembravel(&format!("{meio}\n\n{bloco}")), meio);
    let enviado = "Look at [Terminal](t3-context://v1/terminal/term-1) please\n    indented  code\n![image](t3-context://v1/image/img-1)";
    assert_eq!(lembravel(enviado), "Look at please\n    indented  code");
    assert_eq!(lembravel("![image](t3-context://v1/image/img-1)"), "");
    // Os anexos que o Rizoma mostra no fim da mensagem também saem.
    assert_eq!(lembravel("Revise\n\n[Contexto: Nota — acervo]\n\n[Imagem: a.png]"), "Revise");
}

#[test]
fn repeticoes_seguidas_ficam_no_id_mais_novo() {
    let e = entradas(&[msg("m1", "user", "same"), msg("m2", "user", "same"), msg("m3", "user", "other"), msg("m4", "user", "same")]);
    assert_eq!(e.iter().map(|x| (x.id.as_str(), x.prompt.as_str())).collect::<Vec<_>>(), [("m2", "same"), ("m3", "other"), ("m4", "same")]);
}

// "skips messages sent by automations, agents, and T3 Code".
#[test]
fn pula_mensagens_de_automacao_agente_e_do_app() {
    let mut agendada = msg("m2", "user", "scheduled");
    agendada.scheduled_task_id = Some("task".into());
    let mut do_agente = msg("m3", "user", "from agent");
    do_agente.created_by = Some("agent".into());
    do_agente.creation_source = Some("mcp".into());
    let mut do_app = msg("m4", "user", "from server");
    do_app.created_by = Some("agent".into());
    do_app.creation_source = Some("server".into());
    let e = entradas(&[msg("m1", "user", "typed"), agendada, msg("scheduled-task-message:task:1:scheduled", "user", "[Triggered by schedule task: Daily]\n\nlegacy scheduled"), do_agente, do_app]);
    assert_eq!(e.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["m1"]);
}

#[test]
fn anda_para_tras_a_partir_da_mais_nova() {
    let e = base();
    let primeiro = passo(true, &e, None, "").unwrap();
    assert_eq!((primeiro.posicao.clone(), primeiro.prompt.as_str()), (Some(pos("m3", "third")), "third"));
    assert_eq!(passo(true, &e, primeiro.posicao.as_ref(), "third").unwrap().prompt, "second");
}

#[test]
fn anda_para_frente_e_esvazia_depois_da_mais_nova() {
    let e = base();
    let nova = passo(false, &e, Some(&pos("m2", "second")), "second").unwrap();
    assert_eq!(nova.prompt, "third");
    let fim = passo(false, &e, nova.posicao.as_ref(), "third").unwrap();
    assert_eq!((fim.posicao, fim.prompt.as_str()), (None, ""));
}

#[test]
fn texto_lembrado_editado_vira_rascunho_novo() {
    let e = base();
    let p = pos("m3", "third");
    assert!(passo(true, &e, Some(&p), "third edited").is_none());
    assert!(passo(false, &e, Some(&p), "third edited").is_none());
    assert_eq!(passo(true, &e, Some(&p), "").unwrap().posicao, Some(pos("m3", "third")));
}

#[test]
fn segue_a_entrada_pelo_id_e_cai_no_texto_quando_o_id_some() {
    let cresceu = entradas(&[msg("m0", "user", "zeroth"), msg("m1", "user", "A"), msg("m2", "user", "B"), msg("m3", "user", "A")]);
    assert_eq!(passo(true, &cresceu, Some(&pos("m1", "A")), "A").unwrap().prompt, "zeroth");
    assert!(passo(false, &cresceu, Some(&pos("gone", "not sent")), "not sent").is_none());
    let juntou = entradas(&[msg("m1", "user", "first"), msg("m3", "user", "A")]);
    assert_eq!(passo(true, &juntou, Some(&pos("m2", "A")), "A").unwrap().prompt, "first");
}

// "keeps thread … mentions with the records the draft needs": as menções anexadas voltam ao rascunho.
#[test]
fn mencoes_de_conversa_voltam_com_a_lembranca() {
    let enviado = "Veja isto\n\n[Contexto: Fatura errada — conversa:t9]\n\n[Imagem: a.png]";
    assert_eq!(lembravel(enviado), "Veja isto");
    assert_eq!(crate::automacoes::historico::mencoes_de_conversa(enviado), [("Fatura errada".to_owned(), "conversa:t9".to_owned())]);
}
