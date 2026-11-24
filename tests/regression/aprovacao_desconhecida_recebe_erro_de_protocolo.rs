// Bug: pedidos de thread filha, requestUserInput etc. recebiam -32601; no Claude, AskUserQuestion era negado sem a pessoa ver.
use super::*;
use std::{path::PathBuf, sync::mpsc};

fn fixture(provider: Provider, access: Access) -> (Live, Driver, mpsc::Receiver<Value>) {
    let mut req = Request::new(provider, PathBuf::new(), "tarefa", PathBuf::new());
    req.access = access;
    let (tx, rx) = mpsc::channel();
    (Live::new(provider, tx), Driver::new(req), rx)
}

fn codex_pronto(access: Access) -> (Live, Driver, mpsc::Receiver<Value>) {
    let (live, mut driver, rx) = fixture(Provider::Codex, access);
    driver.line(&live, r#"{"id":"rizoma-thread","result":{"thread":{"id":"s"}}}"#);
    driver.line(&live, r#"{"id":"rizoma-turn","result":{"turn":{"id":"t"}}}"#);
    while rx.try_recv().is_ok() {}
    (live, driver, rx)
}

#[test]
fn pedido_desconhecido_do_codex_recebe_recusa_limpa_e_nao_erro_32601() {
    let (live, mut driver, rx) = codex_pronto(Access::Approve);
    for (metodo, params) in [
        ("item/tool/requestUserInput", r#"{"threadId":"s","turnId":"t","questions":[]}"#),
        ("item/permissions/requestApproval", r#"{"threadId":"s","turnId":"t","permissions":{}}"#),
        ("mcpServer/elicitation/request", r#"{"threadId":"s","turnId":"t","serverName":"x"}"#),
        ("metodo/que/ninguem/conhece", r#"{"threadId":"s","turnId":"t"}"#),
    ] {
        driver.line(&live, &format!(r#"{{"id":7,"method":"{metodo}","params":{params}}}"#));
        let resposta = rx.try_recv().unwrap_or_else(|_| panic!("{metodo} ficou sem resposta"));
        assert_eq!(resposta["id"], 7, "{metodo}");
        assert!(resposta.get("error").is_none(), "{metodo} recebeu erro de protocolo: {resposta}");
        assert!(resposta.get("result").is_some(), "{metodo}: {resposta}");
    }
}

#[test]
fn aprovacao_da_thread_do_subagente_aparece_para_a_pessoa() {
    let (live, mut driver, rx) = codex_pronto(Access::Approve);
    driver.line(&live, r#"{"method":"item/started","params":{"threadId":"s","turnId":"t","item":{"type":"collabAgentToolCall","id":"c1","tool":"spawnAgent","status":"inProgress","receiverThreadIds":["filho"]}}}"#);
    driver.line(&live, r#"{"id":9,"method":"item/commandExecution/requestApproval","params":{"threadId":"filho","turnId":"x","command":"cargo test"}}"#);
    assert!(rx.try_recv().is_err(), "o pedido do filho foi respondido sem a pessoa ver");
    let pedido = live.approval().expect("o pedido do subagente devia aparecer como aprovação");
    assert!(pedido.detail.contains("cargo test"));
    live.decide(&pedido.id, true).unwrap();
    assert_eq!(rx.try_recv().unwrap()["result"]["decision"], "accept");
}

#[test]
fn aprovacao_de_thread_estranha_e_recusada_com_decline() {
    let (live, mut driver, rx) = codex_pronto(Access::Approve);
    driver.line(&live, r#"{"id":11,"method":"item/commandExecution/requestApproval","params":{"threadId":"desconhecida","turnId":"x","command":"rm"}}"#);
    let resposta = rx.try_recv().unwrap();
    assert_eq!(resposta["result"]["decision"], "decline", "{resposta}");
    assert!(live.approval().is_none());
}

#[test]
fn ask_user_question_no_modo_aprovar_nao_e_negado_sozinho() {
    let (live, mut driver, rx) = fixture(Provider::ClaudeCode, Access::Approve);
    driver.line(&live, r#"{"type":"system","subtype":"init","session_id":"s"}"#);
    driver.line(&live, r#"{"type":"control_request","request_id":"q1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Qual banco?"}]}}}"#);
    assert!(rx.try_recv().is_err(), "a pergunta foi negada sem a pessoa ver");
    let pedido = live.approval().expect("a pergunta devia aparecer como pedido");
    assert!(pedido.detail.contains("Qual banco?"));
}
