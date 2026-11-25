// Bug: Parar matava a árvore de processos; o provedor nunca recebia o interrupt (Claude: control_request, Codex: turn/interrupt).
use super::*;
use std::{path::PathBuf, sync::mpsc};

fn fixture(provider: Provider) -> (Live, Driver, mpsc::Receiver<Value>) {
    let req = Request::new(provider, PathBuf::new(), "tarefa", PathBuf::new());
    let (tx, rx) = mpsc::channel();
    (Live::new(provider, tx), Driver::new(req), rx)
}

#[test]
fn claude_recebe_control_request_interrupt() {
    let (live, mut driver, rx) = fixture(Provider::ClaudeCode);
    driver.line(&live, r#"{"type":"system","subtype":"init","session_id":"s"}"#);
    live.interrupt().unwrap();
    let frame = rx.try_recv().unwrap();
    assert_eq!(frame["type"], "control_request");
    assert_eq!(frame["request"]["subtype"], "interrupt");
    assert!(frame["request_id"].as_str().is_some_and(|id| !id.is_empty()));
}

#[test]
fn codex_recebe_turn_interrupt_com_thread_e_turno() {
    let (live, mut driver, rx) = fixture(Provider::Codex);
    driver.line(&live, r#"{"id":"rizoma-thread","result":{"thread":{"id":"th"}}}"#);
    driver.line(&live, r#"{"id":"rizoma-turn","result":{"turn":{"id":"tu"}}}"#);
    while rx.try_recv().is_ok() {}
    live.interrupt().unwrap();
    let frame = rx.try_recv().unwrap();
    assert_eq!(frame["method"], "turn/interrupt");
    assert_eq!(frame["params"]["threadId"], "th");
    assert_eq!(frame["params"]["turnId"], "tu");
}

#[test]
fn codex_sem_turno_ainda_nao_tem_o_que_interromper() {
    let (live, mut driver, _rx) = fixture(Provider::Codex);
    driver.line(&live, r#"{"id":"rizoma-thread","result":{"thread":{"id":"th"}}}"#);
    assert!(live.interrupt().is_err(), "sem turno o chamador precisa cair no encerramento do processo");
}

#[test]
fn interrupt_nao_fecha_o_canal_antes_do_done() {
    let (live, mut driver, rx) = fixture(Provider::ClaudeCode);
    driver.line(&live, r#"{"type":"system","subtype":"init","session_id":"s"}"#);
    live.interrupt().unwrap();
    assert!(live.interrupt().is_ok(), "o canal continua aberto para o resultado do provedor");
    drop(rx);
}
