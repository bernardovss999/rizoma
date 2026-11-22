// Aprovação delegada só aceita o tipo conhecido e descarta o comando que veio a mais.
use serde_json::json;

use crate::contratos::orquestrador::{
    decode_delegate_task_input, decode_delegate_task_result, decode_thread_wait_result,
};

#[test]
fn tarefa_delegada_aceita_aprovacao_conhecida() {
    let request = decode_delegate_task_input(&json!({
        "task": "Inspect the workspace and report the result.",
        "target": { "providerInstanceId": "claudeAgent", "model": "claude-sonnet-4-6" },
        "mode": "wait",
        "timeoutMs": 5000,
        "clientRequestId": "delegate-1",
        "runtimeMode": "inherit",
        "interactionMode": "inherit"
    }))
    .unwrap();
    assert_eq!(request["target"]["providerInstanceId"], "claudeAgent");

    let result = json!({
        "taskId": "node-task-1",
        "childThreadId": "thread-child-1",
        "childRunId": "run-child-1",
        "childNodeId": "node-task-1",
        "status": "completed",
        "workState": "result_available",
        "hasPendingChildRuns": false,
        "providerInstanceId": "claudeAgent",
        "model": "claude-sonnet-4-6",
        "summary": "Workspace inspected.",
        "resultContextTransferId": "context-transfer-result-1",
        "latestTerminalRunId": "run-child-1",
        "latestTerminalStatus": "completed",
        "latestTerminalSummary": "Workspace inspected.",
        "latestTerminalResultContextTransferId": "context-transfer-result-1",
        "hasPendingQuestion": false,
        "pendingApproval": null,
        "waitTimedOut": false
    });
    let decoded = decode_delegate_task_result(&result).unwrap();
    assert_eq!(decoded["status"], "completed");
    assert_eq!(decoded["summary"], "Workspace inspected.");
    assert!(decoded["pendingApproval"].is_null());

    let pending = json!({
        "requestId": "request-approval-1",
        "kind": "command",
        "runId": "run-child-1"
    });
    let mut with_input = result.clone();
    with_input["pendingApproval"] = json!({
        "requestId": "request-approval-1",
        "kind": "command",
        "runId": "run-child-1",
        "input": { "command": "private command" }
    });
    assert_eq!(
        decode_delegate_task_result(&with_input).unwrap()["pendingApproval"],
        pending
    );
    let mut bad = result.clone();
    bad["pendingApproval"] = json!({
        "requestId": "request-approval-1",
        "kind": "user_input",
        "runId": "run-child-1"
    });
    assert!(decode_delegate_task_result(&bad).is_err());
}

#[test]
fn espera_de_tarefa_aceita_o_next_de_outra_versao() {
    let next = "Completion wakes this thread, so end your turn. Do not wait on it or poll it.";
    let decoded = decode_thread_wait_result(&json!({
        "threadId": "thread-child-1",
        "runId": "run-child-1",
        "status": "running",
        "timedOut": true,
        "next": next
    }))
    .unwrap();
    assert_eq!(decoded["next"], next);
}
