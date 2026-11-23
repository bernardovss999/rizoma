//! Entrada de turno e estado de login do provedor.
//! Espelha `provider.ts` e `providerSetup.ts`.

use serde_json::{Map, Value};

use super::anexos::{ChatAttachment, provider_attachment_limit_error};

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderSendTurn {
    pub thread_id: String,
    pub attachments: Vec<ChatAttachment>,
    /// Recuperação interna: turno vazio só para adaptadores que continuam sem prompt.
    pub continuation: Option<bool>,
    /// Texto aparado, não vazio, até `PROVIDER_SEND_TURN_MAX_INPUT_CHARS`.
    pub input: Option<String>,
    /// `ModelSelection` como veio (instanceId, model, options).
    pub model_selection: Option<Value>,
    /// `ProviderInteractionMode`: "default" ou "plan".
    pub interaction_mode: Option<String>,
}

/// `PROVIDER_SEND_TURN_MAX_INPUT_CHARS`.
pub const PROVIDER_SEND_TURN_MAX_INPUT_CHARS: usize = 120_000;

pub fn decode_provider_send_turn(value: &Value) -> Result<ProviderSendTurn, String> {
    let thread_id = value
        .get("threadId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .ok_or("threadId inválido")?
        .to_owned();
    let mut attachments = Vec::new();
    if let Some(raw) = value.get("attachments") {
        let list = raw.as_array().ok_or("attachments não é lista")?;
        for item in list {
            let attachment = serde_json::from_value(item.clone()).map_err(|err| err.to_string())?;
            attachments.push(attachment);
        }
        if let Some(limit) = provider_attachment_limit_error(&attachments) {
            return Err(limit.to_owned());
        }
    }
    let continuation = match value.get("continuation") {
        None => None,
        Some(v) => Some(v.as_bool().ok_or("continuation não é booleano")?),
    };
    let input = match value.get("input") {
        None => None,
        Some(v) => {
            let t = v.as_str().ok_or("input não é texto")?.trim();
            if t.is_empty() {
                return Err("input vazio".into());
            }
            if t.encode_utf16().count() > PROVIDER_SEND_TURN_MAX_INPUT_CHARS {
                return Err(format!("input passa de {PROVIDER_SEND_TURN_MAX_INPUT_CHARS} caracteres"));
            }
            Some(t.to_owned())
        }
    };
    let model_selection = match value.get("modelSelection") {
        None => None,
        Some(v) => {
            let ok = v.get("instanceId").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty()) && v.get("model").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty());
            if !ok {
                return Err("modelSelection inválido".into());
            }
            Some(v.clone())
        }
    };
    let interaction_mode = match value.get("interactionMode") {
        None => None,
        Some(v) => match v.as_str() {
            Some(m @ ("default" | "plan")) => Some(m.to_owned()),
            _ => return Err("interactionMode inválido".into()),
        },
    };
    Ok(ProviderSendTurn { thread_id, attachments, continuation, input, model_selection, interaction_mode })
}

/// `ProviderUploadFeedbackInput`: threadId e um motivo opcional aparado.
pub fn decode_provider_upload_feedback_input(value: &Value) -> Result<(String, Option<String>), String> {
    let thread_id = value.get("threadId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or("threadId inválido")?.to_owned();
    let reason = match value.get("reason") {
        None => None,
        Some(v) => Some(v.as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or("reason inválido")?.to_owned()),
    };
    Ok((thread_id, reason))
}

/// `ProviderUploadFeedbackResult`: o id do feedback, aparado e não vazio.
pub fn decode_provider_upload_feedback_result(value: &Value) -> Result<String, String> {
    value.get("feedbackId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).ok_or_else(|| "feedbackId inválido".into())
}

/// A causa fica no campo. A mensagem estável não repete o texto do provedor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderUploadFeedbackError {
    pub thread_id: String,
    cause: String,
}

impl ProviderUploadFeedbackError {
    pub fn new(thread_id: impl Into<String>, cause: impl Into<String>) -> Self {
        Self { thread_id: thread_id.into(), cause: cause.into() }
    }

    pub fn cause(&self) -> &str {
        &self.cause
    }

    pub fn message(&self) -> String {
        format!("Failed to upload feedback for thread {}.", self.thread_id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthMethod {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderAuthState {
    pub instance_id: String,
    pub phase: String,
    pub flow_id: Option<String>,
    pub authorization_url: Option<String>,
    pub expires_at: Option<String>,
    pub message: Option<String>,
    pub methods: Option<Vec<AuthMethod>>,
    pub interaction: Option<Value>,
    pub credential_owner: Option<String>,
}

const PHASES: &[&str] = &[
    "idle", "starting", "waiting", "verifying", "succeeded", "failed", "cancelled",
];
const METHOD_TYPES: &[&str] = &["agent", "terminal", "credentials"];

fn trimmed_id(value: &str, max: usize) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > max { None } else { Some(value.to_owned()) }
}

fn instance_id_ok(value: &str) -> bool {
    let value = value.trim();
    let mut chars = value.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
        && value.chars().count() <= 64
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn sign_in_url_ok(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 16_384 {
        return false;
    }
    let bytes = value.as_bytes();
    let starts = |prefix: &[u8]| {
        bytes.len() >= prefix.len() && bytes[..prefix.len()].eq_ignore_ascii_case(prefix)
    };
    starts(b"https://") || starts(b"http://")
}

fn required_null_or_string(object: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    match object.get(key) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        _ => Err(format!("{key} ausente ou inválido")),
    }
}

fn decode_method(value: &Value) -> Option<AuthMethod> {
    let id = trimmed_id(value.get("id")?.as_str()?, 128)?;
    let name = trimmed_id(value.get("name")?.as_str()?, usize::MAX)?;
    let description = match value.get("description")? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        _ => return None,
    };
    let kind = value.get("type")?.as_str()?;
    if !METHOD_TYPES.contains(&kind) {
        return None;
    }
    Some(AuthMethod { id, name, description, kind: kind.to_owned() })
}

fn decode_interaction(value: &Value) -> Option<Value> {
    if value.is_null() {
        return Some(Value::Null);
    }
    let kind = value.get("type")?.as_str()?;
    let id = trimmed_id(value.get("id")?.as_str()?, 128)?;
    match kind {
        "browser" => {
            let url = value.get("url")?.as_str()?;
            if !sign_in_url_ok(url) || !value.get("requiresConsent")?.is_boolean() {
                return None;
            }
            Some(serde_json::json!({"type": "browser", "id": id, "url": url.trim(), "requiresConsent": value.get("requiresConsent")?.as_bool()?}))
        }
        "deviceCode" => {
            let url = value.get("url")?.as_str()?;
            let code = trimmed_id(value.get("userCode")?.as_str()?, 256)?;
            if !sign_in_url_ok(url) {
                return None;
            }
            Some(serde_json::json!({"type": "deviceCode", "id": id, "url": url.trim(), "userCode": code}))
        }
        _ => None,
    }
}

pub fn decode_provider_auth_state(value: &Value) -> Result<ProviderAuthState, String> {
    let object = value.as_object().ok_or("estado de login não é objeto")?;
    let instance_id = object.get("instanceId").and_then(Value::as_str).ok_or("instanceId ausente")?;
    if !instance_id_ok(instance_id) {
        return Err("instanceId inválido".into());
    }
    let phase = object.get("phase").and_then(Value::as_str).ok_or("phase ausente")?;
    if !PHASES.contains(&phase) {
        return Err("phase inválida".into());
    }
    let flow_id = match required_null_or_string(object, "flowId")? {
        Some(text) => Some(trimmed_id(&text, 128).ok_or("flowId inválido")?),
        None => None,
    };
    let authorization_url = match object.get("authorizationUrl") {
        Some(Value::Null) => None,
        Some(Value::String(url)) if sign_in_url_ok(url) => Some(url.trim().to_owned()),
        _ => return Err("authorizationUrl inválida".into()),
    };
    let expires_at = required_null_or_string(object, "expiresAt")?;
    let message = required_null_or_string(object, "message")?;
    let methods = match object.get("methods") {
        None => None,
        Some(Value::Array(items)) => {
            let methods: Vec<_> = items.iter().filter_map(decode_method).collect();
            if methods.len() > 32 {
                return Err("methods demais".into());
            }
            Some(methods)
        }
        Some(_) => return Err("methods inválido".into()),
    };
    let interaction = match object.get("interaction") {
        None => None,
        Some(raw) => decode_interaction(raw),
    };
    let credential_owner = match object.get("credentialOwner").and_then(Value::as_str) {
        Some("provider" | "t3") => object.get("credentialOwner").and_then(Value::as_str).map(str::to_owned),
        _ => None,
    };
    Ok(ProviderAuthState {
        instance_id: instance_id.trim().to_owned(),
        phase: phase.to_owned(),
        flow_id,
        authorization_url,
        expires_at,
        message,
        methods,
        interaction,
        credential_owner,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn image(kind: &str, bytes: u64) -> Value {
        json!({
            "type": kind,
            "id": "image",
            "name": "image.png",
            "mimeType": "image/png",
            "sizeBytes": bytes,
        })
    }

    #[test]
    fn oito_imagens_cabem_com_video_e_a_nona_estoura_80_mib() {
        let video = json!({
            "type": "file",
            "id": "video",
            "name": "video.mp4",
            "mimeType": "video/mp4",
            "sizeBytes": 50 * 1024 * 1024,
        });
        for kind in ["image", "file"] {
            let mut attachments = vec![image(kind, 10 * 1024 * 1024); 8];
            attachments.push(video.clone());
            let decoded = decode_provider_send_turn(&json!({
                "threadId": "thread-1",
                "attachments": attachments,
            })).unwrap();
            assert_eq!(decoded.attachments.len(), 9);

            let mut over = vec![image(kind, 10 * 1024 * 1024); 8];
            over.push(image(kind, 1));
            let err = decode_provider_send_turn(&json!({
                "threadId": "thread-1",
                "attachments": over,
            })).unwrap_err();
            assert!(err.contains("80 MiB"), "{err}");
        }
    }

    #[test]
    fn feedback_guarda_a_causa_fora_da_mensagem() {
        let err = ProviderUploadFeedbackError::new("thread-1", "provider request secret");
        assert_eq!(err.thread_id, "thread-1");
        assert_eq!(err.cause(), "provider request secret");
        assert_eq!(err.message(), "Failed to upload feedback for thread thread-1.");
        assert!(!err.message().contains("provider request secret"));
    }

    #[test]
    fn metodo_futuro_e_url_que_nao_e_pagina_saem_do_estado() {
        let method = json!({"id": "browser", "name": "Browser", "description": null, "type": "agent"});
        let decoded = decode_provider_auth_state(&json!({
            "instanceId": "cursor",
            "phase": "waiting",
            "flowId": null,
            "authorizationUrl": null,
            "expiresAt": null,
            "message": null,
            "methods": [method, {"id": "passkey", "name": "Browser", "description": null, "type": "passkey"}],
            "interaction": {"type": "passkey", "id": "passkey"},
            "credentialOwner": "keychain",
        })).unwrap();
        assert_eq!(decoded.methods.unwrap().len(), 1);
        assert!(decoded.interaction.is_none());
        assert!(decoded.credential_owner.is_none());

        let script = "javascript:alert(document.domain)";
        let browser = decode_provider_auth_state(&json!({
            "instanceId": "cursor",
            "phase": "waiting",
            "flowId": "flow",
            "authorizationUrl": null,
            "expiresAt": null,
            "message": null,
            "interaction": {"type": "browser", "id": "b", "url": script, "requiresConsent": true},
        })).unwrap();
        assert!(browser.interaction.is_none());
        assert_eq!(browser.flow_id.as_deref(), Some("flow"));
        let device = decode_provider_auth_state(&json!({
            "instanceId": "cursor",
            "phase": "waiting",
            "flowId": "flow",
            "authorizationUrl": null,
            "expiresAt": null,
            "message": null,
            "interaction": {"type": "deviceCode", "id": "d", "url": script, "userCode": "ABCD"},
        })).unwrap();
        assert!(device.interaction.is_none());
        assert!(decode_provider_auth_state(&json!({
            "instanceId": "cursor",
            "phase": "waiting",
            "flowId": "flow",
            "authorizationUrl": script,
            "expiresAt": null,
            "message": null,
        })).is_err());
        let page = decode_provider_auth_state(&json!({
            "instanceId": "cursor",
            "phase": "waiting",
            "flowId": "flow",
            "authorizationUrl": "https://cursor.com/login",
            "expiresAt": null,
            "message": null,
        })).unwrap();
        assert_eq!(page.authorization_url.as_deref(), Some("https://cursor.com/login"));
    }
}
