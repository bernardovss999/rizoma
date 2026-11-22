use crate::contratos::tarefa::{decode_schedule, decode_upsert_schedule, MIN_INTERVAL_MS};
use serde_json::json;

// A data única do T3 sem fuso, e o intervalo novo abaixo de 1 minuto, não podem passar.
#[test]
fn data_sem_fuso_e_intervalo_curto_no_upsert_falham() {
    assert!(decode_schedule(&json!({"type":"interval","everyMs": MIN_INTERVAL_MS - 1})).is_ok());
    assert!(decode_upsert_schedule(&json!({"type":"interval","everyMs": MIN_INTERVAL_MS - 1})).is_err());
    assert!(decode_upsert_schedule(&json!({"type":"once","runAt":"2026-11-03T09:00Z"})).is_ok());
    assert!(decode_upsert_schedule(&json!({"type":"once","runAt":"2026-11-03T09:00"})).is_err());
    assert!(decode_upsert_schedule(&json!({"type":"once","runAt":"2026-02-30T09:00Z"})).is_err());
    assert!(decode_upsert_schedule(&json!({"type":"webhook","filters":[{"path":"header.x","op":"exists"}]})).is_err());
    assert!(decode_upsert_schedule(&json!({"type":"webhook","dedupe":{"replayKey":"{{body.action}}"}})).is_ok());
}
