// Conta do hub cuja leitura de uso falhou aparece nos avisos com o nome, a não ser que outro ambiente a leia (T3 #36939).
use crate::contratos::limites_uso::{collect_limit_notices, Apresentacao};
use serde_json::{json, Value};

const CHECKED: &str = "2026-09-03T11:00:00.000Z";

fn conta(falhou: bool, extra: Value) -> Value {
    let mut c = json!({"id": "claude-tg@example.com.json", "driver": "claudeAgent", "email": "tg@example.com"});
    c["usageLimits"] = if falhou {
        json!({"checkedAt": CHECKED, "windows": [], "unavailable": {"reason": "probeFailed", "message": "The provider refused the hub request (HTTP 429)."}})
    } else {
        json!({"checkedAt": CHECKED, "windows": [{"kind": "session", "label": "5h", "usedPercent": 10, "windowDurationMins": 300, "resetsAt": "2026-09-03T15:00:00.000Z"}]})
    };
    for (k, v) in extra.as_object().unwrap() {
        if v.is_null() {
            c.as_object_mut().unwrap().remove(k);
        } else {
            c[k] = v.clone();
        }
    }
    c
}

fn ap(env: &str, label: &str, contas: Vec<Value>) -> Apresentacao {
    Apresentacao { environment_id: env.into(), label: label.into(), server_config: Some(json!({"providers": [], "usageLimitSources": [{"id": "hub", "kind": "cliproxy", "label": "hub", "checkedAt": CHECKED, "accounts": contas}]})) }
}

#[test]
fn conta_com_falha_aparece_com_o_nome() {
    assert_eq!(collect_limit_notices(&[ap("a", "Desktop", vec![conta(true, json!({}))])]), ["hub · tg@example.com: The provider refused the hub request (HTTP 429)."]);
}

#[test]
fn outro_ambiente_que_le_a_conta_cala_o_aviso() {
    assert!(collect_limit_notices(&[ap("a", "Desktop", vec![conta(true, json!({}))]), ap("b", "WSL", vec![conta(false, json!({}))])]).is_empty());
    assert!(collect_limit_notices(&[ap("a", "Desktop", vec![conta(true, json!({}))]), ap("b", "WSL", vec![conta(false, json!({"workspaceId": "ws-1"}))])]).is_empty());
}

#[test]
fn sem_email_arquivos_iguais_em_hubs_locais_sao_contas_diferentes() {
    let avisos = collect_limit_notices(&[ap("a", "Desktop", vec![conta(true, json!({"email": null}))]), ap("b", "WSL", vec![conta(false, json!({"email": null}))])]);
    assert_eq!(avisos, ["Desktop · hub · claude-tg@example.com: The provider refused the hub request (HTTP 429)."]);
}
