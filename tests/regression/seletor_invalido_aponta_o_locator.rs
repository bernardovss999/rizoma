// Seletor inválido de preview diz se o CSS vai em selector e se o alvo vai em locator.
use crate::contratos::preview::{decode_preview_host, invalid_selector_message};
use serde_json::json;

#[test]
fn seletor_invalido_aponta_o_locator() {
    let legacy = decode_preview_host(&json!({"clientId": "legacy", "environmentId": "environment-1"})).unwrap();
    assert!(legacy.supported_operations.is_empty());
    let current = decode_preview_host(&json!({"clientId": "current", "environmentId": "environment-1", "supportedOperations": ["status", "resize"]})).unwrap();
    assert_eq!(current.supported_operations, ["status".to_owned(), "resize".to_owned()]);

    let locator = invalid_selector_message("click", "locator", 42);
    assert!(locator.contains("aria-ref="));
    assert!(locator.contains("role"));
    assert!(locator.contains("text"));
    assert!(locator.contains("CSS") && locator.contains("selector"));

    let css = invalid_selector_message("click", "selector", 42);
    assert!(css.contains("CSS"));
    assert!(css.contains("locator"));
    assert!(css.contains("aria-ref="));
}
