use serde::{Deserialize, Serialize};

use super::{
    
    base::{
        CommandId, MessageId, NodeId, ProjectId, ProviderSessionId, RunId, RuntimeRequestId, ThreadId,
        
    },
    execucao::{},
};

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
