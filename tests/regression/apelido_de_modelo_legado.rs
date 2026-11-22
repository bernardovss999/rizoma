use crate::contratos::modelos::{alias, decode_model_selection, default_model, encode_model_selection, DEFAULT_MODEL};
use serde_json::json;

// O fio antigo manda `provider` e opções em objeto; isso não pode falhar nem perder o apelido.
#[test]
fn provider_legado_e_apelido_do_codex() {
    assert_eq!(alias("codex", "5.4"), "gpt-5.4");
    assert_eq!(default_model("claudeAgent"), Some("claude-opus-5-5"));
    let decoded = decode_model_selection(&json!({"provider":"codex","model":"gpt-5.4","options":{"effort":"low"}})).unwrap();
    assert_eq!(decoded.instance_id, "codex");
    assert_eq!(decoded.options.len(), 1);
    assert_eq!(default_model("codex"), Some(DEFAULT_MODEL));
    assert!(decode_model_selection(&json!({"model":""})).is_err());
    let preferred = decode_model_selection(&json!({"provider":"codex","instanceId":"codex_personal","model":"gpt-5-codex","options":null})).unwrap();
    assert_eq!(preferred.instance_id, "codex_personal");
    assert!(preferred.options.is_empty());
    assert!(encode_model_selection(&preferred).get("options").is_none());

    let ollama = decode_model_selection(&json!({"provider": "ollama", "model": "llama3:70b", "options": [{"id": "temperature", "value": "0.4"}]})).unwrap();
    assert_eq!(ollama.instance_id, "ollama");
    let object = decode_model_selection(&json!({
        "provider": "claudeAgent",
        "model": "claude-opus-4-6",
        "options": {"effort": "max", "fastMode": true, "emptyStr": "   ", "nullish": null, "nested": {"foo": 1}}
    }))
    .unwrap();
    assert_eq!(encode_model_selection(&object)["options"], json!([{"id": "effort", "value": "max"}, {"id": "fastMode", "value": true}]));
}
