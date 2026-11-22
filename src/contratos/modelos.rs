//! Padrões e apelidos de modelo do T3 (`packages/contracts/src/model.ts` e `modelSelection.ts`).
//! A escolha no fio aceita `provider` no lugar de `instanceId` e o objeto antigo de opções.

use serde_json::{Map, Value};

pub const DEFAULT_MODEL: &str = "gpt-6-astra";
pub const DEFAULT_TEXT_GENERATION_MODEL: &str = "gpt-6-luna";

pub fn default_model(driver: &str) -> Option<&'static str> {
    Some(match driver {
        "codex" => DEFAULT_MODEL,
        "claudeAgent" => "claude-opus-5-5",
        "cursor" => "auto",
        "grok" => "grok-build",
        "fx" | "kiro" | "acpRegistry" | "pi" => "default",
        "muse" => "default",
        "opencode" => "openai/gpt-5",
        "antigravity" => "antigravity-default",
        _ => return None,
    })
}

pub fn default_text_model(driver: &str) -> Option<&'static str> {
    Some(match driver {
        "codex" => DEFAULT_TEXT_GENERATION_MODEL,
        "antigravity" => "antigravity-default",
        "claudeAgent" => "claude-haiku-5-5",
        "cursor" => "composer-2",
        "opencode" => "opencode/big-pickle",
        _ => return None,
    })
}

/// Apelido conhecido vira o id canônico. O resto volta igual.
pub fn alias(driver: &str, slug: &str) -> String {
    let mapped = match driver {
        "codex" => match slug {
            "gpt-5-codex" | "5.4" => "gpt-5.4",
            "5.3" | "gpt-5.3" => "gpt-5.3-codex",
            "5.3-spark" | "gpt-5.3-spark" => "gpt-5.3-codex-spark",
            _ => slug,
        },
        "cursor" => match slug {
            "composer" | "composer-1" => "composer-1.5",
            "composer-1.5" => "composer-1.5",
            "opus-4.6-thinking" | "opus-4.6" => "claude-opus-4-6",
            "sonnet-4.6-thinking" | "sonnet-4.6" => "claude-sonnet-4-6",
            "opus-4.5-thinking" | "opus-4.5" => "claude-opus-4-5",
            _ => slug,
        },
        _ => slug,
    };
    mapped.to_owned()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub id: String,
    pub value: SelectionValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionValue {
    Text(String),
    Flag(bool),
}

/// Objeto legado `{ id: valor }` ou a lista nova `[{ id, value }]`.
pub fn legacy_options(value: &Value) -> Vec<Selection> {
    if let Some(items) = value.as_array() {
        return items
            .iter()
            .filter_map(|item| {
                let id = item.get("id")?.as_str()?.trim();
                if id.is_empty() {
                    return None;
                }
                let value = item.get("value")?;
                let value = if let Some(flag) = value.as_bool() {
                    SelectionValue::Flag(flag)
                } else {
                    let text = value.as_str()?.trim();
                    if text.is_empty() {
                        return None;
                    }
                    SelectionValue::Text(text.to_owned())
                };
                Some(Selection { id: id.to_owned(), value })
            })
            .collect();
    }
    let Some(map) = value.as_object() else { return Vec::new() };
    let mut out = Vec::new();
    for (key, raw) in map {
        let id = key.trim();
        if id.is_empty() {
            continue;
        }
        if let Some(flag) = raw.as_bool() {
            out.push(Selection { id: id.to_owned(), value: SelectionValue::Flag(flag) });
        } else if let Some(text) = raw.as_str() {
            let text = text.trim();
            if !text.is_empty() {
                out.push(Selection { id: id.to_owned(), value: SelectionValue::Text(text.to_owned()) });
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelSelection {
    pub instance_id: String,
    pub model: String,
    pub options: Vec<Selection>,
}

/// `provider` antigo ocupa o lugar de `instanceId` quando ele falta. Modelo vazio falha.
pub fn decode_model_selection(value: &Value) -> Result<ModelSelection, String> {
    let instance = value.get("instanceId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).or_else(|| value.get("provider").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())).ok_or("falta instanceId")?;
    let model = value.get("model").and_then(Value::as_str).unwrap_or("").trim();
    if model.is_empty() {
        return Err("modelo vazio".into());
    }
    let options = value.get("options").filter(|v| !v.is_null()).map(legacy_options).unwrap_or_default();
    Ok(ModelSelection { instance_id: instance.to_owned(), model: model.to_owned(), options })
}

/// A lista canônica vai no fio. Opções vazias (ou `null` na entrada) ficam de fora.
pub fn encode_model_selection(selection: &ModelSelection) -> Value {
    let mut map = Map::new();
    map.insert("instanceId".to_owned(), Value::String(selection.instance_id.clone()));
    map.insert("model".to_owned(), Value::String(selection.model.clone()));
    if !selection.options.is_empty() {
        let options = selection
            .options
            .iter()
            .map(|option| {
                let value = match &option.value {
                    SelectionValue::Text(text) => Value::String(text.clone()),
                    SelectionValue::Flag(flag) => Value::Bool(*flag),
                };
                let mut item = Map::new();
                item.insert("id".to_owned(), Value::String(option.id.clone()));
                item.insert("value".to_owned(), value);
                Value::Object(item)
            })
            .collect();
        map.insert("options".to_owned(), Value::Array(options));
    }
    Value::Object(map)
}

pub fn options_to_map(options: &[Selection]) -> Map<String, Value> {
    let mut map = Map::new();
    for option in options {
        let value = match &option.value {
            SelectionValue::Text(text) => Value::String(text.clone()),
            SelectionValue::Flag(flag) => Value::Bool(*flag),
        };
        map.insert(option.id.clone(), value);
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn apelido_e_padrao_por_provedor() {
        assert_eq!(alias("codex", "5.4"), "gpt-5.4");
        assert_eq!(alias("cursor", "composer"), "composer-1.5");
        assert_eq!(alias("grok", "grok-build"), "grok-build");
        assert_eq!(default_model("codex"), Some(DEFAULT_MODEL));
        assert_eq!(default_text_model("opencode"), Some("opencode/big-pickle"));
        assert_eq!(default_model("desconhecido"), None);
    }

    #[test]
    fn selecao_aceita_provider_legado_e_opcoes_em_objeto() {
        let decoded = decode_model_selection(&json!({"provider": "codex", "model": " 5.4 ", "options": {"effort": "low", "fast": true, "": "x", "vazio": "  "}})).unwrap();
        assert_eq!(decoded.instance_id, "codex");
        assert_eq!(decoded.model, "5.4");
        assert_eq!(decoded.options.len(), 2);
        assert!(decode_model_selection(&json!({"instanceId": "codex", "model": "  "})).is_err());

        let object = decode_model_selection(&json!({
            "provider": "claudeAgent",
            "model": "claude-opus-4-6",
            "options": {"effort": "max", "fastMode": true, "emptyStr": "   ", "nullish": null, "nested": {"foo": 1}}
        }))
        .unwrap();
        let encoded = encode_model_selection(&object);
        assert_eq!(encoded["options"], json!([{"id": "effort", "value": "max"}, {"id": "fastMode", "value": true}]));
        assert!(encoded.get("provider").is_none());
    }
}
