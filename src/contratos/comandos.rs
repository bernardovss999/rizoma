use serde::{Deserialize, Serialize};

use super::{
    ChatAttachment,
    base::{
        CommandId, MessageId, NodeId, Patch, ProjectId, ProviderSessionId, RunId, RuntimeRequestId, ThreadId,
        TrimmedNonEmptyString,
    },
    execucao::{ApprovalDecision, CompletionWake},
};

/// O único motivo que o T3 aceita em `thread.unsettle` e `thread.unsnooze`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserReason {
    User,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuntimeMode {
    ApprovalRequired,
    AutoAcceptEdits,
    Auto,
    FullAccess,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InteractionMode {
    Default,
    Plan,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum DispatchMode {
    #[serde(rename = "defer_start")]
    DeferStart {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace_strategy: Option<serde_json::Value>,
    },
    #[serde(rename = "steer_active")]
    SteerActive { target_run_id: TrimmedNonEmptyString },
    #[serde(rename = "restart_active")]
    RestartActive { target_run_id: TrimmedNonEmptyString },
    #[serde(rename = "queue_after_active")]
    QueueAfterActive,
    #[serde(rename = "start_immediately")]
    StartImmediately,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSelection {
    pub instance_id: super::base::ProviderInstanceId,
    pub model: TrimmedNonEmptyString,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialMessage {
    pub message_id: MessageId,
    pub text: String,
    pub attachments: Vec<ChatAttachment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_seed: Option<TrimmedNonEmptyString>,
}

/// Subconjunto de comandos públicos usados pelo app desktop local, com os nomes wire do T3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum OrchestrationCommand {
    #[serde(rename = "thread.stop")]
    ThreadStop {
        command_id: CommandId,
        thread_id: ThreadId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stop_delegated_tasks: Option<bool>,
    },
    #[serde(rename = "thread.create")]
    ThreadCreate {
        command_id: CommandId,
        thread_id: ThreadId,
        project_id: ProjectId,
        title: TrimmedNonEmptyString,
        model_selection: ModelSelection,
        runtime_mode: RuntimeMode,
        interaction_mode: InteractionMode,
        branch: Option<TrimmedNonEmptyString>,
        worktree_path: Option<TrimmedNonEmptyString>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        initial_message: Option<InitialMessage>,
    },
    #[serde(rename = "thread.archive")]
    ThreadArchive {
        command_id: CommandId,
        thread_id: ThreadId,
    },
    #[serde(rename = "thread.unarchive")]
    ThreadUnarchive {
        command_id: CommandId,
        thread_id: ThreadId,
    },
    #[serde(rename = "thread.delete")]
    ThreadDelete {
        command_id: CommandId,
        thread_id: ThreadId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only_if_unused: Option<bool>,
    },
    #[serde(rename = "thread.metadata.update")]
    ThreadMetadataUpdate {
        command_id: CommandId,
        thread_id: ThreadId,
        #[serde(default, skip_serializing_if = "Patch::is_absent")]
        title: Patch<TrimmedNonEmptyString>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        regenerate_title: Option<bool>,
        #[serde(default, skip_serializing_if = "Patch::is_absent")]
        branch: Patch<TrimmedNonEmptyString>,
        #[serde(default, skip_serializing_if = "Patch::is_absent")]
        worktree_path: Patch<TrimmedNonEmptyString>,
    },
    #[serde(rename = "thread.runtime-mode.set")]
    ThreadRuntimeModeSet {
        command_id: CommandId,
        thread_id: ThreadId,
        runtime_mode: RuntimeMode,
    },
    #[serde(rename = "thread.interaction-mode.set")]
    ThreadInteractionModeSet {
        command_id: CommandId,
        thread_id: ThreadId,
        interaction_mode: InteractionMode,
    },
    #[serde(rename = "thread.model-selection.set")]
    ThreadModelSelectionSet {
        command_id: CommandId,
        thread_id: ThreadId,
        model_selection: ModelSelection,
    },
    #[serde(rename = "message.dispatch")]
    MessageDispatch {
        command_id: CommandId,
        thread_id: ThreadId,
        message_id: MessageId,
        text: String,
        attachments: Vec<ChatAttachment>,
        dispatch_mode: DispatchMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        context: Option<serde_json::Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model_selection: Option<ModelSelection>,
    },
    #[serde(rename = "thread.settle")]
    ThreadSettle {
        command_id: CommandId,
        thread_id: ThreadId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected_latest_run_id: Option<RunId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        settled_at: Option<String>,
    },
    #[serde(rename = "thread.unsettle")]
    ThreadUnsettle {
        command_id: CommandId,
        thread_id: ThreadId,
        reason: UserReason,
        #[serde(default, skip_serializing_if = "Patch::is_absent")]
        restore_unsettled_at: Patch<String>,
    },
    #[serde(rename = "thread.snooze")]
    ThreadSnooze {
        command_id: CommandId,
        thread_id: ThreadId,
        snoozed_until: String,
    },
    #[serde(rename = "thread.unsnooze")]
    ThreadUnsnooze {
        command_id: CommandId,
        thread_id: ThreadId,
        reason: UserReason,
    },
    #[serde(rename = "thread.pin")]
    ThreadPin {
        command_id: CommandId,
        thread_id: ThreadId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order_key: Option<TrimmedNonEmptyString>,
    },
    #[serde(rename = "thread.unpin")]
    ThreadUnpin {
        command_id: CommandId,
        thread_id: ThreadId,
    },
    #[serde(rename = "thread.pin.reorder")]
    ThreadPinReorder {
        command_id: CommandId,
        thread_id: ThreadId,
        order_key: TrimmedNonEmptyString,
    },
    #[serde(rename = "thread.visit")]
    ThreadVisit {
        command_id: CommandId,
        thread_id: ThreadId,
        visited_at: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opened: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        search_query: Option<String>,
    },
    #[serde(rename = "thread.mark-unread")]
    ThreadMarkUnread {
        command_id: CommandId,
        thread_id: ThreadId,
    },
    #[serde(rename = "provider-session.detach")]
    ProviderSessionDetach {
        command_id: CommandId,
        thread_id: ThreadId,
        provider_session_id: ProviderSessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    #[serde(rename = "subagent.stop")]
    SubagentStop {
        command_id: CommandId,
        thread_id: ThreadId,
        run_id: RunId,
        subagent_id: NodeId,
    },
    #[serde(rename = "run.interrupt")]
    RunInterrupt {
        command_id: CommandId,
        thread_id: ThreadId,
        run_id: RunId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hold_queue: Option<bool>,
    },
    #[serde(rename = "queued-message.promote-to-steer")]
    QueuedMessagePromoteToSteer {
        command_id: CommandId,
        thread_id: ThreadId,
        queued_run_id: RunId,
        target_run_id: RunId,
    },
    #[serde(rename = "queue.resume")]
    QueueResume {
        command_id: CommandId,
        thread_id: ThreadId,
    },
    #[serde(rename = "queued-run.start")]
    QueuedRunStart {
        command_id: CommandId,
        thread_id: ThreadId,
        run_id: RunId,
    },
    #[serde(rename = "queued-run.reorder")]
    QueuedRunReorder {
        command_id: CommandId,
        thread_id: ThreadId,
        run_id: RunId,
        before_run_id: Option<RunId>,
    },
    #[serde(rename = "queued-run.cancel")]
    QueuedRunCancel {
        command_id: CommandId,
        thread_id: ThreadId,
        run_id: RunId,
    },
    #[serde(rename = "queued-run.edit")]
    QueuedRunEdit {
        command_id: CommandId,
        thread_id: ThreadId,
        run_id: RunId,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attachments: Option<Vec<ChatAttachment>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        context: Option<serde_json::Value>,
    },
    #[serde(rename = "runtime-request.respond")]
    RuntimeRequestRespond {
        command_id: CommandId,
        thread_id: ThreadId,
        request_id: RuntimeRequestId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decision: Option<ApprovalDecision>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        feedback: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answers: Option<serde_json::Map<String, serde_json::Value>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attachments_by_question_id: Option<serde_json::Map<String, serde_json::Value>>,
    },
    #[serde(rename = "thread.user-input.dismiss")]
    ThreadUserInputDismiss {
        command_id: CommandId,
        thread_id: ThreadId,
        request_id: RuntimeRequestId,
    },
    #[serde(rename = "thread.fork")]
    ThreadFork {
        command_id: CommandId,
        source_thread_id: ThreadId,
        target_thread_id: ThreadId,
        source_point: serde_json::Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<TrimmedNonEmptyString>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        side_chat: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        created_at: Option<String>,
    },
    #[serde(rename = "delegated_task.request")]
    DelegatedTaskRequest {
        command_id: CommandId,
        parent_thread_id: ThreadId,
        parent_run_id: RunId,
        parent_node_id: NodeId,
        task: TrimmedNonEmptyString,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<TrimmedNonEmptyString>,
        model_selection: ModelSelection,
        runtime_mode: RuntimeMode,
        interaction_mode: InteractionMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        completion_wake: Option<CompletionWake>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        created_at: Option<String>,
    },
    #[serde(rename = "delegated_task.wake-policy")]
    DelegatedTaskWakePolicy {
        command_id: CommandId,
        parent_thread_id: ThreadId,
        task_id: NodeId,
        completion_wake: CompletionWake,
    },
    #[serde(rename = "delegated_task.completion-delivery.acknowledge")]
    DelegatedTaskCompletionDeliveryAcknowledge {
        command_id: CommandId,
        parent_thread_id: ThreadId,
        task_id: NodeId,
        observed_by_run_id: Option<RunId>,
    },
    #[serde(rename = "delegated_task.completion-delivery.dispose")]
    DelegatedTaskCompletionDeliveryDispose {
        command_id: CommandId,
        parent_thread_id: ThreadId,
        task_id: NodeId,
    },
    #[serde(rename = "checkpoint.rollback")]
    CheckpointRollback {
        command_id: CommandId,
        thread_id: ThreadId,
        scope_id: TrimmedNonEmptyString,
        checkpoint_id: TrimmedNonEmptyString,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aceita_comando_publico_e_rejeita_evento_interno_no_dispatch() {
        let public = serde_json::json!({
            "type":"checkpoint.rollback",
            "commandId":"rollback-1",
            "threadId":"thread-1",
            "scopeId":"scope-1",
            "checkpointId":"checkpoint-1"
        });
        let command: OrchestrationCommand = serde_json::from_value(public.clone()).unwrap();
        assert!(matches!(command, OrchestrationCommand::CheckpointRollback { .. }));
        assert_eq!(serde_json::to_value(command).unwrap(), public);

        let internal = serde_json::json!({
            "type":"checkpoint.rollback.fail",
            "commandId":"forged-rollback-failure",
            "threadId":"thread-1",
            "requestId":"rollback-1",
            "message":"Forged failure."
        });
        assert!(serde_json::from_value::<OrchestrationCommand>(internal).is_err());
    }

    #[test]
    fn message_dispatch_preserva_dispatch_mode_e_anexos() {
        let wire = serde_json::json!({
            "type":"message.dispatch",
            "commandId":"cmd-1",
            "threadId":"thread-1",
            "messageId":"message-1",
            "text":"Revise este arquivo",
            "attachments":[{
                "type":"file","id":"att-1","name":"notas.txt",
                "mimeType":"text/plain","sizeBytes":12
            }],
            "dispatchMode":{"type":"defer_start"}
        });
        let command: OrchestrationCommand = serde_json::from_value(wire.clone()).unwrap();
        assert!(matches!(command, OrchestrationCommand::MessageDispatch { .. }));
        assert_eq!(serde_json::to_value(command).unwrap(), wire);
    }

    #[test]
    fn metadata_update_mantem_semantica_de_ausente_e_null() {
        let update: OrchestrationCommand = serde_json::from_value(serde_json::json!({
            "type":"thread.metadata.update",
            "commandId":"cmd-1",
            "threadId":"thread-1",
            "branch":null,
            "title":"  Novo título  "
        })).unwrap();
        let encoded = serde_json::to_value(update).unwrap();
        assert!(encoded.get("worktreePath").is_none());
        assert_eq!(encoded["branch"], serde_json::Value::Null);
        assert_eq!(encoded["title"], "Novo título");
    }
}
