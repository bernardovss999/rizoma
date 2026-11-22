// Variável com referência de segredo fica sensível mesmo quando a bandeira vem falsa.
use crate::contratos::segredo::{decode_provider_environment_variable, EnvValue};
use serde_json::json;

#[test]
fn referencia_de_segredo_forca_sensivel() {
    let secret = json!({"provider": "onepassword", "reference": "op://Private/item/field"});
    let missing = decode_provider_environment_variable(&json!({"name": "API_KEY", "secret": secret.clone()})).unwrap();
    assert!(missing.sensitive);
    assert!(matches!(missing.value, EnvValue::Secret(_)));
    let flagged = decode_provider_environment_variable(&json!({
        "name": "API_KEY",
        "sensitive": false,
        "secret": secret,
    })).unwrap();
    assert!(flagged.sensitive);
}
