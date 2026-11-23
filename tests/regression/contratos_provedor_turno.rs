// Turno do provedor: texto aparado com limite, continuação, modelo e modo validados; entrada e resultado do feedback (provider.ts).
use crate::contratos::provedor::*;
use serde_json::json;

#[test]
fn turno_valida_texto_modelo_e_modo() {
    let t = decode_provider_send_turn(&json!({"threadId": " t1 ", "input": "  oi  ", "continuation": true, "modelSelection": {"instanceId": "codex", "model": "gpt-5"}, "interactionMode": "plan"})).unwrap();
    assert_eq!(t.thread_id, "t1");
    assert_eq!(t.input.as_deref(), Some("oi"));
    assert_eq!(t.continuation, Some(true));
    assert_eq!(t.interaction_mode.as_deref(), Some("plan"));
    assert_eq!(t.model_selection.unwrap()["model"], "gpt-5");
    let vazio = decode_provider_send_turn(&json!({"threadId": "t1"})).unwrap();
    assert_eq!((vazio.input, vazio.continuation, vazio.interaction_mode), (None, None, None));
    assert!(decode_provider_send_turn(&json!({"threadId": "t1", "input": "   "})).is_err());
    let grande = "a".repeat(PROVIDER_SEND_TURN_MAX_INPUT_CHARS + 1);
    assert!(decode_provider_send_turn(&json!({"threadId": "t1", "input": grande})).is_err());
    let limite = "a".repeat(PROVIDER_SEND_TURN_MAX_INPUT_CHARS);
    assert!(decode_provider_send_turn(&json!({"threadId": "t1", "input": limite})).is_ok());
    assert!(decode_provider_send_turn(&json!({"threadId": "t1", "interactionMode": "auto"})).is_err());
    assert!(decode_provider_send_turn(&json!({"threadId": "t1", "modelSelection": {"instanceId": "codex"}})).is_err());
    assert!(decode_provider_send_turn(&json!({"threadId": "t1", "continuation": "sim"})).is_err());
}

#[test]
fn feedback_entrada_e_resultado() {
    assert_eq!(decode_provider_upload_feedback_input(&json!({"threadId": "t1", "reason": " lento "})).unwrap(), ("t1".to_string(), Some("lento".to_string())));
    assert_eq!(decode_provider_upload_feedback_input(&json!({"threadId": "t1"})).unwrap().1, None);
    assert!(decode_provider_upload_feedback_input(&json!({"threadId": "t1", "reason": " "})).is_err());
    assert_eq!(decode_provider_upload_feedback_result(&json!({"feedbackId": "fb-1"})).unwrap(), "fb-1");
    assert!(decode_provider_upload_feedback_result(&json!({"feedbackId": ""})).is_err());
}
