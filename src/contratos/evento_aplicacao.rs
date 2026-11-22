//! Eventos de projeto da aplicação (`packages/contracts/src/applicationEvent.ts`).
//! Parcial: identidade do repositório, scripts e ícone ficam como JSON; os eventos V2 de thread não entram aqui.
use super::base::{CommandId, EventId, Patch, ProjectId, TrimmedNonEmptyString};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const CLIENT_SURFACES: [&str; 4] = ["web", "desktop", "mobile", "cli"];
pub const THREAD_ENV_MODES: [&str; 2] = ["local", "worktree"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientOrigin {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<TrimmedNonEmptyString>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationEventMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deferred_turn: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_turn_id: Option<TrimmedNonEmptyString>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_item_id: Option<TrimmedNonEmptyString>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter_key: Option<TrimmedNonEmptyString>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<TrimmedNonEmptyString>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ingested_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<ClientOrigin>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCreatedPayload {
    pub project_id: ProjectId,
    pub title: TrimmedNonEmptyString,
    pub workspace_root: TrimmedNonEmptyString,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub repository_identity: Patch<Value>,
    pub default_model_selection: Option<super::comandos::ModelSelection>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub default_thread_env_mode: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub favicon_path: Patch<TrimmedNonEmptyString>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub project_icon: Patch<Value>,
    pub scripts: Vec<Value>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMetaUpdatedPayload {
    pub project_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<TrimmedNonEmptyString>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_root: Option<TrimmedNonEmptyString>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub repository_identity: Patch<Value>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub default_model_selection: Patch<super::comandos::ModelSelection>,
    /// Ausente deixa como está; `null` limpa a escolha do projeto.
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub default_thread_env_mode: Patch<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_pull: Option<bool>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub favicon_path: Patch<TrimmedNonEmptyString>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub project_icon: Patch<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scripts: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub pinned_at: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub archived_at: Patch<String>,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDeletedPayload {
    pub project_id: ProjectId,
    pub deleted_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ApplicationProjectBody {
    #[serde(rename = "project.created")]
    Created(ProjectCreatedPayload),
    #[serde(rename = "project.meta-updated")]
    MetaUpdated(ProjectMetaUpdatedPayload),
    #[serde(rename = "project.deleted")]
    Deleted(ProjectDeletedPayload),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationProjectEvent {
    pub sequence: u64,
    pub event_id: EventId,
    pub aggregate_kind: String,
    pub aggregate_id: ProjectId,
    pub occurred_at: String,
    pub command_id: Option<CommandId>,
    pub causation_event_id: Option<EventId>,
    pub correlation_id: Option<CommandId>,
    pub metadata: ApplicationEventMetadata,
    #[serde(flatten)]
    pub body: ApplicationProjectBody,
}

pub fn decodificar_evento_de_projeto(valor: &Value) -> Result<ApplicationProjectEvent, String> {
    let evento: ApplicationProjectEvent = serde_json::from_value(valor.clone()).map_err(|e| e.to_string())?;
    if evento.aggregate_kind != "project" {
        return Err("aggregateKind deve ser \"project\"".into());
    }
    let modo_ok = |m: &Patch<String>| match m {
        Patch::Value(v) => THREAD_ENV_MODES.contains(&v.as_str()),
        _ => true,
    };
    let modos_ok = match &evento.body {
        ApplicationProjectBody::Created(p) => modo_ok(&p.default_thread_env_mode),
        ApplicationProjectBody::MetaUpdated(p) => modo_ok(&p.default_thread_env_mode),
        ApplicationProjectBody::Deleted(_) => true,
    };
    if !modos_ok {
        return Err("defaultThreadEnvMode inválido".into());
    }
    if let Some(s) = evento.metadata.origin.as_ref().and_then(|o| o.surface.as_deref()) {
        if !CLIENT_SURFACES.contains(&s) {
            return Err("surface desconhecida".into());
        }
    }
    Ok(evento)
}
