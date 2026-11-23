//! Estado de uma ação de controle de versão em andamento (T3
//! `packages/client-runtime/src/state/vcsAction.ts`, a parte de lógica; o gerente com átomos e a
//! chamada RPC são espelho do servidor).
//!
//! Começar uma ação, aplicar os eventos de progresso (início, fase, hook com última linha de
//! saída, fim, falha), filtrar eventos de outra ação ou pasta pelo id de transporte, consumir o
//! fluxo até o evento terminal, a chave do alvo (`JSON.stringify([ambiente, pasta])`) e os textos
//! traduzíveis ("Running source control action", "Running {hook}...").

use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

pub const VCS_ACTION_OPERATIONS: [&str; 9] = [
    "refresh_status",
    "run_change_request",
    "pull",
    "switch_ref",
    "create_ref",
    "create_worktree",
    "init",
    "publish_repository",
    "prepare_pull_request_thread",
];

pub const RUN_ACTION_LABEL: &str = "Running source control action";
pub const ACTION_FAILED_ERROR: &str = "Source control action failed.";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VcsActionState {
    pub is_running: bool,
    pub operation: Option<String>,
    pub action_id: Option<String>,
    pub action: Option<String>,
    pub current_label: Option<String>,
    pub current_phase_label: Option<String>,
    pub hook_name: Option<String>,
    pub last_output_line: Option<String>,
    pub phase_started_at_ms: Option<i64>,
    pub hook_started_at_ms: Option<i64>,
    pub error: Option<String>,
}

/// Evento de progresso (`GitActionProgressEvent`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgressEvent {
    pub action_id: String,
    pub cwd: String,
    pub action: String,
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventKind {
    ActionStarted,
    PhaseStarted { label: String },
    HookStarted { hook_name: String },
    HookOutput { text: String },
    HookFinished,
    ActionFinished { result: Value },
    ActionFailed { phase: Option<String>, message: String },
}

static NEXT_LOCAL_ACTION_ID: AtomicU64 = AtomicU64::new(0);

fn create_local_action_id() -> String {
    let n = NEXT_LOCAL_ACTION_ID.fetch_add(1, Ordering::SeqCst) + 1;
    format!("local-vcs-action:{n}")
}

pub fn begin_vcs_action_state(operation: &str, label: &str, action_id: Option<&str>, now_ms: i64) -> VcsActionState {
    VcsActionState {
        is_running: true,
        operation: Some(operation.to_string()),
        action_id: Some(action_id.map(str::to_string).unwrap_or_else(create_local_action_id)),
        current_label: Some(label.to_string()),
        current_phase_label: Some(label.to_string()),
        phase_started_at_ms: Some(now_ms),
        ..Default::default()
    }
}

fn hook_running_text(hook: &str) -> String {
    format!("Running {hook}...")
}

/// Rótulo do progresso traduzido: os rótulos deste módulo traduzem; os do servidor ficam como vêm.
pub fn vcs_action_label_text(state: &VcsActionState, resolve: &dyn Fn(&str, Option<&str>) -> String) -> Option<String> {
    let label = state.current_label.as_deref()?;
    if label == RUN_ACTION_LABEL {
        return Some(resolve(RUN_ACTION_LABEL, None));
    }
    if let Some(hook) = &state.hook_name {
        if label == hook_running_text(hook) {
            return Some(resolve("Running {hook}...", Some(hook)));
        }
    }
    Some(label.to_string())
}

pub fn vcs_action_error_text(state: &VcsActionState, resolve: &dyn Fn(&str, Option<&str>) -> String) -> Option<String> {
    match state.error.as_deref() {
        Some(ACTION_FAILED_ERROR) => Some(resolve(ACTION_FAILED_ERROR, None)),
        outro => outro.map(str::to_string),
    }
}

/// Os textos em pt-BR.
pub fn resolver_pt_br(msg: &str, hook: Option<&str>) -> String {
    match msg {
        RUN_ACTION_LABEL => "Executando a ação de controle de versão".into(),
        ACTION_FAILED_ERROR => "A ação de controle de versão falhou.".into(),
        "Running {hook}..." => format!("Executando {}...", hook.unwrap_or("")),
        outro => outro.replace("{hook}", hook.unwrap_or("")),
    }
}

/// Falha local: a mensagem do erro, ou a genérica quando não há.
pub fn fail_vcs_action_state(operation: &str, action_id: &str, error: Option<&str>) -> VcsActionState {
    VcsActionState {
        operation: Some(operation.to_string()),
        action_id: Some(action_id.to_string()),
        error: Some(error.unwrap_or(ACTION_FAILED_ERROR).to_string()),
        ..Default::default()
    }
}

pub fn vcs_action_target_key(environment_id: Option<&str>, cwd: Option<&str>) -> Option<String> {
    Some(serde_json::json!([environment_id?, cwd?]).to_string())
}

/// Erro de chave malformada (`VcsActionTargetKeyParseError`), com o tamanho da chave.
pub fn parse_vcs_action_target_key(key: &str) -> Result<(String, String), usize> {
    let erro = || key.encode_utf16().count();
    let v: Value = serde_json::from_str(key).map_err(|_| erro())?;
    match v.as_array().map(Vec::as_slice) {
        Some([Value::String(env), Value::String(cwd)]) if !env.trim().is_empty() => Ok((env.trim().to_string(), cwd.clone())),
        _ => Err(erro()),
    }
}

/// Id de transporte: o tamanho (UTF-16) da chave do alvo, `:`, a chave e o id da ação.
pub fn create_vcs_action_transport_id(environment_id: &str, cwd: &str, action_id: &str) -> String {
    let key = serde_json::json!([environment_id, cwd]).to_string();
    format!("{}:{key}{action_id}", key.encode_utf16().count())
}

/// Evento de outra ação ou pasta é descartado; o do alvo ganha o id local da ação.
pub fn normalize_vcs_action_progress_event(cwd: &str, transport_action_id: &str, action_id: &str, event: &ProgressEvent) -> Option<ProgressEvent> {
    if event.action_id != transport_action_id || event.cwd != cwd {
        return None;
    }
    Some(ProgressEvent { action_id: action_id.to_string(), ..event.clone() })
}

/// Como termina o consumo do fluxo de progresso.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FimDaAcao {
    Concluida(Value),
    /// `VcsActionRemoteFailureError` (só o tamanho da mensagem remota vai para o log).
    FalhaRemota { phase: Option<String>, remote_message_length: usize },
    /// `VcsActionMissingTerminalEventError`.
    SemEventoTerminal,
}

/// Consome os eventos (repassando os normalizados) até o fim; vale o último evento terminal.
pub fn consume_vcs_action_progress(events: impl IntoIterator<Item = ProgressEvent>, cwd: &str, transport_action_id: &str, action_id: &str, mut on_progress: impl FnMut(&ProgressEvent)) -> FimDaAcao {
    let mut terminal: Option<ProgressEvent> = None;
    for e in events {
        let Some(n) = normalize_vcs_action_progress_event(cwd, transport_action_id, action_id, &e) else { continue };
        if matches!(n.kind, EventKind::ActionFinished { .. } | EventKind::ActionFailed { .. }) {
            terminal = Some(n.clone());
        }
        on_progress(&n);
    }
    match terminal.map(|t| t.kind) {
        Some(EventKind::ActionFinished { result }) => FimDaAcao::Concluida(result),
        Some(EventKind::ActionFailed { phase, message }) => FimDaAcao::FalhaRemota { phase, remote_message_length: message.encode_utf16().count() },
        _ => FimDaAcao::SemEventoTerminal,
    }
}

pub fn apply_vcs_action_progress_event(current: &VcsActionState, event: &ProgressEvent, now_ms: i64) -> VcsActionState {
    if current.action_id.as_deref() != Some(event.action_id.as_str()) {
        return current.clone();
    }
    let mut s = VcsActionState {
        is_running: true,
        action_id: Some(event.action_id.clone()),
        action: Some(event.action.clone()),
        operation: Some("run_change_request".into()),
        error: None,
        ..current.clone()
    };
    match &event.kind {
        EventKind::ActionStarted => {
            s.phase_started_at_ms = Some(now_ms);
            s.hook_started_at_ms = None;
            s.hook_name = None;
            s.last_output_line = None;
        }
        EventKind::PhaseStarted { label } => {
            s.current_label = Some(label.clone());
            s.current_phase_label = Some(label.clone());
            s.phase_started_at_ms = Some(now_ms);
            s.hook_started_at_ms = None;
            s.hook_name = None;
            s.last_output_line = None;
        }
        EventKind::HookStarted { hook_name } => {
            s.current_label = Some(hook_running_text(hook_name));
            s.hook_name = Some(hook_name.clone());
            s.hook_started_at_ms = Some(now_ms);
            s.last_output_line = None;
        }
        EventKind::HookOutput { text } => s.last_output_line = Some(text.clone()),
        EventKind::HookFinished => {
            s.current_label = current.current_phase_label.clone();
            s.hook_name = None;
            s.hook_started_at_ms = None;
            s.last_output_line = None;
        }
        EventKind::ActionFinished { .. } => {}
        EventKind::ActionFailed { message, .. } => s.error = Some(message.clone()),
    }
    s
}
