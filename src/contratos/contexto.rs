//! Contexto estruturado da mensagem. Espelha `packages/contracts/src/composerContext.ts`.
//!
//! Um tipo que este app não conhece viaja com o payload. Um tipo conhecido malformado
//! não escorrega como desconhecido: o registro sai e os irmãos ficam.

use serde_json::{Map, Value};

pub const KINDS: &[&str] = &[
    "image",
    "file",
    "terminal",
    "element",
    "preview-annotation",
    "review-comment",
    "mention",
    "skill",
    "thread",
    "environment",
    "response",
];
const MAX_RECORDS: usize = 200;
const MAX_CONTEXT_CHARS: usize = 16_000_000;
const MAX_PAYLOAD_CHARS: usize = 64_000;
const MAX_LABEL: usize = 200;

fn chars(value: &str) -> usize {
    value.chars().count()
}

fn json_len(value: &Value) -> Result<usize, String> {
    serde_json::to_string(value)
        .map(|text| text.len())
        .map_err(|_| "o contexto não vira JSON".into())
}

fn trimmed_id(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    if text.is_empty() || chars(text) > 128 {
        return None;
    }
    if text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-') {
        Some(text.to_owned())
    } else {
        None
    }
}

fn label_ok(value: Option<&Value>) -> bool {
    value.and_then(Value::as_str).is_some_and(|text| chars(text) <= MAX_LABEL)
}

fn short_ok(value: Option<&Value>, max: usize) -> bool {
    value.and_then(Value::as_str).is_some_and(|text| chars(text) <= max)
}

fn nullable_short(value: Option<&Value>, max: usize) -> bool {
    match value {
        Some(Value::Null) => true,
        Some(Value::String(text)) => chars(text) <= max,
        _ => false,
    }
}

fn nonneg(value: Option<&Value>) -> bool {
    value.and_then(Value::as_u64).is_some()
}

fn attachment_ok(object: &Map<String, Value>) -> bool {
    trimmed_id(object.get("attachmentId").unwrap_or(&Value::Null)).is_some()
        && object.get("name").and_then(Value::as_str).is_some_and(|name| {
            !name.trim().is_empty() && chars(name.trim()) <= 255
        })
        && object.get("mimeType").and_then(Value::as_str).is_some_and(|mime| {
            !mime.trim().is_empty() && chars(mime.trim()) <= 100
        })
        && nonneg(object.get("sizeBytes"))
}

fn kind_pattern(kind: &str) -> bool {
    let mut chars = kind.chars();
    let Some(first) = chars.next() else { return false };
    first.is_ascii_lowercase()
        && kind.chars().count() <= 40
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn unknown_payload_ok(payload: &Value) -> bool {
    json_len(payload).is_ok_and(|len| len <= MAX_PAYLOAD_CHARS)
}

fn known_ok(object: &Map<String, Value>, kind: &str) -> bool {
    match kind {
        "image" | "file" => attachment_ok(object),
        "terminal" => {
            trimmed_id(object.get("terminalId").unwrap_or(&Value::Null)).is_some()
                && object.get("terminalLabel").and_then(Value::as_str).is_some_and(|text| {
                    !text.trim().is_empty() && chars(text.trim()) <= 255
                })
                && nonneg(object.get("lineStart"))
                && nonneg(object.get("lineEnd"))
                && object.get("lineEnd").and_then(Value::as_u64)
                    >= object.get("lineStart").and_then(Value::as_u64)
                && short_ok(object.get("text"), 64_000)
        }
        "element" => element_ok(object),
        "preview-annotation" => {
            short_ok(object.get("annotationId"), 2_048)
                && short_ok(object.get("pageUrl"), 2_048)
                && nullable_short(object.get("pageTitle"), 2_048)
                && short_ok(object.get("comment"), 8_000)
                && short_ok(object.get("targetSummary"), 2_048)
                && string_list_ok(object.get("styleChanges"), 200, 2_048)
                && optional_elements_ok(object.get("elements"))
                && optional_style_details_ok(object.get("styleChangeDetails"))
                && optional_id(object.get("screenshotContextId"))
        }
        "review-comment" => {
            object.get("sectionId").and_then(Value::as_str).is_some_and(|text| {
                !text.trim().is_empty() && chars(text.trim()) <= 255
            }) && short_ok(object.get("sectionTitle"), 2_048)
                && object.get("filePath").and_then(Value::as_str).is_some_and(|text| {
                    !text.trim().is_empty() && chars(text.trim()) <= 2_048
                })
                && nonneg(object.get("startIndex"))
                && nonneg(object.get("endIndex"))
                && object.get("endIndex").and_then(Value::as_u64)
                    >= object.get("startIndex").and_then(Value::as_u64)
                && short_ok(object.get("rangeLabel"), 2_048)
                && short_ok(object.get("text"), 16_000)
                && short_ok(object.get("diff"), 32_000)
                && optional_short(object.get("fenceLanguage"), 64)
                && optional_pull_request(object.get("pullRequest"))
        }
        "mention" => object.get("path").and_then(Value::as_str).is_some_and(|text| {
            !text.trim().is_empty() && chars(text.trim()) <= 2_048
        }),
        "skill" => object.get("name").and_then(Value::as_str).is_some_and(|text| {
            !text.trim().is_empty() && chars(text.trim()) <= 255
        }),
        "thread" => {
            trimmed_id(object.get("environmentId").unwrap_or(&Value::Null)).is_some()
                && trimmed_id(object.get("threadId").unwrap_or(&Value::Null)).is_some()
                && label_ok(object.get("title"))
        }
        "environment" => trimmed_id(object.get("environmentId").unwrap_or(&Value::Null)).is_some(),
        "response" => citation_ok(object.get("citation"))
            && trimmed_id(object.get("itemId").unwrap_or(&Value::Null)).is_some()
            && optional_subagents(object.get("subagents")),
        _ => false,
    }
}

fn element_ok(object: &Map<String, Value>) -> bool {
    short_ok(object.get("pageUrl"), 2_048)
        && nullable_short(object.get("pageTitle"), 2_048)
        && object.get("tagName").and_then(Value::as_str).is_some_and(|text| {
            !text.trim().is_empty() && chars(text.trim()) <= 255
        })
        && nullable_short(object.get("selector"), 2_048)
        && short_ok(object.get("htmlPreview"), 8_000)
        && nullable_short(object.get("componentName"), 2_048)
        && match object.get("source") {
            None | Some(Value::Null) => true,
            Some(Value::Object(source)) => {
                nullable_short(source.get("functionName"), 2_048)
                    && nullable_short(source.get("fileName"), 2_048)
                    && match source.get("lineNumber") {
                        Some(Value::Null) => true,
                        Some(value) => nonneg(Some(value)),
                        None => false,
                    }
                    && match source.get("columnNumber") {
                        Some(Value::Null) => true,
                        Some(value) => nonneg(Some(value)),
                        None => false,
                    }
            }
            _ => false,
        }
        && short_ok(object.get("styles"), 8_000)
}

fn string_list_ok(value: Option<&Value>, max_items: usize, max_chars: usize) -> bool {
    let Some(items) = value.and_then(Value::as_array) else { return false };
    items.len() <= max_items && items.iter().all(|item| short_ok(Some(item), max_chars))
}

fn optional_elements_ok(value: Option<&Value>) -> bool {
    match value {
        None => true,
        Some(Value::Array(items)) if items.len() <= 50 => items.iter().all(|item| {
            item.as_object().is_some_and(element_ok)
        }),
        _ => false,
    }
}

fn optional_style_details_ok(value: Option<&Value>) -> bool {
    match value {
        None => true,
        Some(Value::Array(items)) if items.len() <= 200 => items.iter().all(|item| {
            let Some(object) = item.as_object() else { return false };
            short_ok(object.get("targetId"), 2_048)
                && nullable_short(object.get("selector"), 2_048)
                && short_ok(object.get("property"), 2_048)
                && short_ok(object.get("previousValue"), 8_000)
                && short_ok(object.get("value"), 8_000)
        }),
        _ => false,
    }
}

fn optional_id(value: Option<&Value>) -> bool {
    match value {
        None => true,
        Some(value) => trimmed_id(value).is_some(),
    }
}

fn optional_short(value: Option<&Value>, max: usize) -> bool {
    match value {
        None => true,
        Some(value) => short_ok(Some(value), max),
    }
}

fn optional_pull_request(value: Option<&Value>) -> bool {
    match value {
        None => true,
        Some(Value::Object(object)) => {
            object.get("number").and_then(Value::as_u64).is_some_and(|n| n > 0)
                && short_ok(object.get("title"), 2_048)
                && short_ok(object.get("url"), 2_048)
                && short_ok(object.get("headBranch"), 2_048)
                && short_ok(object.get("baseBranch"), 2_048)
                && object.get("state").and_then(Value::as_str).is_some_and(|state| {
                    matches!(state, "open" | "closed" | "merged")
                })
                && object.get("isDraft").and_then(Value::as_bool).is_some()
        }
        _ => false,
    }
}

fn citation_ok(value: Option<&Value>) -> bool {
    let Some(object) = value.and_then(Value::as_object) else { return false };
    object.get("version").and_then(Value::as_u64) == Some(1)
        && trimmed_id(object.get("environmentId").unwrap_or(&Value::Null)).is_some()
        && trimmed_id(object.get("threadId").unwrap_or(&Value::Null)).is_some()
        && trimmed_id(object.get("messageId").unwrap_or(&Value::Null)).is_some()
        && object.get("text").and_then(Value::as_str).is_some()
        && nonneg(object.get("start"))
        && nonneg(object.get("end"))
        && object.get("prefix").and_then(Value::as_str).is_some()
        && object.get("suffix").and_then(Value::as_str).is_some()
}

fn optional_subagents(value: Option<&Value>) -> bool {
    match value {
        None => true,
        Some(Value::Array(items)) if items.len() <= 20 => items.iter().all(|item| {
            let Some(object) = item.as_object() else { return false };
            trimmed_id(object.get("threadId").unwrap_or(&Value::Null)).is_some()
                && label_ok(object.get("title"))
                && optional_id(object.get("environmentId"))
        }),
        _ => false,
    }
}

/// `None` quando o registro não entra no fio. Tipo conhecido quebrado também volta `None`.
pub fn decode_composer_record(value: &Value) -> Option<Value> {
    let object = value.as_object()?;
    if object.get("version").and_then(Value::as_u64) != Some(1) || !label_ok(object.get("label")) {
        return None;
    }
    let context_id = trimmed_id(object.get("contextId")?)?;
    let kind = object.get("kind")?.as_str()?;
    let ok = if KINDS.contains(&kind) {
        known_ok(object, kind)
    } else if kind_pattern(kind) {
        object.get("payload").is_some_and(unknown_payload_ok)
    } else {
        false
    };
    if !ok {
        return None;
    }
    let mut kept = value.clone();
    kept["contextId"] = Value::String(context_id);
    Some(kept)
}

/// Contexto da mensagem. Lista acima de 200 ou acima de 16 milhões de caracteres falha
/// antes de descartar registro. Identidade repetida, já aparada, também falha.
pub fn decode_message_context(value: &Value) -> Result<Value, String> {
    let object = value.as_object().ok_or("contexto não é objeto")?;
    if object.get("version").and_then(Value::as_u64) != Some(1) {
        return Err("versão de contexto inválida".into());
    }
    let records = object.get("records").and_then(Value::as_array).ok_or("records ausente")?;
    if records.len() > MAX_RECORDS {
        return Err("o contexto aceita no máximo 200 registros".into());
    }
    if json_len(&Value::Array(records.clone()))? > MAX_CONTEXT_CHARS {
        return Err("o contexto passa de 16 milhões de caracteres".into());
    }
    let mut kept = Vec::new();
    for record in records {
        if let Some(decoded) = decode_composer_record(record) {
            kept.push(decoded);
        }
    }
    let mut seen = Vec::new();
    for record in &kept {
        let id = record.get("contextId").and_then(Value::as_str).unwrap_or("");
        if seen.iter().any(|existing: &String| existing == id) {
            return Err("identidade de contexto repetida".into());
        }
        seen.push(id.to_owned());
    }
    let mut out = Map::new();
    out.insert("version".into(), json_number(1));
    if let Some(guest) = object.get("guest") {
        out.insert("guest".into(), guest.clone());
    }
    out.insert("records".into(), Value::Array(kept));
    Ok(Value::Object(out))
}

fn json_number(value: u64) -> Value {
    Value::Number(value.into())
}

/// Tira do fio o registro que não serializa: tipo conhecido com campo opcional inválido
/// ou payload que não cabe em JSON.
pub fn encode_message_context(value: &Value) -> Result<Value, String> {
    let records = value.get("records").and_then(Value::as_array).ok_or("records ausente")?;
    let kept: Vec<Value> = records.iter().filter_map(decode_composer_record).collect();
    Ok(serde_json::json!({ "version": 1, "records": kept }))
}
