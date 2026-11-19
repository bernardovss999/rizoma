//! Casos portados de `orchestrationV2.test.ts` e `rpc.test.ts` do T3 para comandos, eventos de execução,
//! subagentes e perguntas ao usuário.

use serde_json::{Value, json};

use super::{OrchestrationCommand, OrchestrationEvent, OrchestrationStreamItem, decode_stream_items};

fn ida_e_volta(wire: Value) -> OrchestrationCommand {
    let comando: OrchestrationCommand = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(&comando).unwrap(), wire);
    comando
}

#[test]
fn comandos_de_fila_e_interrupcao_fazem_ida_e_volta() {
    let casos = [
        json!({"type":"run.interrupt","commandId":"c1","threadId":"t1","runId":"r1","reason":"parar","holdQueue":true}),
        json!({"type":"queue.resume","commandId":"c2","threadId":"t1"}),
        json!({"type":"queued-run.start","commandId":"c3","threadId":"t1","runId":"r2"}),
        json!({"type":"queued-run.reorder","commandId":"c4","threadId":"t1","runId":"r2","beforeRunId":null}),
        json!({"type":"queued-run.cancel","commandId":"c5","threadId":"t1","runId":"r2"}),
        json!({"type":"queued-run.edit","commandId":"c6","threadId":"t1","runId":"r2","text":"novo","attachments":[]}),
        json!({"type":"queued-message.promote-to-steer","commandId":"c7","threadId":"t1","queuedRunId":"r2","targetRunId":"r1"}),
    ];
    for caso in casos {
        ida_e_volta(caso);
    }
}

#[test]
fn comandos_de_thread_usam_nomes_e_motivos_do_t3() {
    let casos = [
        json!({"type":"thread.settle","commandId":"c1","threadId":"t1","expectedLatestRunId":"r9"}),
        json!({"type":"thread.unsettle","commandId":"c1","threadId":"t1","reason":"user","restoreUnsettledAt":null}),
        json!({"type":"thread.snooze","commandId":"c1","threadId":"t1","snoozedUntil":"2026-04-20T00:00:00.000Z"}),
        json!({"type":"thread.unsnooze","commandId":"c1","threadId":"t1","reason":"user"}),
        json!({"type":"thread.pin","commandId":"c1","threadId":"t1","orderKey":"a0"}),
        json!({"type":"thread.unpin","commandId":"c1","threadId":"t1"}),
        json!({"type":"thread.pin.reorder","commandId":"c1","threadId":"t1","orderKey":"a1"}),
        json!({"type":"thread.visit","commandId":"c1","threadId":"t1","visitedAt":"2026-04-20T00:00:00.000Z","opened":true}),
        json!({"type":"thread.mark-unread","commandId":"c1","threadId":"t1"}),
        json!({"type":"provider-session.detach","commandId":"c1","threadId":"t1","providerSessionId":"ps1"}),
    ];
    for caso in casos {
        ida_e_volta(caso);
    }
    let motivo_errado = json!({"type":"thread.unsnooze","commandId":"c1","threadId":"t1","reason":"auto"});
    assert!(serde_json::from_value::<OrchestrationCommand>(motivo_errado).is_err());
}

#[test]
fn subagente_pergunta_e_aprovacao_como_comandos() {
    ida_e_volta(json!({"type":"subagent.stop","commandId":"c1","threadId":"t1","runId":"r1","subagentId":"n1"}));
    let resposta = ida_e_volta(json!({
        "type":"runtime-request.respond","commandId":"c2","threadId":"t1","requestId":"req1",
        "answers":{"q1":["a"]},"feedback":"obrigado"
    }));
    assert!(matches!(resposta, OrchestrationCommand::RuntimeRequestRespond { decision: None, .. }));
    ida_e_volta(json!({"type":"runtime-request.respond","commandId":"c3","threadId":"t1","requestId":"req1","decision":"acceptAlways"}));
    ida_e_volta(json!({"type":"thread.user-input.dismiss","commandId":"c4","threadId":"t1","requestId":"req1"}));
    let decisao_invalida = json!({"type":"runtime-request.respond","commandId":"c3","threadId":"t1","requestId":"req1","decision":"allow"});
    assert!(serde_json::from_value::<OrchestrationCommand>(decisao_invalida).is_err());
}

#[test]
fn tarefa_delegada_e_fork() {
    ida_e_volta(json!({
        "type":"delegated_task.request","commandId":"c1","parentThreadId":"t1","parentRunId":"r1","parentNodeId":"n1",
        "task":"Revise o diff","modelSelection":{"instanceId":"claude","model":"opus"},
        "runtimeMode":"approval-required","interactionMode":"default","completionWake":"always"
    }));
    ida_e_volta(json!({"type":"delegated_task.wake-policy","commandId":"c2","parentThreadId":"t1","taskId":"n2","completionWake":"settled_only"}));
    ida_e_volta(json!({"type":"delegated_task.completion-delivery.acknowledge","commandId":"c3","parentThreadId":"t1","taskId":"n2","observedByRunId":null}));
    ida_e_volta(json!({"type":"delegated_task.completion-delivery.dispose","commandId":"c4","parentThreadId":"t1","taskId":"n2"}));
    ida_e_volta(json!({
        "type":"thread.fork","commandId":"c5","sourceThreadId":"t1","targetThreadId":"t2",
        "sourcePoint":{"type":"latest_stable"},"sideChat":true
    }));
}

#[test]
fn comandos_internos_do_servidor_nao_passam_como_publicos() {
    for tipo in ["prepared-run.release", "prepared-run.fail", "runtime-request.delivery.fail", "thread.interrupt.unresponsive"] {
        let wire = json!({"type":tipo,"commandId":"x","threadId":"t1","runId":"r1"});
        assert!(serde_json::from_value::<OrchestrationCommand>(wire).is_err(), "{tipo}");
    }
}

fn evento(sequence: u64, tipo: &str, payload: Value) -> Value {
    json!({"kind":"event","sequence":sequence,"event":{
        "id":format!("e{sequence}"),"type":tipo,"threadId":"t1","runId":"r1","nodeId":"n1",
        "occurredAt":"2026-04-20T00:00:00.000Z","payload":payload
    }})
}

#[test]
fn eventos_de_execucao_decodificam_e_mantem_run_e_no() {
    let subagente = json!({
        "id":"n1","threadId":"t1","runId":"r1","parentNodeId":"n0","origin":"provider_native","createdBy":"agent",
        "driver":"claudeAgent","providerInstanceId":"claude","prompt":"x","title":null,"model":null,
        "status":"completed","result":"ok","startedAt":null,"completedAt":"2026-04-20T00:00:03.000Z",
        "updatedAt":"2026-04-20T00:00:03.000Z"
    });
    let pedido = json!({
        "id":"req1","nodeId":"n1","kind":"user_input","status":"pending",
        "responseCapability":{"type":"message"},"createdAt":"2026-04-20T00:00:00.000Z","resolvedAt":null
    });
    let itens = decode_stream_items(json!([
        evento(1, "subagent.updated", subagente),
        evento(2, "runtime-request.updated", pedido),
        evento(3, "thread.archived", json!({"id":"t1"})),
        evento(4, "run-attempt.updated", json!({"id":"a1"})),
    ]))
    .unwrap();
    assert_eq!(itens.len(), 4);
    for item in &itens {
        assert!(matches!(item, OrchestrationStreamItem::Event { .. }), "{item:?}");
    }
    let OrchestrationStreamItem::Event { event: OrchestrationEvent::SubagentUpdated { run_id, node_id, payload, .. }, .. } = &itens[0] else {
        panic!("esperava subagent.updated");
    };
    assert_eq!(run_id.as_ref().unwrap().as_str(), "r1");
    assert_eq!(node_id.as_ref().unwrap().as_str(), "n1");
    assert_eq!(payload.result.as_deref(), Some("ok"));
    // ida e volta sem perder o `runId`/`nodeId` do envelope.
    let de_volta = serde_json::to_value(&itens[0]).unwrap();
    assert_eq!(de_volta["event"]["runId"], "r1");
}

#[test]
fn payload_quebrado_de_evento_de_execucao_nao_e_engolido() {
    let sem_status = json!({"id":"req1","nodeId":"n1","kind":"command"});
    assert!(decode_stream_items(json!([evento(1, "runtime-request.updated", sem_status)])).is_err());
    let futuro = decode_stream_items(json!([evento(2, "run.teletransportado", json!({}))])).unwrap();
    assert!(matches!(futuro[0], OrchestrationStreamItem::UnknownEvent { sequence: 2, .. }));
}
