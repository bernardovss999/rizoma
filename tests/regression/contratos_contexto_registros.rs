// Contexto do compositor: cada tipo conhecido valida seus campos, o desconhecido viaja com o payload, limites de registros e identidade repetida (composerContext.ts).
use crate::contratos::contexto::*;
use serde_json::{json, Value};

fn rec(kind: &str, extra: Value) -> Value {
    let mut v = json!({"version": 1, "contextId": "ctx-1", "kind": kind, "label": "rótulo"});
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

#[test]
fn tipos_conhecidos_validam_campos() {
    assert!(decode_composer_record(&rec("terminal", json!({"terminalId": "t1", "terminalLabel": "bash", "lineStart": 1, "lineEnd": 3, "text": "ls"}))).is_some());
    assert!(decode_composer_record(&rec("terminal", json!({"terminalId": "t1", "terminalLabel": "bash", "lineStart": 5, "lineEnd": 3, "text": "ls"}))).is_none());
    assert!(decode_composer_record(&rec("mention", json!({"path": "src/a.rs"}))).is_some());
    assert!(decode_composer_record(&rec("mention", json!({"path": "  "}))).is_none());
    assert!(decode_composer_record(&rec("skill", json!({"name": "revisar"}))).is_some());
    assert!(decode_composer_record(&rec("thread", json!({"environmentId": "local", "threadId": "th-1", "title": "Conversa"}))).is_some());
    assert!(decode_composer_record(&rec("thread", json!({"environmentId": "local", "threadId": "id com espaço", "title": "x"}))).is_none());
    assert!(decode_composer_record(&rec("environment", json!({"environmentId": "local"}))).is_some());
    let review = json!({"sectionId": "s1", "sectionTitle": "Arquivo", "filePath": "a.rs", "startIndex": 2, "endIndex": 4, "rangeLabel": "L2-4", "text": "t", "diff": "d",
        "pullRequest": {"number": 7, "title": "x", "url": "u", "headBranch": "h", "baseBranch": "main", "state": "merged", "isDraft": false}});
    assert!(decode_composer_record(&rec("review-comment", review.clone())).is_some());
    let mut ruim = review.clone();
    ruim["pullRequest"]["state"] = json!("draft");
    assert!(decode_composer_record(&rec("review-comment", ruim)).is_none());
    assert!(decode_composer_record(&rec("image", json!({"attachmentId": "a1", "name": "x.png", "mimeType": "image/png", "sizeBytes": 10}))).is_some());
    assert!(decode_composer_record(&rec("image", json!({"attachmentId": "a1", "name": "x.png", "mimeType": "image/png"}))).is_none());
}

#[test]
fn desconhecido_viaja_e_limites_valem() {
    assert!(decode_composer_record(&rec("future-kind", json!({"payload": {"a": 1}}))).is_some());
    assert!(decode_composer_record(&rec("Future_Kind", json!({"payload": {}}))).is_none());
    let mut longo = rec("mention", json!({"path": "a"}));
    longo["label"] = json!("x".repeat(201));
    assert!(decode_composer_record(&longo).is_none());
    let um = rec("mention", json!({"path": "a"}));
    let ok = decode_message_context(&json!({"version": 1, "records": [um.clone(), rec("skill", json!({"name": ""}))]})).unwrap();
    assert_eq!(ok["records"].as_array().unwrap().len(), 1);
    assert!(decode_message_context(&json!({"version": 1, "records": [um.clone(), um.clone()]})).is_err());
    let muitos: Vec<Value> = (0..201).map(|i| { let mut r = um.clone(); r["contextId"] = json!(format!("c{i}")); r }).collect();
    assert!(decode_message_context(&json!({"version": 1, "records": muitos})).is_err());
    assert!(decode_message_context(&json!({"version": 2, "records": []})).is_err());
    assert!(KINDS.contains(&"preview-annotation"));
}
