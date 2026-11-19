//! Tipos de execução do T3 (`orchestrationV2.ts`): runs, nós, subagentes e pedidos de runtime (aprovação e perguntas).
//!
//! Cada struct tipa os campos que o Rizoma lê e guarda o resto em `extra`, para que um servidor mais novo não perca
//! campos ao passar por aqui (ida e volta sem perda).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::base::{
    Patch,
    CheckpointScopeId, MessageId, NodeId, ProviderInstanceId, ProviderSessionId, RunId, RuntimeRequestId, ThreadId,
};
use super::comandos::ModelSelection;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Preparing,
    Queued,
    Starting,
    Running,
    Waiting,
    Completed,
    Interrupted,
    Failed,
    Cancelled,
    RolledBack,
}

impl RunStatus {
    /// O run ainda pode produzir trabalho (não terminou, não foi cancelado nem desfeito).
    pub fn ativo(self) -> bool {
        matches!(self, Self::Preparing | Self::Queued | Self::Starting | Self::Running | Self::Waiting)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeStatus {
    Idle,
    Pending,
    Running,
    Waiting,
    Completed,
    Interrupted,
    Failed,
    Cancelled,
    RolledBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    RootTurn,
    AssistantMessage,
    Reasoning,
    Plan,
    TodoList,
    ToolCall,
    ApprovalRequest,
    UserInputRequest,
    Subagent,
    Hook,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubagentStatus {
    Idle,
    Pending,
    Running,
    Waiting,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

impl SubagentStatus {
    pub fn ativo(self) -> bool {
        matches!(self, Self::Idle | Self::Pending | Self::Running | Self::Waiting)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    User,
    Agent,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubagentOrigin {
    ProviderNative,
    AppOwned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompletionWake {
    Always,
    SettledOnly,
}

/// `ProviderApprovalDecision` do T3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApprovalDecision {
    Accept,
    AcceptForSession,
    AcceptAlways,
    Decline,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: RunId,
    pub thread_id: ThreadId,
    pub ordinal: u64,
    pub provider_instance_id: ProviderInstanceId,
    pub model_selection: ModelSelection,
    pub user_message_id: MessageId,
    pub status: RunStatus,
    pub requested_at: String,
    #[serde(default)]
    pub root_node_id: Option<NodeId>,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub completed_at: Option<String>,
    /// Ausente, `null` explícito ou posição (mesma semântica de `Patch`).
    #[serde(default, skip_serializing_if = "Patch::is_absent")]
    pub queue_position: Patch<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_held: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegated_task_id: Option<NodeId>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionNode {
    pub id: NodeId,
    pub thread_id: ThreadId,
    pub run_id: Option<RunId>,
    pub parent_node_id: Option<NodeId>,
    pub root_node_id: NodeId,
    pub kind: NodeKind,
    pub status: NodeStatus,
    pub counts_for_run: bool,
    #[serde(default)]
    pub runtime_request_id: Option<RuntimeRequestId>,
    #[serde(default)]
    pub checkpoint_scope_id: Option<CheckpointScopeId>,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub completed_at: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subagent {
    pub id: NodeId,
    pub thread_id: ThreadId,
    pub run_id: Option<RunId>,
    pub parent_node_id: NodeId,
    pub origin: SubagentOrigin,
    pub created_by: Actor,
    pub driver: String,
    pub provider_instance_id: ProviderInstanceId,
    #[serde(default)]
    pub child_thread_id: Option<ThreadId>,
    pub prompt: String,
    pub title: Option<String>,
    pub model: Option<String>,
    pub status: SubagentStatus,
    pub result: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_wake: Option<CompletionWake>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancelled_run_id: Option<RunId>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeRequestStatus {
    Pending,
    Resolved,
    Expired,
    Cancelled,
}

/// Como a resposta chega ao provedor: sessão viva, nova mensagem, ou não retomável.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum ResponseCapability {
    Live {
        provider_session_id: ProviderSessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        supports_feedback: Option<bool>,
    },
    Message,
    NotResumable { reason: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeRequest {
    pub id: RuntimeRequestId,
    pub node_id: NodeId,
    /// `command`, `file-read`, `file-change`, `mcp-elicitation`, `permission`, `dynamic_tool_call`, `user_input`,
    /// `auth_refresh`; texto livre para aceitar tipos que um T3 mais novo acrescente.
    pub kind: String,
    pub status: RuntimeRequestStatus,
    pub response_capability: ResponseCapability,
    pub created_at: String,
    pub resolved_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<ApprovalDecision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<Map<String, Value>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip<T: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug>(wire: Value) -> T {
        let decoded: T = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(&decoded).unwrap(), wire);
        decoded
    }

    fn modelo() -> Value {
        serde_json::json!({"instanceId":"claude","model":"opus"})
    }

    #[test]
    fn subagente_decodifica_do_wire_e_preserva_campos_novos() {
        let s: Subagent = roundtrip(serde_json::json!({
            "id":"node-1","threadId":"thread-1","runId":"run-1","parentNodeId":"node-0",
            "origin":"provider_native","createdBy":"agent","driver":"claudeAgent",
            "providerInstanceId":"claude","childThreadId":null,
            "prompt":"Procure bugs","title":"Caçador","model":"opus","status":"running",
            "result":null,"startedAt":"2026-04-20T00:00:00.000Z","completedAt":null,
            "updatedAt":"2026-04-20T00:00:01.000Z","completionWake":"settled_only",
            "campoDeUmServidorMaisNovo":{"x":1}
        }));
        assert_eq!(s.status, SubagentStatus::Running);
        assert!(s.status.ativo());
        assert_eq!(s.completion_wake, Some(CompletionWake::SettledOnly));
        assert_eq!(s.extra["campoDeUmServidorMaisNovo"]["x"], 1);
    }

    #[test]
    fn status_de_subagente_desconhecido_e_rejeitado() {
        let wire = serde_json::json!({
            "id":"n","threadId":"t","runId":null,"parentNodeId":"p","origin":"app_owned","createdBy":"user",
            "driver":"codex","providerInstanceId":"codex","prompt":"x","title":null,"model":null,
            "status":"exploded","result":null,"startedAt":null,"completedAt":null,"updatedAt":"2026-04-20T00:00:00.000Z"
        });
        assert!(serde_json::from_value::<Subagent>(wire).is_err());
    }

    #[test]
    fn run_aceita_fila_com_posicao_nula_e_fila_ausente() {
        let base = serde_json::json!({
            "id":"run-1","threadId":"thread-1","ordinal":2,"providerInstanceId":"claude","modelSelection":modelo(),
            "userMessageId":"message-1","status":"queued","requestedAt":"2026-04-20T00:00:00.000Z",
            "rootNodeId":null,"startedAt":null,"completedAt":null
        });
        let sem_fila: Run = roundtrip(base.clone());
        assert_eq!(sem_fila.queue_position, Patch::Absent);
        assert!(sem_fila.status.ativo());
        assert!(!RunStatus::RolledBack.ativo());
        let mut com_fila = base;
        com_fila["queuePosition"] = Value::Null;
        com_fila["queueHeld"] = true.into();
        let r: Run = roundtrip(com_fila);
        assert_eq!(r.queue_position, Patch::Null);
    }

    #[test]
    fn pedido_de_aprovacao_e_pergunta_do_runtime() {
        let aprovacao: RuntimeRequest = roundtrip(serde_json::json!({
            "id":"req-1","nodeId":"node-1","kind":"command","status":"resolved",
            "responseCapability":{"type":"live","providerSessionId":"ps-1","supportsFeedback":true},
            "createdAt":"2026-04-20T00:00:00.000Z","resolvedAt":"2026-04-20T00:00:05.000Z",
            "decision":"acceptForSession","feedback":"pode"
        }));
        assert_eq!(aprovacao.decision, Some(ApprovalDecision::AcceptForSession));
        let pergunta: RuntimeRequest = roundtrip(serde_json::json!({
            "id":"req-2","nodeId":"node-2","kind":"user_input","status":"pending",
            "responseCapability":{"type":"not_resumable","reason":"sessão encerrada"},
            "createdAt":"2026-04-20T00:00:00.000Z","resolvedAt":null,
            "answers":{"q1":["a"],"q2":"b"}
        }));
        assert_eq!(pergunta.status, RuntimeRequestStatus::Pending);
        assert_eq!(pergunta.answers.as_ref().unwrap().len(), 2);
        assert!(serde_json::from_value::<ApprovalDecision>(serde_json::json!("accept_for_session")).is_err());
    }

    #[test]
    fn no_de_execucao_com_pedido_de_runtime() {
        let n: ExecutionNode = roundtrip(serde_json::json!({
            "id":"node-1","threadId":"thread-1","runId":"run-1","parentNodeId":null,"rootNodeId":"node-1",
            "kind":"user_input_request","status":"waiting","countsForRun":true,
            "runtimeRequestId":"req-2","checkpointScopeId":null,"startedAt":null,"completedAt":null,
            "providerThreadId":null
        }));
        assert_eq!(n.kind, NodeKind::UserInputRequest);
        assert_eq!(n.status, NodeStatus::Waiting);
    }
}
