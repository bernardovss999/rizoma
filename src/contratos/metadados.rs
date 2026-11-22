//! Atualização de título pelo MCP. Espelha `threadMetadataMcp.ts`.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadMetadataUpdate {
    pub action: String,
    pub title: Option<String>,
    pub client_request_id: Option<String>,
}

fn trimmed_limited(value: &str, max_utf16: usize) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.encode_utf16().count() > max_utf16 {
        None
    } else {
        Some(value.to_owned())
    }
}

/// O `serde_json` já recusa surrogate solto. A chave válida não é normalizada.
pub fn decode_thread_metadata_update(value: &Value) -> Result<ThreadMetadataUpdate, String> {
    let action = value.get("action").and_then(Value::as_str).ok_or("action ausente")?;
    if action != "rename" && action != "regenerate_title" {
        return Err("action inválida".into());
    }
    let title = match value.get("title") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(trimmed_limited(text, 512).ok_or("title inválido")?),
        Some(_) => return Err("title inválido".into()),
    };
    if (action == "rename") != title.is_some() {
        return Err("rename exige title; regenerate_title não aceita title".into());
    }
    let client_request_id = match value.get("clientRequestId") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => {
            Some(trimmed_limited(text, 256).ok_or("clientRequestId inválido")?)
        }
        Some(_) => return Err("clientRequestId inválido".into()),
    };
    Ok(ThreadMetadataUpdate {
        action: action.to_owned(),
        title,
        client_request_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn chave_com_emoji_fica_igual_e_surrogate_solto_nao_entra() {
        let valid = "metadata-\u{1F680}-1";
        let decoded = decode_thread_metadata_update(&json!({
            "action": "regenerate_title",
            "clientRequestId": valid,
        })).unwrap();
        assert_eq!(decoded.client_request_id.as_deref(), Some(valid));

        let lone_high = r#"{"action":"regenerate_title","clientRequestId":"metadata-\ud800"}"#;
        let lone_low = r#"{"action":"regenerate_title","clientRequestId":"metadata-\udc00"}"#;
        assert!(serde_json::from_str::<Value>(lone_high).is_err());
        assert!(serde_json::from_str::<Value>(lone_low).is_err());
    }
}
