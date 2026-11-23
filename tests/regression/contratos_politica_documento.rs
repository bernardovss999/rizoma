// Política gerida: documento recusa chave desconhecida, valida clientes/drivers/https, e o resumo esconde valores e o feedUrl (managedPolicy.ts).
use crate::contratos::politica_documento::*;
use serde_json::json;

#[test]
fn documento_valida_e_recusa_chave_desconhecida() {
    let doc = json!({"schemaVersion": 1, "organization": " Sett ", "supportUrl": "https://sett.example/help",
        "settings": {"storageCleanup.logsAfterDays": {"value": 7, "locked": true}, "theme": {"value": "dark", "locked": false}},
        "limits": {"maxRuntimeMode": "auto", "clients": ["desktop"], "telemetry": false,
            "providers": {"allowedDrivers": ["codex", "claude"], "instances": {"codex": {"locked": true, "binaryPath": "C:/bin/codex", "environment": [{"name": "OPENAI_BASE_URL", "value": "x"}]}}},
            "updates": {"mode": "off", "feedUrl": "https://feed.example/t3?token=a", "allowNightly": false}}});
    let d = decode_managed_policy_document(&doc).unwrap();
    assert_eq!(d.organization, "Sett");
    assert_eq!(d.limits.as_ref().unwrap().instances[0].1.binary_path.as_deref(), Some("C:/bin/codex"));
    let mut extra = doc.clone();
    extra["limits"]["newRestriction"] = json!(true);
    assert!(decode_managed_policy_document(&extra).unwrap_err().contains("newRestriction"));
    let mut v2 = doc.clone();
    v2["schemaVersion"] = json!(2);
    assert!(decode_managed_policy_document(&v2).is_err());
    for (campo, valor) in [("clients", json!([])), ("clients", json!(["phone"])), ("maxRuntimeMode", json!("yolo"))] {
        let mut ruim = doc.clone();
        ruim["limits"][campo] = valor;
        assert!(decode_managed_policy_document(&ruim).is_err(), "{campo}");
    }
    let mut http = doc.clone();
    http["limits"]["updates"]["feedUrl"] = json!("http://feed.example");
    assert!(decode_managed_policy_document(&http).is_err());
    let mut env_ruim = doc.clone();
    env_ruim["limits"]["providers"]["instances"]["codex"]["environment"] = json!([{"name": "1BAD", "value": "x"}]);
    assert!(decode_managed_policy_document(&env_ruim).is_err());
}

#[test]
fn resumo_esconde_valores_e_feed_e_desliga_connect_sem_remoto() {
    let doc = json!({"schemaVersion": 1, "organization": "Sett",
        "settings": {"b.locked": {"value": 1, "locked": true}, "a.open": {"value": 2, "locked": false}, "a.locked": {"value": 3, "locked": true}},
        "limits": {"clients": ["desktop", "local-browser"], "providers": {"instances": {"codex": {"locked": true, "launchArgs": "--x", "environment": [{"name": "K", "value": "v"}]}, "pi": {"locked": false, "binaryPath": "/p"}}},
            "updates": {"mode": "auto", "feedUrl": "https://f.example/?token=s", "allowNightly": true}}});
    let s = summarize_managed_policy(&decode_managed_policy_document(&doc).unwrap());
    assert_eq!(s["lockedSettings"], json!(["a.locked", "b.locked"]));
    assert_eq!(s["limits"]["connect"], json!(false));
    assert_eq!(s["limits"]["updates"], json!({"mode": "auto", "allowNightly": true}));
    assert_eq!(s["limits"]["providers"]["lockedInstanceFields"], json!({"codex": ["config.launchArgs", "environment.K"]}));
    assert!(!s.to_string().contains("token"));
    let simples = summarize_managed_policy(&decode_managed_policy_document(&json!({"schemaVersion": 1, "organization": "X"})).unwrap());
    assert_eq!(simples, json!({"organization": "X", "lockedSettings": []}));
}
