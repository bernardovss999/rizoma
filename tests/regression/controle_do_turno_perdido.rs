use super::*;
use std::{path::PathBuf, sync::mpsc};

fn fixture(provider: Provider, access: Access) -> (Live, Driver, mpsc::Receiver<Value>) {
    let mut req = Request::new(provider, PathBuf::new(), "tarefa inicial", PathBuf::new());
    req.access = access;
    let (tx, rx) = mpsc::channel();
    (Live::new(provider, tx), Driver::new(req), rx)
}

// Bug: o CLI não podia parar para o usuário decidir nem receber uma orientação no mesmo turno.
#[test]
fn claude_recebe_a_decisao_e_a_orientacao_no_turno_atual() {
    let (live, mut driver, rx) = fixture(Provider::ClaudeCode, Access::Approve);
    driver.start(&live).unwrap();
    assert_eq!(rx.try_recv().unwrap()["request"]["subtype"], "initialize");
    assert_eq!(
        rx.try_recv().unwrap()["message"]["content"],
        "tarefa inicial"
    );
    assert!(!live.can_steer());
    driver.line(
        &live,
        r#"{"type":"system","subtype":"init","session_id":"s"}"#,
    );
    driver.line(
        &live,
        r#"{"type":"stream_event","event":{"type":"message_start"}}"#,
    );
    assert!(live.can_steer());
    driver.line(&live, r#"{"type":"control_request","request_id":"only","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"echo exemplo"}}}"#);
    assert!(!live.can_steer());
    assert!(live.decide("outro", true).is_err());
    assert!(rx.try_recv().is_err());
    let approval = live.approval().unwrap();
    assert!(approval.detail.contains("echo exemplo"));
    live.decide(&approval.id, false).unwrap();
    let denied = rx.try_recv().unwrap();
    assert_eq!(denied["response"]["request_id"], "only");
    assert_eq!(denied["response"]["response"]["behavior"], "deny");
    live.steer("mude a saída").unwrap();
    let frame = rx.try_recv().unwrap();
    assert_eq!(frame["priority"], "next");
    assert_eq!(frame["session_id"], "s");
    assert_eq!(
        driver.line(
            &live,
            r#"{"type":"user","isReplay":true,"message":{"content":"mude a saída"}}"#
        ),
        [Event::SteerAccepted("mude a saída".into())]
    );
}

#[test]
fn codex_usa_id_do_turno_e_contabiliza_apenas_o_incremento() {
    let (live, mut driver, rx) = fixture(Provider::Codex, Access::Approve);
    driver.line(&live, r#"{"id":"rizoma-init","result":{}}"#);
    assert_eq!(rx.try_recv().unwrap()["method"], "initialized");
    assert_eq!(
        rx.try_recv().unwrap()["params"]["approvalPolicy"],
        "on-request"
    );
    driver.line(
        &live,
        r#"{"id":"rizoma-thread","result":{"thread":{"id":"s"},"model":"fixture"}}"#,
    );
    assert_eq!(rx.try_recv().unwrap()["method"], "turn/start");
    driver.line(
        &live,
        r#"{"id":"rizoma-turn","result":{"turn":{"id":"active"}}}"#,
    );
    live.steer("instrução nova").unwrap();
    let steer = rx.try_recv().unwrap();
    assert_eq!(steer["params"]["expectedTurnId"], "active");
    assert!(matches!(
        driver
            .line(
                &live,
                r#"{"id":"rizoma-steer-1","result":{"turnId":"active"}}"#
            )
            .as_slice(),
        [Event::SteerAccepted(_)]
    ));
    driver.line(&live, r#"{"id":5,"method":"item/commandExecution/requestApproval","params":{"threadId":"s","turnId":"old","command":"echo antigo"}}"#);
    assert!(live.approval().is_none());
    // v0.2.0: pedido fora do turno atual é recusado de forma limpa (`decline`), não com o erro de protocolo -32601,
    // que fazia o Codex tratar a recusa como falha da ferramenta. Continua sem virar aprovação (linha acima).
    assert_eq!(rx.try_recv().unwrap()["result"]["decision"], "decline");
    driver.line(&live, r#"{"id":6,"method":"item/commandExecution/requestApproval","params":{"threadId":"s","turnId":"active","command":"echo presente"}}"#);
    live.decide("6", true).unwrap();
    assert_eq!(rx.try_recv().unwrap()["result"]["decision"], "accept");
    let usage = |turn, total, last| {
        json!({"method":"thread/tokenUsage/updated",
        "params":{"threadId":"s","turnId":turn,"tokenUsage":{"total":total,"last":last}}})
        .to_string()
    };
    let tokens = |input, read, write, output| {
        json!({"inputTokens":input,"cachedInputTokens":read,"cacheWriteInputTokens":write,
        "outputTokens":output,"reasoningOutputTokens":1})
    };
    driver.line(
        &live,
        &usage("old", tokens(100, 40, 10, 9), tokens(40, 10, 5, 3)),
    );
    driver.line(
        &live,
        &usage("active", tokens(128, 50, 14, 16), tokens(28, 10, 4, 7)),
    );
    driver.line(
        &live,
        &usage("active", tokens(128, 50, 14, 16), tokens(28, 10, 4, 7)),
    );
    let events = driver.line(&live, r#"{"method":"turn/completed","params":{"threadId":"s","turn":{"id":"active","status":"completed"}}}"#);
    assert!(
        matches!(events.first(), Some(Event::Usage { input_tokens:28, output_tokens:7, details:Some(d), .. }) if d.uncached == Some(14))
    );
    assert!(matches!(events.last(), Some(Event::Done { ok: true, .. })));
}
