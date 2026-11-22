// Evento project.meta-updated: campo ausente preserva, null limpa; aggregateKind e tipo desconhecidos falham.
use crate::contratos::base::Patch;
use crate::contratos::evento_aplicacao::*;
use serde_json::{json, Value};

fn base(tipo: &str, payload: Value) -> Value {
    json!({"sequence": 3, "eventId": "e1", "aggregateKind": "project", "aggregateId": "p1",
        "occurredAt": "2026-11-22T10:00:00Z", "commandId": null, "causationEventId": null,
        "correlationId": null, "metadata": {}, "type": tipo, "payload": payload})
}

#[test]
fn meta_atualizada_ausente_preserva_e_nulo_limpa() {
    let v = base("project.meta-updated", json!({"projectId": "p1", "defaultThreadEnvMode": null, "updatedAt": "x"}));
    let e = decodificar_evento_de_projeto(&v).unwrap();
    let ApplicationProjectBody::MetaUpdated(p) = e.body else { panic!("tipo") };
    assert_eq!(p.default_thread_env_mode, Patch::Null);
    assert!(p.favicon_path.is_absent());
    assert!(p.pinned_at.is_absent());
}

#[test]
fn ida_e_volta_preserva_o_evento() {
    let v = base("project.deleted", json!({"projectId": "p1", "deletedAt": "2026-11-22T11:00:00Z"}));
    let e = decodificar_evento_de_projeto(&v).unwrap();
    assert_eq!(serde_json::to_value(&e).unwrap(), v);
}

#[test]
fn recusa_agregado_modo_origem_e_tipo_invalidos() {
    let mut v = base("project.deleted", json!({"projectId": "p1", "deletedAt": "x"}));
    v["aggregateKind"] = json!("thread");
    assert!(decodificar_evento_de_projeto(&v).is_err());
    let v = base("project.meta-updated", json!({"projectId": "p1", "defaultThreadEnvMode": "nuvem", "updatedAt": "x"}));
    assert!(decodificar_evento_de_projeto(&v).is_err());
    let mut v = base("project.deleted", json!({"projectId": "p1", "deletedAt": "x"}));
    v["metadata"] = json!({"origin": {"surface": "tv"}});
    assert!(decodificar_evento_de_projeto(&v).is_err());
    assert!(decodificar_evento_de_projeto(&base("project.exploded", json!({}))).is_err());
}

#[test]
fn criado_exige_titulo_nao_vazio() {
    let p = json!({"projectId": "p1", "title": "  ", "workspaceRoot": "/a", "defaultModelSelection": null,
        "scripts": [], "createdAt": "x", "updatedAt": "x"});
    assert!(decodificar_evento_de_projeto(&base("project.created", p)).is_err());
}
