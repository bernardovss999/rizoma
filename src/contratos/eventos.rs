use serde::{Deserialize, Serialize, de::Error as _};

use super::{
    ChatAttachment,
    base::{EventId, MessageId, ProjectId, ProviderInstanceId, ThreadId, TrimmedNonEmptyString},
    comandos::{InteractionMode, ModelSelection, RuntimeMode},
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadPayload {
    pub id: ThreadId,
    pub project_id: ProjectId,
    pub title: TrimmedNonEmptyString,
    pub provider_instance_id: ProviderInstanceId,
    pub model_selection: ModelSelection,
    pub runtime_mode: RuntimeMode,
    pub interaction_mode: InteractionMode,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub branch: Option<TrimmedNonEmptyString>,
    #[serde(default)]
    pub worktree_path: Option<TrimmedNonEmptyString>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationRole {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationMessage {
    pub id: MessageId,
    pub thread_id: ThreadId,
    pub role: ConversationRole,
    pub text: String,
    pub attachments: Vec<ChatAttachment>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnItem {
    pub id: TrimmedNonEmptyString,
    pub thread_id: ThreadId,
    #[serde(rename = "type")]
    pub item_type: String,
    pub status: TrimmedNonEmptyString,
    pub ordinal: u64,
    pub updated_at: String,
    #[serde(default)]
    pub message_id: Option<MessageId>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub streaming: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSessionDetachedPayload {
    pub provider_session_id: TrimmedNonEmptyString,
    pub detached_at: String,
}

/// Eventos persistidos mais usados pelo cliente desktop; o envelope mantém os nomes wire do T3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum OrchestrationEvent {
    #[serde(rename = "thread.created")]
    ThreadCreated {
        id: EventId,
        thread_id: ThreadId,
        occurred_at: String,
        payload: ThreadPayload,
    },
    #[serde(rename = "thread.metadata-updated")]
    ThreadMetadataUpdated {
        id: EventId,
        thread_id: ThreadId,
        occurred_at: String,
        payload: ThreadPayload,
    },
    #[serde(rename = "message.updated")]
    MessageUpdated {
        id: EventId,
        thread_id: ThreadId,
        occurred_at: String,
        payload: ConversationMessage,
    },
    #[serde(rename = "turn-item.updated")]
    TurnItemUpdated {
        id: EventId,
        thread_id: ThreadId,
        occurred_at: String,
        payload: TurnItem,
    },
    #[serde(rename = "provider-session.detached")]
    ProviderSessionDetached {
        id: EventId,
        thread_id: ThreadId,
        occurred_at: String,
        payload: ProviderSessionDetachedPayload,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum OrchestrationStreamItem {
    Event {
        sequence: u64,
        event: OrchestrationEvent,
    },
    UnknownEvent {
        sequence: u64,
        event_type: String,
    },
}

/// Lê eventos desconhecidos como itens descartáveis, mas não esconde payload quebrado de tipo conhecido.
pub fn decode_stream_items(
    value: serde_json::Value,
) -> Result<Vec<OrchestrationStreamItem>, serde_json::Error> {
    let items = value
        .as_array()
        .ok_or_else(|| serde_json::Error::custom("esperada uma lista de eventos"))?;
    let mut decoded = Vec::new();
    for item in items {
        let sequence = item
            .get("sequence")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| serde_json::Error::custom("sequence ausente ou negativa"))?;
        if item.get("kind").and_then(serde_json::Value::as_str) != Some("event") {
            return Err(serde_json::Error::custom("esperado kind=event"));
        }
        let event = item
            .get("event")
            .ok_or_else(|| serde_json::Error::custom("event ausente"))?;
        let event_type = event
            .get("type")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| serde_json::Error::custom("type do evento ausente"))?;
        if event_type == "turn-item.updated" {
            let item_type = event
                .get("payload")
                .and_then(|payload| payload.get("type"))
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| serde_json::Error::custom("type do item ausente"))?;
            if !known_turn_item_type(item_type) {
                decoded.push(OrchestrationStreamItem::UnknownEvent {
                    sequence,
                    event_type: event_type.to_owned(),
                });
                continue;
            }
            if item_type == "system_notice"
                && event
                    .get("payload")
                    .and_then(|payload| payload.get("message"))
                    .and_then(serde_json::Value::as_str)
                    .is_none()
            {
                return Err(serde_json::Error::custom(
                    "system_notice conhecido precisa de message",
                ));
            }
        }
        if !known_event_type(event_type) {
            decoded.push(OrchestrationStreamItem::UnknownEvent {
                sequence,
                event_type: event_type.to_owned(),
            });
            continue;
        }
        let decoded_event = serde_json::from_value::<OrchestrationEvent>(event.clone())?;
        decoded.push(OrchestrationStreamItem::Event {
            sequence,
            event: decoded_event,
        });
    }
    Ok(decoded)
}

fn known_event_type(value: &str) -> bool {
    matches!(
        value,
        "thread.created"
            | "thread.metadata-updated"
            | "message.updated"
            | "turn-item.updated"
            | "provider-session.detached"
    )
}

fn known_turn_item_type(value: &str) -> bool {
    matches!(
        value,
        "notification"
            | "user_message"
            | "assistant_message"
            | "reasoning"
            | "proposed_plan"
            | "todo_list"
            | "user_input_request"
            | "file_change"
            | "command_execution"
            | "file_search"
            | "web_search"
            | "approval_request"
            | "checkpoint"
            | "run_interrupt_request"
            | "run_interrupt_result"
            | "system_notice"
            | "error"
            | "compaction"
            | "handoff"
            | "fork"
            | "thread_created"
            | "subagent"
            | "dynamic_tool"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider_session_detached(id: &str, sequence: u64) -> serde_json::Value {
        serde_json::json!({
            "kind":"event",
            "sequence":sequence,
            "event":{
                "id":id,
                "type":"provider-session.detached",
                "threadId":"thread-1",
                "occurredAt":"2026-10-05T00:00:00.000Z",
                "payload":{
                    "providerSessionId":"provider-session-1",
                    "detachedAt":"2026-10-05T00:00:00.000Z"
                }
            }
        })
    }

    fn turn_item(id: &str, kind: &str, sequence: u64, extra: serde_json::Value) -> serde_json::Value {
        let mut payload = serde_json::json!({
            "id":id,
            "type":kind,
            "threadId":"thread-1",
            "runId":null,
            "nodeId":null,
            "providerThreadId":null,
            "providerTurnId":null,
            "nativeItemRef":null,
            "parentItemId":null,
            "ordinal":1,
            "status":"completed",
            "title":null,
            "startedAt":null,
            "completedAt":null,
            "updatedAt":"2026-10-05T00:00:00.000Z"
        });
        if let (Some(target), Some(source)) = (payload.as_object_mut(), extra.as_object()) {
            target.extend(source.clone());
        }
        serde_json::json!({
            "kind":"event",
            "sequence":sequence,
            "event":{
                "id":format!("event-{sequence}"),
                "type":"turn-item.updated",
                "threadId":"thread-1",
                "occurredAt":"2026-10-05T00:00:00.000Z",
                "payload":payload
            }
        })
    }

    #[test]
    fn evento_futuro_fica_descartavel_entre_eventos_conhecidos() {
        let mut future = provider_session_detached("event-2", 2);
        future["event"]["type"] = "run.from-a-future-server".into();
        let decoded = decode_stream_items(serde_json::json!([
            provider_session_detached("event-1", 1),
            future,
            provider_session_detached("event-3", 3)
        ])).unwrap();
        assert!(matches!(decoded[0], OrchestrationStreamItem::Event { .. }));
        assert_eq!(decoded[1], OrchestrationStreamItem::UnknownEvent {
            sequence: 2,
            event_type: "run.from-a-future-server".into()
        });
        assert!(matches!(decoded[2], OrchestrationStreamItem::Event { .. }));

        let mut broken = provider_session_detached("event-4", 4);
        broken["event"]["payload"] = serde_json::json!({});
        assert!(decode_stream_items(serde_json::json!([broken])).is_err());
    }

    #[test]
    fn tipo_futuro_de_turn_item_e_ignorado_e_payload_conhecido_incompleto_falha() {
        let decoded = decode_stream_items(serde_json::json!([
            turn_item("item-future", "hologram", 1, serde_json::json!({"beam":"ref-1"})),
            turn_item("item-known", "system_notice", 2, serde_json::json!({"message":"Hello"}))
        ])).unwrap();
        assert_eq!(decoded[0], OrchestrationStreamItem::UnknownEvent {
            sequence: 1,
            event_type: "turn-item.updated".into()
        });
        assert!(matches!(decoded[1], OrchestrationStreamItem::Event { .. }));
        let broken = turn_item("item-broken", "system_notice", 3, serde_json::json!({}));
        assert!(decode_stream_items(serde_json::json!([broken])).is_err());
    }

    #[test]
    fn mensagem_de_conversa_decodifica_e_serializa_com_chaves_t3() {
        let event = serde_json::json!({
            "id":"event-1",
            "type":"message.updated",
            "threadId":"thread-1",
            "occurredAt":"2026-10-05T00:00:00.000Z",
            "payload":{
                "id":"message-1",
                "threadId":"thread-1",
                "role":"assistant",
                "text":"Resposta",
                "attachments":[],
                "createdAt":"2026-10-05T00:00:00.000Z",
                "updatedAt":"2026-10-05T00:00:00.000Z",
                "creationSource":"server",
                "runId":null
            }
        });
        let decoded = decode_stream_items(serde_json::json!([{
            "kind":"event","sequence":1,"event":event
        }])).unwrap();
        let OrchestrationStreamItem::Event { event: OrchestrationEvent::MessageUpdated { payload, .. }, .. } = &decoded[0] else {
            panic!("esperava message.updated");
        };
        assert_eq!(payload.text, "Resposta");
        assert_eq!(serde_json::to_value(&payload.role).unwrap(), "assistant");
    }
}
