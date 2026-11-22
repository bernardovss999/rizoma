// Tipo de contexto desconhecido fica; imagem conhecida sem anexo não vira tipo desconhecido.
use serde_json::{json, Value};

use crate::contratos::contexto::{decode_composer_record, decode_message_context, encode_message_context};

fn base() -> Value {
    json!({ "version": 1, "contextId": "ctx_1" })
}

fn with(extra: Value) -> Value {
    let mut record = base();
    if let (Some(record), Some(extra)) = (record.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            record.insert(key.clone(), value.clone());
        }
    }
    record
}

fn known() -> serde_json::Map<String, Value> {
    let mut records = serde_json::Map::new();
    records.insert(
        "terminal".into(),
        with(json!({
            "kind": "terminal",
            "label": "Terminal 1 lines 509-514",
            "terminalId": "term-1",
            "terminalLabel": "Terminal 1",
            "lineStart": 509,
            "lineEnd": 514,
            "text": "error: boom\n  at main.ts:1"
        })),
    );
    records.insert(
        "skill".into(),
        with(json!({ "kind": "skill", "label": "$pinchtab", "name": "pinchtab" })),
    );
    records.insert(
        "preview-annotation".into(),
        with(json!({
            "kind": "preview-annotation",
            "label": "Checkout",
            "annotationId": "ann_1",
            "pageUrl": "http://localhost:3000/checkout",
            "pageTitle": "Checkout",
            "comment": "Make this bigger",
            "targetSummary": "1 selected element",
            "styleChanges": ["font-size: 20px"],
            "elements": [{
                "pageUrl": "http://localhost:3000/checkout",
                "pageTitle": "Checkout",
                "tagName": "button",
                "selector": "#pay",
                "htmlPreview": "<button>Pay</button>",
                "componentName": "Button",
                "source": null,
                "styles": ""
            }],
            "screenshotContextId": "ctx_2"
        })),
    );
    records.insert(
        "review-comment".into(),
        with(json!({
            "kind": "review-comment",
            "label": "ChatComposer.tsx L4118",
            "sectionId": "diff-1",
            "sectionTitle": "Changes",
            "filePath": "apps/web/src/ChatComposer.tsx",
            "startIndex": 4118,
            "endIndex": 4118,
            "rangeLabel": "L4118",
            "text": "Why is this here?",
            "diff": "+ const x = 1;",
            "fenceLanguage": "diff",
            "pullRequest": {
                "number": 42,
                "title": "Improve context chips",
                "url": "https://github.com/pingdotgg/t3code/pull/42",
                "headBranch": "feat/context-chips",
                "baseBranch": "main",
                "state": "open",
                "isDraft": false
            }
        })),
    );
    records.insert(
        "image".into(),
        with(json!({
            "kind": "image",
            "label": "checkout-error.png",
            "attachmentId": "att_1",
            "name": "checkout-error.png",
            "mimeType": "image/png",
            "sizeBytes": 1234
        })),
    );
    records.insert(
        "response".into(),
        with(json!({
            "kind": "response",
            "label": "Reviewer (search) finished",
            "citation": {
                "version": 1,
                "environmentId": "environment-1",
                "threadId": "thread-1",
                "messageId": "message-1",
                "text": "Reviewer (search) finished and returned blocked on one finding.",
                "start": 0,
                "end": 63,
                "prefix": "",
                "suffix": " I read its report"
            },
            "itemId": "turn-item-1",
            "subagents": [
                { "threadId": "thread-2", "title": "review pr 412 (search)" },
                { "threadId": "thread-3", "title": "review pr 413", "environmentId": "environment-2" }
            ]
        })),
    );
    records
}

#[test]
fn contexto_futuro_nao_vira_imagem() {
    let future = with(json!({
        "kind": "future-thing",
        "label": "Future",
        "payload": { "anything": [1, 2, 3] }
    }));
    assert_eq!(decode_composer_record(&future).as_ref(), Some(&future));
    assert!(decode_composer_record(&with(json!({ "kind": "image", "label": "x" }))).is_none());

    let unknown = with(json!({ "kind": "future-thing", "label": "Future" }));
    let mut fits = unknown.clone();
    fits["payload"] = Value::String("x".repeat(63_998));
    assert!(decode_composer_record(&fits).is_some());
    let mut over = unknown.clone();
    over["payload"] = Value::String("x".repeat(63_999));
    assert!(decode_composer_record(&over).is_none());
    let mut quotes = unknown.clone();
    quotes["payload"] = Value::String("\"".repeat(32_000));
    assert!(decode_composer_record(&quotes).is_none());

    let mut huge = unknown.clone();
    huge["payload"] = Value::String("x".repeat(64_000));
    let mut skill = known()["skill"].clone();
    skill["contextId"] = json!("ctx_skill");
    let context = decode_message_context(&json!({
        "version": 1,
        "records": [huge, skill]
    }))
    .unwrap();
    assert_eq!(context["records"].as_array().unwrap().len(), 1);
    assert_eq!(context["records"][0]["contextId"], json!("ctx_skill"));
    assert_eq!(context["records"][0]["kind"], "skill");
}

#[test]
fn contexto_grande_demais_falha_antes_de_descartar() {
    let mut record = known()["preview-annotation"].clone();
    let detail = json!({
        "targetId": "target",
        "selector": null,
        "property": "content",
        "previousValue": "x".repeat(8_000),
        "value": "y".repeat(8_000)
    });
    record["styleChangeDetails"] = Value::Array(vec![detail; 200]);
    assert!(decode_composer_record(&record).is_some());
    assert!(decode_message_context(&json!({ "version": 1, "records": [record.clone()] })).is_ok());
    let six: Vec<Value> = (0..6)
        .map(|index| {
            let mut copy = record.clone();
            copy["contextId"] = json!(format!("ctx_{index}"));
            copy
        })
        .collect();
    assert!(decode_message_context(&json!({ "version": 1, "records": six })).is_err());
    let empty = vec![json!({}); 201];
    assert!(decode_message_context(&json!({ "version": 1, "records": empty })).is_err());
}

#[test]
fn contexto_descarta_irmao_quebrado_e_recusa_id_repetido() {
    let known = known();
    let mut terminal = known["terminal"].clone();
    terminal["contextId"] = json!("ctx_2");
    let context = decode_message_context(&json!({
        "version": 1,
        "records": [known["skill"], { "version": 1, "kind": "image" }, terminal]
    }))
    .unwrap();
    let kinds: Vec<&str> = context["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["skill", "terminal"]);

    let mut repeated = known["terminal"].clone();
    repeated["contextId"] = json!(" ctx_1 ");
    assert!(decode_message_context(&json!({
        "version": 1,
        "records": [known["skill"], repeated]
    }))
    .is_err());
}

#[test]
fn contexto_no_fio_deixa_fora_o_que_nao_serializa() {
    let known = known();
    let mut review = known["review-comment"].clone();
    review["contextId"] = json!("ctx_3");
    review["fenceLanguage"] = Value::Null;
    let wire = encode_message_context(&json!({
        "version": 1,
        "records": [
            known["terminal"],
            with(json!({
                "contextId": "ctx_2",
                "kind": "future-kind",
                "label": "x",
                "payload": "x".repeat(64_000)
            })),
            review,
            with(json!({
                "contextId": "ctx_4",
                "kind": "future-kind",
                "label": "y",
                "payload": "\"".repeat(32_000)
            }))
        ]
    }))
    .unwrap();
    let decoded = decode_message_context(&wire).unwrap();
    let ids: Vec<&str> = decoded["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["contextId"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["ctx_1"]);
    assert!(decode_composer_record(&known["image"]).is_some());
    assert!(decode_composer_record(&known["response"]).is_some());
}
