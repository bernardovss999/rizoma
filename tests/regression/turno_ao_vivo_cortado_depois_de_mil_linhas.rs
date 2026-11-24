// Bug: o orçamento de buffer ao vivo acumulava toda linha do processo e nunca soltava; passadas 1000 linhas o turno falhava.
use super::*;
use std::{path::PathBuf, sync::mpsc};

fn rodar(provider: Provider, linha: &str, fim: &str, n: usize) -> Vec<Event> {
    let req = Request::new(provider, PathBuf::new(), "tarefa", PathBuf::new());
    let (tx, _rx) = mpsc::channel();
    let live = Live::new(provider, tx);
    let mut driver = Driver::new(req);
    let mut eventos = Vec::new();
    for _ in 0..n {
        eventos.extend(driver.line(&live, linha));
    }
    eventos.extend(driver.line(&live, fim));
    eventos
}

#[test]
fn claude_com_5000_linhas_de_stream_termina_com_done_ok() {
    let delta = r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"a"}}}"#;
    let fim = r#"{"type":"result","subtype":"success","is_error":false,"result":"pronto","usage":{"input_tokens":1,"output_tokens":1}}"#;
    let eventos = rodar(Provider::ClaudeCode, delta, fim, 5000);
    let done: Vec<_> = eventos.iter().filter(|e| matches!(e, Event::Done { .. })).collect();
    assert_eq!(done.len(), 1, "{:?}", done);
    assert!(matches!(done[0], Event::Done { ok: true, .. }), "o turno foi cortado: {:?}", done[0]);
}

#[test]
fn codex_com_5000_linhas_de_stream_termina_com_done_ok() {
    let req = Request::new(Provider::Codex, PathBuf::new(), "tarefa", PathBuf::new());
    let (tx, _rx) = mpsc::channel();
    let live = Live::new(Provider::Codex, tx);
    let mut driver = Driver::new(req);
    driver.line(&live, r#"{"id":"rizoma-thread","result":{"thread":{"id":"s"}}}"#);
    driver.line(&live, r#"{"id":"rizoma-turn","result":{"turn":{"id":"t"}}}"#);
    let delta = r#"{"method":"item/agentMessage/delta","params":{"threadId":"s","turnId":"t","itemId":"m","delta":"a"}}"#;
    let mut eventos = Vec::new();
    for _ in 0..5000 {
        eventos.extend(driver.line(&live, delta));
    }
    eventos.extend(driver.line(&live, r#"{"method":"turn/completed","params":{"threadId":"s","turn":{"id":"t","status":"completed"}}}"#));
    assert!(eventos.iter().any(|e| matches!(e, Event::Done { ok: true, .. })), "o turno foi cortado: {:?}", eventos.last());
}
