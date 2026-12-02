// v0.2.7: "Várias IAs" era uma conversa por agente e elas não se viam. Agora é um chat só: a resposta de uma IA é entregue
// à próxima, em sequência, com limite de passagens; Parar encerra a cadeia; participantes e autores sobrevivem ao reinício.
use super::*;
use crate::threads::{Message, Role};

const A: &str = "Claude Code";
const B: &str = "Codex CLI";

fn msg(role: Role, author: &str, text: &str, ok: Option<bool>) -> Message {
    Message { role, author: author.into(), text: text.into(), ok, ..Default::default() }
}

/// Chat de duas IAs em que `A` acabou de responder `resposta` ao pedido da pessoa.
fn chat(resposta: &str) -> Harness<'static, Desktop> {
    app(|app| {
        app.harnesses = vec![cli_falso(A), cli_falso(B)];
        let mut t = conversa_cli("t-varias", &std::env::temp_dir());
        t.access = "read".into();
        t.mode = "talk".into();
        t.participants = vec![A.into(), B.into()];
        t.session = Some("sessao-a".into());
        t.messages = vec![msg(Role::User, "", "faça X", Some(true)), msg(Role::Agent, A, resposta, Some(true))];
        app.threads.push(t);
        app.t3.cadeias.insert("t-varias".into(), crate::t3::varias_ias::Cadeia::nova("faça X".into(), Vec::new()));
    })
}

#[test]
fn a_resposta_de_uma_ia_vai_para_a_outra_no_mesmo_chat() {
    let mut h = chat("Feito: criei a função.");
    let ctx = h.ctx.clone();
    h.state_mut().avancar_cadeia(&ctx, "t-varias", true);
    let t = &h.state().threads[0];
    assert_eq!(h.state().threads.len(), 1, "nenhuma conversa nova");
    assert_eq!(t.messages.iter().filter(|m| m.role == Role::User).count(), 1, "a passagem não vira fala da pessoa");
    let ultima = t.messages.last().unwrap();
    assert_eq!((ultima.role, ultima.author.as_str()), (Role::Agent, B), "o turno seguinte é da outra IA");
    assert_eq!(t.target.label(), B);
    assert_eq!(t.sessions.get(A).map(String::as_str), Some("sessao-a"), "a sessão da primeira IA fica guardada");
    assert!(t.session.is_none(), "a segunda IA começa a sessão dela");
    let cadeia = &h.state().t3.cadeias["t-varias"];
    assert_eq!(cadeia.restantes, crate::t3::varias_ias::MAX_PASSAGENS - 1);
}

#[test]
fn sem_acrescimo_some_da_conversa_e_encerra_com_uma_linha() {
    let mut h = chat("ok");
    let ctx = h.ctx.clone();
    {
        let app = h.state_mut();
        app.threads[0].messages.push(msg(Role::Agent, B, "[sem acréscimo]", Some(true)));
        app.threads[0].target = Target::Cli { label: B.into() };
        let c = app.t3.cadeias.get_mut("t-varias").unwrap();
        c.em_passagem = true;
        c.restantes = 3;
        app.avancar_cadeia(&ctx, "t-varias", true);
    }
    let t = &h.state().threads[0];
    assert!(!t.messages.iter().any(|m| m.text.contains("sem acréscimo") && m.role == Role::Agent), "o aviso não aparece como fala");
    assert_eq!(t.messages.last().map(|m| (m.role, m.text.as_str())), Some((Role::Note, "As IAs terminaram.")));
    assert!(!h.state().t3.cadeias.contains_key("t-varias"), "a cadeia acabou");
}

#[test]
fn limite_de_passagens_e_avisado_na_conversa() {
    let mut h = chat("mais uma ideia");
    let ctx = h.ctx.clone();
    h.state_mut().t3.cadeias.get_mut("t-varias").unwrap().restantes = 0;
    h.state_mut().avancar_cadeia(&ctx, "t-varias", true);
    let t = &h.state().threads[0];
    assert_eq!(t.messages.last().map(|m| m.text.as_str()), Some("Limite de passagens entre IAs atingido."));
    assert!(!h.state().t3.cadeias.contains_key("t-varias"));
}

#[test]
fn erro_ou_fila_da_pessoa_nao_passam_a_vez() {
    let mut h = chat("Erro: caiu");
    let ctx = h.ctx.clone();
    h.state_mut().avancar_cadeia(&ctx, "t-varias", false);
    assert_eq!(h.state().threads[0].messages.len(), 2, "nada foi acrescentado depois de um erro");
    assert!(!h.state().t3.cadeias.contains_key("t-varias"));

    let mut h = chat("pronto");
    let ctx = h.ctx.clone();
    h.state_mut().threads[0].queue.push(crate::threads::Queued { text: "outra coisa".into(), ..Default::default() });
    h.state_mut().avancar_cadeia(&ctx, "t-varias", true);
    assert_eq!(h.state().threads[0].messages.len(), 2, "o que a pessoa enfileirou tem a vez");
}

#[test]
fn parar_encerra_a_cadeia_inteira() {
    let mut h = chat("pronto");
    h.state_mut().stop_run(0);
    assert!(!h.state().t3.cadeias.contains_key("t-varias"), "Parar tem que encerrar a cadeia entre as IAs");
}

#[test]
fn arroba_escolhe_quem_responde_e_o_padrao_e_a_primeira() {
    let mut h = chat("pronto");
    let app = h.state_mut();
    app.escolher_ia_da_mensagem(0, "@codex revise o código");
    assert_eq!(app.threads[0].target.label(), B);
    assert_eq!(app.threads[0].sessions.get(A).map(String::as_str), Some("sessao-a"));
    app.escolher_ia_da_mensagem(0, "continue");
    assert_eq!(app.threads[0].target.label(), A, "sem @ volta para a primeira IA");
    assert_eq!(app.threads[0].session.as_deref(), Some("sessao-a"), "e retoma a sessão dela");
}

#[test]
fn participantes_autores_e_sessoes_sobrevivem_ao_reinicio() {
    let mut h = chat("Feito.");
    let ctx = h.ctx.clone();
    h.state_mut().avancar_cadeia(&ctx, "t-varias", true);
    let dir = std::env::temp_dir().join(format!("rizoma-varias-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let arquivo = dir.join("threads.json");
    crate::threads::save(&arquivo, &h.state().threads).unwrap();
    let carregadas = crate::threads::load(&arquivo);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(carregadas.len(), 1);
    let t = &carregadas[0];
    assert_eq!(t.participants, [A, B]);
    assert_eq!(t.sessions.get(A).map(String::as_str), Some("sessao-a"));
    let autores: Vec<&str> = t.messages.iter().filter(|m| m.role == Role::Agent).map(|m| m.author.as_str()).collect();
    assert_eq!(autores, [A, B]);
}

#[test]
fn conversa_antiga_sem_participantes_continua_abrindo() {
    let raw = serde_json::json!({
        "id": "t-velha", "title": "Antiga", "target": {"kind": "cli", "label": "Claude Code"},
        "messages": [{"role": "user", "text": "oi"}, {"role": "agent", "text": "olá", "ok": true}],
    });
    let t: Thread = serde_json::from_value(raw).unwrap();
    assert!(t.participants.is_empty() && t.sessions.is_empty() && t.participantes().is_empty());
    assert!(t.messages[1].author.is_empty());
    let volta = serde_json::to_value(&t).unwrap();
    assert!(volta.get("participants").is_none() && volta["messages"][1].get("author").is_none(), "nada novo no arquivo de quem não usa");
}
