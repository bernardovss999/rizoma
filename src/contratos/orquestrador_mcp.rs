//! Decodificação dos pedidos MCP do orquestrador que o teste do T3 trava (`orchestratorMcp.ts`).
//! O campo `input` de uma aprovação pendente sai. `user_input` não é kind. `next` aceita qualquer texto.
//! `target` pode chegar como objeto ou como JSON dentro de string.

use serde_json::{Map, Value};

const REQUEST_KINDS: &[&str] = &["command", "file-read", "file-change", "mcp-elicitation", "permission"];
const TASK_STATUSES: &[&str] = &["queued", "starting", "running", "waiting", "completed", "failed", "cancelled", "interrupted"];
const TERMINAL_STATUSES: &[&str] = &["completed", "failed", "cancelled", "interrupted"];
const WORK_STATES: &[&str] = &["working", "waiting_for_children", "result_available"];
const RUN_STATUSES: &[&str] = &["preparing", "queued", "starting", "running", "waiting", "completed", "interrupted", "failed", "cancelled", "rolled_back", "idle"];
const RUNTIME_MODES: &[&str] = &["inherit", "approval-required", "auto-accept-edits", "auto", "full-access"];
const INTERACTION_MODES: &[&str] = &["inherit", "default", "plan"];

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn required_text(object: &Map<String, Value>, key: &str) -> Option<String> {
    let value = text(object.get(key)?)?;
    if value.trim().is_empty() { None } else { Some(value) }
}

fn nullable_text(object: &Map<String, Value>, key: &str) -> Option<Option<String>> {
    match object.get(key)? {
        Value::Null => Some(None),
        Value::String(value) => Some(Some(value.clone())),
        _ => None,
    }
}

pub struct DelegateTaskInput {
    pub task: String,
    pub target_provider: Option<String>,
    pub target_model: Option<String>,
    pub mode: Option<String>,
    pub timeout_ms: Option<f64>,
    pub client_request_id: Option<String>,
    pub runtime_mode: Option<String>,
    pub interaction_mode: Option<String>,
}

fn decode_target(value: &Value) -> Option<Value> {
    match value {
        Value::Object(_) => Some(value.clone()),
        Value::String(text) => serde_json::from_str(text).ok(),
        _ => None,
    }
}

pub fn decode_delegate_task_input(value: &Value) -> Option<DelegateTaskInput> {
    let object = value.as_object()?;
    let task = required_text(object, "task")?;
    if task.chars().count() > 120_000 { return None; }
    let (target_provider, target_model) = if let Some(raw) = object.get("target") {
        let target = decode_target(raw)?.as_object()?.clone();
        (target.get("providerInstanceId").and_then(text), target.get("model").and_then(text))
    } else {
        (None, None)
    };
    let mode = object.get("mode").and_then(text);
    if mode.as_deref().is_some_and(|mode| mode != "async" && mode != "wait") { return None; }
    let timeout_ms = match object.get("timeoutMs") {
        None => None,
        Some(Value::Number(number)) => number.as_f64().filter(|value| value.is_finite()),
        _ => return None,
    };
    let runtime_mode = object.get("runtimeMode").and_then(text);
    if runtime_mode.as_deref().is_some_and(|mode| !RUNTIME_MODES.contains(&mode)) { return None; }
    let interaction_mode = object.get("interactionMode").and_then(text);
    if interaction_mode.as_deref().is_some_and(|mode| !INTERACTION_MODES.contains(&mode)) { return None; }
    Some(DelegateTaskInput {
        task,
        target_provider,
        target_model,
        mode,
        timeout_ms,
        client_request_id: object.get("clientRequestId").and_then(text),
        runtime_mode,
        interaction_mode,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingApproval {
    pub request_id: String,
    pub kind: String,
    pub run_id: String,
}

pub struct DelegateTaskResult {
    pub status: String,
    pub summary: Option<String>,
    pub pending_approval: Option<PendingApproval>,
}

pub fn decode_delegate_task_result(value: &Value) -> Option<DelegateTaskResult> {
    let object = value.as_object()?;
    let status = required_text(object, "status")?;
    if !TASK_STATUSES.contains(&status.as_str()) { return None; }
    let work = required_text(object, "workState")?;
    if !WORK_STATES.contains(&work.as_str()) { return None; }
    if !object.get("hasPendingChildRuns")?.is_boolean() || !object.get("hasPendingQuestion")?.is_boolean() || !object.get("waitTimedOut")?.is_boolean() {
        return None;
    }
    let terminal = nullable_text(object, "latestTerminalStatus")?;
    if terminal.as_deref().is_some_and(|status| !TERMINAL_STATUSES.contains(&status)) { return None; }
    let pending = match object.get("pendingApproval")? {
        Value::Null => None,
        Value::Object(approval) => {
            let kind = text(approval.get("kind")?)?;
            if !REQUEST_KINDS.contains(&kind.as_str()) { return None; }
            Some(PendingApproval {
                request_id: text(approval.get("requestId")?)?,
                kind,
                run_id: text(approval.get("runId")?)?,
            })
        }
        _ => return None,
    };
    Some(DelegateTaskResult { status, summary: nullable_text(object, "summary")?, pending_approval: pending })
}

pub struct ThreadWaitResult {
    pub next: Option<String>,
    pub status: String,
    pub timed_out: bool,
}

pub fn decode_thread_wait_result(value: &Value) -> Option<ThreadWaitResult> {
    let object = value.as_object()?;
    let status = required_text(object, "status")?;
    if !RUN_STATUSES.contains(&status.as_str()) { return None; }
    Some(ThreadWaitResult {
        next: object.get("next").and_then(text),
        status,
        timed_out: object.get("timedOut")?.as_bool()?,
    })
}
