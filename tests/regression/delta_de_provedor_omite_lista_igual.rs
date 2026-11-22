// Delta de provedor omite a lista que não mudou e descarta status ou janela desconhecidos.
use serde_json::json;

use crate::contratos::servidor::{
    apply_server_provider_deltas, decode_observability, decode_otlp_endpoint, decode_server_provider,
    decode_server_providers, resolve_environment_machine_kind, server_provider_deltas,
};

fn base() -> serde_json::Value {
    json!({
        "instanceId": "codex",
        "driver": "codex",
        "enabled": true,
        "installed": true,
        "version": "1.0.0",
        "status": "ready",
        "auth": { "status": "authenticated" },
        "checkedAt": "2026-04-10T00:00:00.000Z",
        "models": []
    })
}

#[test]
fn versao_instalada_so_existe_se_veio_no_fio() {
    for installation in [
        json!({}),
        json!({ "installedVersion": null }),
        json!({ "installedVersion": "1.2.3" }),
    ] {
        let mut input = base();
        if let (Some(target), Some(extra)) = (input.as_object_mut(), installation.as_object()) {
            for (key, value) in extra {
                target.insert(key.clone(), value.clone());
            }
        }
        let decoded = decode_server_provider(&input).unwrap();
        let again = decode_server_provider(&decoded).unwrap();
        assert_eq!(again, decoded);
        assert_eq!(decoded["version"], "1.0.0");
        assert_eq!(decoded.get("installedVersion"), input.get("installedVersion"));
    }
}

#[test]
fn delta_de_provedor_omite_lista_igual() {
    let mut codex = base();
    codex["models"] = json!([{ "slug": "gpt", "name": "GPT", "isCustom": false, "capabilities": null }]);
    codex["slashCommands"] = json!([{ "name": "compact" }]);
    codex["skills"] = json!([{ "name": "review", "path": "/skills/review", "enabled": true }]);
    let codex = decode_server_provider(&codex).unwrap();
    let mut claude_input = base();
    claude_input["instanceId"] = json!("claudeAgent");
    let claude = decode_server_provider(&claude_input).unwrap();
    let mut changed = codex.clone();
    changed["checkedAt"] = json!("2026-04-10T00:05:00.000Z");
    changed["skills"] = json!([]);
    changed["message"] = json!("Checked");
    let deltas = server_provider_deltas(&[codex.clone()], &[claude.clone(), changed.clone()]);
    assert_eq!(deltas[0], claude);
    assert!(deltas[1].get("models").is_none());
    assert!(deltas[1].get("slashCommands").is_none());
    assert_eq!(deltas[1]["skills"], json!([]));
    assert_eq!(deltas[1]["message"], "Checked");
    assert_eq!(apply_server_provider_deltas(&[codex], &deltas), vec![claude.clone(), changed]);
    assert_eq!(apply_server_provider_deltas(&[], &deltas), vec![claude]);
}

#[test]
fn provedor_futuro_nao_derruba_a_lista() {
    let parsed = decode_server_providers(&json!([
        base(),
        { "instanceId": "future", "driver": "codex", "enabled": true, "installed": true, "version": "1.0.0", "status": "some-future-status", "auth": { "status": "authenticated" }, "checkedAt": "2026-04-10T00:00:00.000Z", "models": [] }
    ]))
    .unwrap();
    assert_eq!(parsed, vec![decode_server_provider(&base()).unwrap()]);

    let mut with_limits = base();
    with_limits["usageLimits"] = json!({
        "checkedAt": "2026-04-10T00:00:00.000Z",
        "windows": [
            { "id": "primary", "kind": "session", "label": "Session", "usedPercent": 12 },
            { "id": "future", "kind": "some-future-kind", "label": "Future", "usedPercent": 1 },
            { "id": "bad", "kind": "weekly", "label": "Weekly", "usedPercent": 120 }
        ]
    });
    let parsed = decode_server_provider(&with_limits).unwrap();
    assert_eq!(
        parsed["usageLimits"]["windows"],
        json!([{ "id": "primary", "kind": "session", "label": "Session", "usedPercent": 12 }])
    );
}

#[test]
fn icone_da_maquina_ganha_da_deteccao_e_otlp_so_aceita_http() {
    assert_eq!(resolve_environment_machine_kind(Some("laptop"), Some("mac-mini")), "laptop");
    assert_eq!(resolve_environment_machine_kind(None, Some("toaster")), "server");
    assert!(decode_observability(&json!({
        "logsDirectoryPath": "/tmp/t3/logs",
        "localTracingEnabled": true,
        "otlpTracesUrl": "https://collector.example.com/v1/traces",
        "otlpTracesSource": "cli",
        "otlpTracesEnabled": true,
        "otlpMetricsEnabled": false
    }))
    .is_err());
    assert!(decode_otlp_endpoint(&json!({
        "signal": "traces",
        "url": "https://collector.example.com/v1/traces"
    }))
    .is_ok());
    for url in ["data:text/plain,ok", "file:///etc/hosts", "collector:4318/v1/traces"] {
        assert!(decode_otlp_endpoint(&json!({ "signal": "traces", "url": url })).is_err());
    }
}
