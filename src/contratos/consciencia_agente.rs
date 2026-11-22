//! Consciência do agente (`packages/shared/src/agentAwareness.ts`).
//! O trabalho de fundo que segura o fim do turno vem de `orchestrationV2PendingBackgroundWork.ts`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackgroundTask {
    pub task_id: String,
    pub kind: String,
    pub awaited: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubagentRequest {
    pub updated_at: String,
    pub waits_for_input: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadAwarenessInput {
    pub id: String,
    pub title: String,
    pub model: String,
    pub status: String,
    pub activity_status: Option<String>,
    pub relationship: Option<String>,
    pub side_chat: bool,
    pub creation_source: Option<String>,
    pub pending_kind: Option<String>,
    pub pending_user_only: bool,
    pub settled: bool,
    pub stop_requested: bool,
    pub background_wake: bool,
    pub tasks: Vec<BackgroundTask>,
    pub updated_at: String,
    pub subagent: Option<SubagentRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentAwareness {
    pub environment_id: String,
    pub thread_id: String,
    pub project_title: String,
    pub thread_title: String,
    pub phase: String,
    pub headline: String,
    pub detail: Option<String>,
    pub model_title: String,
    pub updated_at: String,
    pub deep_link: String,
}

pub fn turn_item_can_change_user_wait(kind: &str) -> bool {
    matches!(kind, "secret_request" | "link_request" | "user_message")
}

pub fn subagent_awaits_user(thread: &ThreadAwarenessInput) -> bool {
    let Some(kind) = thread.pending_kind.as_deref() else {
        return false;
    };
    kind != "auth_refresh"
        && (kind != "user_input" || thread.pending_user_only)
        && thread.relationship.as_deref() == Some("subagent")
        && !is_provider_native_subagent(thread)
        && thread.activity_status.is_some()
}

pub fn project_thread_awareness(
    environment_id: &str,
    project_title: &str,
    thread: &ThreadAwarenessInput,
) -> Option<AgentAwareness> {
    if !is_listed(thread) {
        return None;
    }
    let phase = resolve_phase(thread)?;
    if phase == "completed" && thread.stop_requested {
        return None;
    }
    let run_status = thread.activity_status.as_deref().unwrap_or(thread.status.as_str());
    if thread.settled
        && (phase == "completed" || phase == "failed" || (phase == "running" && run_status == "completed"))
        && !background_work_holds(&thread.tasks)
    {
        return None;
    }
    let detail = match phase {
        "completed" => Some("Review the completed task.".to_owned()),
        "failed" => Some("The agent run failed.".to_owned()),
        _ => None,
    };
    let updated_at = match &thread.subagent {
        Some(child) if child.updated_at > thread.updated_at => child.updated_at.clone(),
        _ => thread.updated_at.clone(),
    };
    Some(AgentAwareness {
        environment_id: environment_id.to_owned(),
        thread_id: thread.id.clone(),
        project_title: project_title.to_owned(),
        thread_title: thread.title.clone(),
        headline: headline(phase).to_owned(),
        phase: phase.to_owned(),
        detail,
        model_title: thread.model.clone(),
        updated_at,
        deep_link: format!(
            "/threads/{}/{}",
            encode_uri_component(environment_id),
            encode_uri_component(&thread.id)
        ),
    })
}

pub fn background_work_holds(tasks: &[BackgroundTask]) -> bool {
    tasks.iter().any(|task| task.awaited || matches!(task.kind.as_str(), "subagent" | "background_task"))
}

pub fn monitor_holds_wake(thread: &ThreadAwarenessInput) -> bool {
    thread.background_wake
        && thread.tasks.iter().any(|task| task.kind == "monitor" && !task.task_id.starts_with("pull-request-watch:"))
}

fn resolve_phase(thread: &ThreadAwarenessInput) -> Option<&'static str> {
    if thread.pending_kind.as_deref() == Some("user_input") {
        return Some("waiting_for_input");
    }
    if thread.pending_kind.as_ref().is_some_and(|kind| kind != "auth_refresh") {
        return Some("waiting_for_approval");
    }
    if let Some(child) = &thread.subagent {
        return Some(if child.waits_for_input { "waiting_for_input" } else { "waiting_for_approval" });
    }
    match thread.activity_status.as_deref().unwrap_or(thread.status.as_str()) {
        "preparing" | "starting" => Some("starting"),
        "running" | "waiting" => Some("running"),
        "completed" => Some(if background_work_holds(&thread.tasks) || monitor_holds_wake(thread) { "running" } else { "completed" }),
        "failed" => Some("failed"),
        "idle" | "queued" | "interrupted" | "cancelled" | "rolled_back" => None,
        _ => None,
    }
}

fn is_listed(thread: &ThreadAwarenessInput) -> bool {
    thread.relationship.as_deref() != Some("subagent") && !thread.side_chat
}

fn is_provider_native_subagent(thread: &ThreadAwarenessInput) -> bool {
    thread.relationship.as_deref() == Some("subagent") && thread.creation_source.as_deref() == Some("provider")
}

fn headline(phase: &str) -> &'static str {
    match phase {
        "starting" => "Starting agent",
        "running" => "Agent is working",
        "waiting_for_approval" => "Approval needed",
        "waiting_for_input" => "Waiting for input",
        "completed" => "Agent finished",
        "failed" => "Agent failed",
        _ => "Update delayed",
    }
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::new();
    for char in value.chars() {
        if char.is_ascii_alphanumeric() || matches!(char, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')') {
            out.push(char);
        } else {
            let mut buf = [0; 4];
            for byte in char.encode_utf8(&mut buf).as_bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    out
}
