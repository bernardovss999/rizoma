// Limites mostra o motivo de uma conta "unsupported" com mensagem; "unsupported" sem mensagem continua sem aviso (T3 #40481).
use crate::contratos::limites_uso::{collect_limit_notices, Apresentacao};
use serde_json::{json, Value};

fn sem_suporte(mensagem: Option<&str>) -> Value {
    let mut un = json!({"reason": "unsupported"});
    if let Some(m) = mensagem {
        un["message"] = json!(m);
    }
    json!({
        "instanceId": "codex", "driver": "codex", "enabled": true, "installed": true, "version": null, "status": "ready",
        "auth": {"status": "authenticated"}, "checkedAt": "2026-09-03T11:00:00.000Z", "models": [], "slashCommands": [], "skills": [],
        "usageLimits": {"checkedAt": "2026-09-03T11:00:00.000Z", "windows": [], "unavailable": un}
    })
}

fn avisos(p: Value) -> Vec<String> {
    collect_limit_notices(&[Apresentacao { environment_id: "a".into(), label: "Host".into(), server_config: Some(json!({"providers": [p]})) }])
}

#[test]
fn motivo_aparece_e_unsupported_sozinho_nao() {
    assert_eq!(avisos(sem_suporte(Some("Sign in with Google to see Antigravity limits."))), ["codex: Sign in with Google to see Antigravity limits."]);
    assert!(avisos(sem_suporte(None)).is_empty());
}
