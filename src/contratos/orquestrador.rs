//! Pedidos do MCP do orquestrador. Espelha `packages/contracts/src/orchestratorMcp.ts`.
//!
//! A aprovação pendente viaja só com o tipo conhecido. Campo extra do pedido some.
//! O texto `next` de outra versão fica como chegou.

use serde_json::{Map, Value};

const REQUEST_KINDS: &[&str] = &[
    "command",
    "file-read",
    "file-change",
    "mcp-elicitation",
    "permission",
];
const RUNTIME_MODES: &[&str] = &[
    "inherit",
    "approval-required",
    "auto-accept-edits",
    "auto",
    "full-access",
];
const INTERACTION_MODES: &[&str] = &["inherit", "default", "plan"];
const TASK_STATUSES: &[&str] = &[
    "queued",
    "starting",
    "running",
    "waiting",
    "completed",
    "failed",
    "cancelled",
    "interrupted",
];
const TERMINAL_STATUSES: &[&str] = &["completed", "failed", "cancelled", "interrupted"];

fn text(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|text| !text.is_empty())
}

fn target_ok(value: &Value) -> bool {
    let Some(object) = value.as_object() else { return false };
    text(object.get("providerInstanceId").unwrap_or(&Value::Null)).is_some()
        && object.get("model").map(|model| model.is_string() || model.is_null()).unwrap_or(true)
}

pub fn decode_delegate_task_input(value: &Value) -> Result<Value, String> {
    let object = value.as_object().ok_or("pedido não é objeto")?;
    if text(object.get("task").unwrap_or(&Value::Null)).is_none() {
        return Err("tarefa ausente".into());
    }
    if let Some(target) = object.get("target") {
        let parsed = if let Some(raw) = target.as_str() {
            serde_json::from_str::<Value>(raw).map_err(|_| "alvo em texto não é JSON".to_owned())?
        } else {
            target.clone()
        };
        if !target_ok(&parsed) {
            return Err("alvo inválido".into());
        }
    }
    if let Some(mode) = object.get("mode").and_then(Value::as_str) {
        if !matches!(mode, "async" | "wait") {
            return Err("modo inválido".into());
        }
    }
    if let Some(timeout) = object.get("timeoutMs") {
        if !timeout.is_number() {
            return Err("timeout inválido".into());
        }
    }
    if let Some(id) = object.get("clientRequestId").and_then(Value::as_str) {
        if id.trim().is_empty() || id.chars().count() > 256 {
            return Err("clientRequestId inválido".into());
        }
    }
    if let Some(mode) = object.get("runtimeMode").and_then(Value::as_str) {
        if !RUNTIME_MODES.contains(&mode) {
            return Err("runtimeMode inválido".into());
        }
    }
    if let Some(mode) = object.get("interactionMode").and_then(Value::as_str) {
        if !INTERACTION_MODES.contains(&mode) {
            return Err("interactionMode inválido".into());
        }
    }
    Ok(value.clone())
}

fn nullable_text(object: &Map<String, Value>, key: &str) -> Result<(), String> {
    match object.get(key) {
        Some(Value::Null) | Some(Value::String(_)) => Ok(()),
        Some(_) => Err(format!("{key} inválido")),
        None => Err(format!("{key} ausente")),
    }
}

pub fn decode_delegate_task_result(value: &Value) -> Result<Value, String> {
    let object = value.as_object().ok_or("resultado não é objeto")?;
    for key in ["taskId", "childNodeId", "providerInstanceId"] {
        if text(object.get(key).unwrap_or(&Value::Null)).is_none() {
            return Err(format!("{key} ausente"));
        }
    }
    nullable_text(object, "childThreadId")?;
    nullable_text(object, "childRunId")?;
    nullable_text(object, "model")?;
    nullable_text(object, "summary")?;
    nullable_text(object, "resultContextTransferId")?;
    nullable_text(object, "latestTerminalRunId")?;
    nullable_text(object, "latestTerminalSummary")?;
    nullable_text(object, "latestTerminalResultContextTransferId")?;
    let status = object.get("status").and_then(Value::as_str).ok_or("status ausente")?;
    if !TASK_STATUSES.contains(&status) {
        return Err("status inválido".into());
    }
    let work = object.get("workState").and_then(Value::as_str).ok_or("workState ausente")?;
    if !matches!(work, "working" | "waiting_for_children" | "result_available") {
        return Err("workState inválido".into());
    }
    for key in ["hasPendingChildRuns", "hasPendingQuestion", "waitTimedOut"] {
        if !object.get(key).and_then(Value::as_bool).is_some() {
            return Err(format!("{key} ausente"));
        }
    }
    match object.get("latestTerminalStatus") {
        Some(Value::Null) => {}
        Some(Value::String(status)) if TERMINAL_STATUSES.contains(&status.as_str()) => {}
        _ => return Err("latestTerminalStatus inválido".into()),
    }
    let pending = match object.get("pendingApproval") {
        Some(Value::Null) => Value::Null,
        Some(Value::Object(approval)) => {
            let kind = approval.get("kind").and_then(Value::as_str).unwrap_or("");
            if !REQUEST_KINDS.contains(&kind)
                || text(approval.get("requestId").unwrap_or(&Value::Null)).is_none()
                || text(approval.get("runId").unwrap_or(&Value::Null)).is_none()
            {
                return Err("pendingApproval inválido".into());
            }
            serde_json::json!({
                "requestId": approval.get("requestId").and_then(Value::as_str).unwrap_or(""),
                "kind": kind,
                "runId": approval.get("runId").and_then(Value::as_str).unwrap_or(""),
            })
        }
        _ => return Err("pendingApproval ausente".into()),
    };
    let mut kept = value.clone();
    kept["pendingApproval"] = pending;
    Ok(kept)
}

pub fn decode_thread_wait_result(value: &Value) -> Result<Value, String> {
    let object = value.as_object().ok_or("espera não é objeto")?;
    for key in ["threadId", "runId", "status"] {
        if text(object.get(key).unwrap_or(&Value::Null)).is_none() {
            return Err(format!("{key} ausente"));
        }
    }
    if !object.get("timedOut").and_then(Value::as_bool).is_some() {
        return Err("timedOut ausente".into());
    }
    if !object.get("next").and_then(Value::as_str).is_some() {
        return Err("next ausente".into());
    }
    Ok(value.clone())
}
