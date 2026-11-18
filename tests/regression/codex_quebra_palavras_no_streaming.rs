use super::*;
use std::sync::mpsc;

// Bug: o Codex app-server separava cada fragmento com parágrafos e quebrava palavras.
#[test]
fn deltas_do_mesmo_item_formam_uma_palavra() {
    let cwd = std::env::current_dir().unwrap();
    let mut req = Request::new(
        Provider::Codex,
        std::env::current_exe().unwrap(),
        "teste",
        cwd,
    );
    req.interactive = true;
    assert!(!super::super::plan_for(&req).unwrap().blocks);
    let (tx, rx) = mpsc::channel();
    let live = Live::new(Provider::Codex, tx);
    let mut driver = Driver::new(req);
    driver.line(
        &live,
        r#"{"id":"rizoma-thread","result":{"thread":{"id":"s"}}}"#,
    );
    let _ = rx.try_recv().unwrap();
    driver.line(
        &live,
        r#"{"id":"rizoma-turn","result":{"turn":{"id":"t"}}}"#,
    );
    let item = |id: &str, text: &str| {
        json!({"method":"item/agentMessage/delta","params":{"threadId":"s","turnId":"t","itemId":id,"delta":text}}).to_string()
    };
    let mut text = String::new();
    for (id, delta) in [
        ("a", "Orien"),
        ("a", "tação"),
        ("b", "STE"),
        ("b", "ERED_OK"),
    ] {
        for event in driver.line(&live, &item(id, delta)) {
            if let Event::Text(part) = event {
                text.push_str(&part);
            }
        }
    }
    assert_eq!(text, "Orientação\n\nSTEERED_OK");
    assert!(driver.line(&live, r#"{"method":"item/completed","params":{"threadId":"s","turnId":"t","item":{"type":"agentMessage","id":"b","text":"STEERED_OK"}}}"#).is_empty());
}
