// Resumo de uso: bucket/fonte que não decodifica é descartado sem derrubar o resto; dia fora do padrão falha.
use crate::contratos::uso_resumo::*;
use serde_json::{json, Value};

fn bucket(dia: &str) -> Value {
    json!({"day": dia, "provider": "claude", "model": "m",
        "totals": {"uncachedInputTokens": 1, "cachedInputTokens": 0, "cacheCreationTokens": 0, "outputTokens": 2, "reasoningTokens": 0},
        "costUsd": 0.5, "cacheSavingsUsd": 0.0, "costSource": "modelPriced", "records": 1, "unpricedRecords": 0, "sessions": 1})
}

fn resumo(buckets: Vec<Value>) -> Value {
    json!({"contractVersion": 6, "readAt": "2026-11-22T10:00:00Z", "timeZone": "UTC",
        "sinceDay": "2026-11-01", "untilDay": "2026-11-22", "buckets": buckets, "sources": [{"x": 1}],
        "pricing": {"status": "fresh", "source": "tabela", "fetchedAt": null, "knownModels": 3}, "scanDurationMs": 12})
}

#[test]
fn bucket_quebrado_e_descartado_e_o_resto_fica() {
    let s = decodificar_resumo(&resumo(vec![bucket("2026-11-20"), json!({"day": 5}), bucket("20/11/2026")])).unwrap();
    assert_eq!(s.buckets.len(), 1);
    assert!(s.sources.is_empty());
    assert_eq!(s.contract_version, USAGE_CONTRACT_VERSION);
}

#[test]
fn dia_do_resumo_fora_do_padrao_falha() {
    let mut r = resumo(vec![]);
    r["sinceDay"] = json!("2026-1-1");
    assert!(decodificar_resumo(&r).is_none());
    assert!(usage_day_valido("2026-11-22") && !usage_day_valido("2026-11-22 "));
}

#[test]
fn mensagem_do_erro_de_leitura() {
    assert_eq!(usage_read_error_message(UsageReadReason::InvalidWindow, "x"), "Usage read failed (invalidWindow): x");
    assert!(usage_summary_input_valido(&json!({"sinceDay":"2026-11-01","untilDay":"2026-11-02","timeZone":"UTC","resolution":"hour"})));
    assert!(!usage_summary_input_valido(&json!({"sinceDay":"2026-11-01","untilDay":"2026-11-02","timeZone":"UTC","resolution":"week"})));
}
