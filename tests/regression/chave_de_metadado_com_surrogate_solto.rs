// Chave de metadado com emoji permanece igual; surrogate solto não vira texto.
use crate::contratos::metadados::decode_thread_metadata_update;
use serde_json::{json, Value};

#[test]
fn chave_de_metadado_com_surrogate_solto() {
    let valid = "metadata-\u{1F680}-1";
    let decoded = decode_thread_metadata_update(&json!({
        "action": "regenerate_title",
        "clientRequestId": valid,
    })).unwrap();
    assert_eq!(decoded.client_request_id.as_deref(), Some(valid));
    assert!(serde_json::from_str::<Value>(r#"{"action":"regenerate_title","clientRequestId":"metadata-\ud800"}"#).is_err());
    assert!(serde_json::from_str::<Value>(r#"{"action":"regenerate_title","clientRequestId":"metadata-\udc00"}"#).is_err());
}
