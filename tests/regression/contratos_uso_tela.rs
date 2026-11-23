// Painel de uso: mescla só de quem respondeu, filtro de baldes, provedores escondidos e seleção de ambientes (lógica de apps/web/src/state/usage.ts).
use crate::contratos::uso_resumo::*;
use crate::contratos::uso_tela::*;
use serde_json::json;
use std::collections::HashSet;

fn bucket(provider: &str, cost: f64) -> UsageBucket {
    serde_json::from_value(json!({
        "day": "2026-08-07", "provider": provider, "model": "m",
        "totals": {"uncachedInputTokens": 100, "cachedInputTokens": 0, "cacheCreationTokens": 0, "outputTokens": 50, "reasoningTokens": 0},
        "costUsd": cost, "cacheSavingsUsd": 0.0, "costSource": "modelPriced", "records": 1, "unpricedRecords": 0, "sessions": 1
    }))
    .unwrap()
}

fn resumo(host: &str, buckets: Vec<UsageBucket>) -> UsageSummary {
    let fontes: Vec<UsageSource> = ["claude", "codex"]
        .iter()
        .map(|p| UsageSource {
            fingerprint: UsageSourceFingerprint { host_id: host.into(), provider: p.to_string(), resolved_home_path: format!("/home/{host}/{p}"), volume_id: format!("vol-{host}"), physical_source_id: None },
            status: "ok".into(),
            scanned_files: 1,
            skipped_files: 0,
            malformed_records: 0,
            distinct_sessions: 1,
            message: None,
            refreshing: None,
        })
        .collect();
    UsageSummary {
        contract_version: USAGE_CONTRACT_VERSION,
        read_at: "2026-08-07T00:00:00.000Z".into(),
        time_zone: "UTC".into(),
        since_day: "2026-08-01".into(),
        until_day: "2026-08-31".into(),
        buckets,
        sources: fontes,
        pricing: UsagePricing { status: "fresh".into(), source: "litellm".into(), fetched_at: None, known_models: 10 },
        scan_duration_ms: 1,
        model_filter: None,
    }
}

fn amb(id: &str, s: Option<UsageSummary>) -> StatusUsoAmbiente {
    StatusUsoAmbiente { environment_id: id.into(), label: id.to_uppercase(), summary: s }
}

#[test]
fn mescla_so_quem_respondeu_e_filtra_baldes() {
    let ambs = vec![amb("a", Some(resumo("ha", vec![bucket("claude", 10.0), bucket("codex", 5.0)]))), amb("b", None)];
    let m = merge_answered_usage(&ambs, None);
    assert!((m.cost_usd - 15.0).abs() < 1e-9);
    let so_claude = |b: &UsageBucket| b.provider == "claude";
    let m = merge_answered_usage(&ambs, Some(&so_claude));
    assert!((m.cost_usd - 10.0).abs() < 1e-9);
    assert_eq!(merge_answered_usage(&[amb("x", None)], None).cost_usd, 0.0);
}

#[test]
fn provedores_escondidos_e_selecao_de_ambientes() {
    let ambs = vec![amb("a", Some(resumo("ha", vec![bucket("claude", 10.0), bucket("codex", 5.0)]))), amb("b", Some(resumo("hb", vec![bucket("claude", 1.0)])))];
    let nenhum = HashSet::new();
    assert!((derive_selection(&ambs, None, &nenhum).merged.cost_usd - 16.0).abs() < 1e-9);
    let so_b: HashSet<String> = ["b".to_string()].into();
    let s = derive_selection(&ambs, Some(&so_b), &nenhum);
    assert_eq!(s.selected_environments.len(), 1);
    assert!((s.merged.cost_usd - 1.0).abs() < 1e-9);
    let sem_claude: HashSet<String> = ["claude".to_string()].into();
    assert!((derive_selection(&ambs, None, &sem_claude).merged.cost_usd - 5.0).abs() < 1e-9);
    let tirado = without_providers(&ambs, &sem_claude);
    assert!(tirado[0].summary.as_ref().unwrap().sources.iter().all(|f| f.fingerprint.provider != "claude"));
    assert_eq!(without_providers(&ambs, &nenhum), ambs);
}
