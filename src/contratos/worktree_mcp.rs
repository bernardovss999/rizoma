//! Handoff da worktree gerida (`worktreeMcp.ts`). O texto de continuação para em 120 mil caracteres.

use serde_json::{Map, Value};

const FAILURE_CODES: &[&str] = &[
    "capability_denied",
    "thread_not_found",
    "project_not_found",
    "already_in_worktree",
    "handoff_in_progress",
    "invalid_request",
    "operation_failed",
    "thread_credential_required",
];

fn trimmed(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    if text.is_empty() { None } else { Some(text.to_owned()) }
}

fn required(object: &Map<String, Value>, key: &str) -> Option<String> {
    trimmed(object.get(key)?)
}

pub struct HandoffInput {
    pub branch: String,
    pub base_ref: Option<String>,
    pub start_from_origin: Option<bool>,
    pub run_setup_script: Option<bool>,
    pub continuation_prompt: Option<String>,
}

pub fn decode_handoff_input(value: &Value) -> Option<HandoffInput> {
    let object = value.as_object()?;
    let continuation = match object.get("continuationPrompt") {
        None => None,
        Some(value) => {
            let text = trimmed(value)?;
            if text.chars().count() > 120_000 { return None; }
            Some(text)
        }
    };
    let base_ref = match object.get("baseRef") {
        None => None,
        Some(value) => Some(trimmed(value)?),
    };
    let start_from_origin = match object.get("startFromOrigin") {
        None => None,
        Some(Value::Bool(value)) => Some(*value),
        Some(_) => return None,
    };
    let run_setup_script = match object.get("runSetupScript") {
        None => None,
        Some(Value::Bool(value)) => Some(*value),
        Some(_) => return None,
    };
    Some(HandoffInput { branch: required(object, "branch")?, base_ref, start_from_origin, run_setup_script, continuation_prompt: continuation })
}

pub fn decode_failure_code(value: &Value) -> Option<String> {
    let code = required(value.as_object()?, "code")?;
    if FAILURE_CODES.contains(&code.as_str()) { Some(code) } else { None }
}

pub fn decode_setup_status(value: &Value) -> Option<&'static str> {
    match value.as_object()?.get("status")?.as_str()? {
        "started" => Some("started"),
        "no-script" => Some("no-script"),
        "skipped" => Some("skipped"),
        "failed" => Some("failed"),
        _ => None,
    }
}
