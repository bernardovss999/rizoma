//! Instantâneo do provedor e tipo da máquina. Espelha `server.ts` e `providerUsageLimits.ts`.
//!
//! Lista igual não viaja no delta. Status ou janela que este app não conhece saem,
//! em vez de derrubar o provedor. O ícone escolhido pelo usuário ganha da detecção.
//! O envio OTLP em si fica de fora: aqui só a forma do endereço.

use serde_json::{Map, Value};

const STATUSES: &[&str] = &["ready", "warning", "error", "disabled"];
const AUTH: &[&str] = &["authenticated", "unauthenticated", "unknown"];
const WINDOW_KINDS: &[&str] = &["session", "weekly", "monthly", "other"];
const MACHINES: &[&str] = &[
    "server",
    "cloud",
    "linux",
    "desktop",
    "laptop",
    "mac-mini",
    "mac-studio",
];
const OTLP_SOURCES: &[&str] = &["environment", "bootstrap", "settings"];
const LIST_KEYS: &[&str] = &["models", "slashCommands", "skills"];

fn text(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty())
}

fn usage_window(value: &Value) -> Option<Value> {
    let object = value.as_object()?;
    if text(object.get("id")).is_none() || text(object.get("label")).is_none() {
        return None;
    }
    let kind = object.get("kind")?.as_str()?;
    if !WINDOW_KINDS.contains(&kind) {
        return None;
    }
    let used = object.get("usedPercent")?.as_f64()?;
    if !(0.0..=100.0).contains(&used) {
        return None;
    }
    Some(value.clone())
}

fn model_ok(value: &Value) -> bool {
    let Some(object) = value.as_object() else { return false };
    text(object.get("slug")).is_some()
        && text(object.get("name")).is_some()
        && object.get("isCustom").and_then(Value::as_bool).is_some()
        && matches!(object.get("capabilities"), Some(Value::Null) | None | Some(Value::Object(_)))
}

fn command_ok(value: &Value) -> bool {
    value.as_object().is_some_and(|object| text(object.get("name")).is_some())
}

fn skill_ok(value: &Value) -> bool {
    let Some(object) = value.as_object() else { return false };
    text(object.get("name")).is_some()
        && text(object.get("path")).is_some()
        && object.get("enabled").and_then(Value::as_bool).is_some()
}

fn list_ok(value: Option<&Value>, item_ok: fn(&Value) -> bool) -> bool {
    value.and_then(Value::as_array).is_some_and(|items| items.iter().all(item_ok))
}

/// Provedor do fio. `slashCommands` e `skills` ausentes viram lista vazia.
/// `installedVersion` só existe na saída se veio na entrada.
pub fn decode_server_provider(value: &Value) -> Result<Value, String> {
    let object = value.as_object().ok_or("provedor não é objeto")?;
    if text(object.get("instanceId")).is_none() || text(object.get("driver")).is_none() {
        return Err("identidade do provedor ausente".into());
    }
    if !object.get("enabled").and_then(Value::as_bool).is_some()
        || !object.get("installed").and_then(Value::as_bool).is_some()
    {
        return Err("enabled ou installed ausente".into());
    }
    match object.get("version") {
        Some(Value::Null) | Some(Value::String(_)) => {}
        _ => return Err("version ausente".into()),
    }
    let status = object.get("status").and_then(Value::as_str).unwrap_or("");
    if !STATUSES.contains(&status) {
        return Err("status de provedor desconhecido".into());
    }
    let auth = object.get("auth").and_then(Value::as_object).ok_or("auth ausente")?;
    let auth_status = auth.get("status").and_then(Value::as_str).unwrap_or("");
    if !AUTH.contains(&auth_status) {
        return Err("auth inválida".into());
    }
    if text(object.get("checkedAt")).is_none() {
        return Err("checkedAt ausente".into());
    }
    if !list_ok(object.get("models"), model_ok) {
        return Err("models inválido".into());
    }
    if object.get("slashCommands").is_some() && !list_ok(object.get("slashCommands"), command_ok) {
        return Err("slashCommands inválido".into());
    }
    if object.get("skills").is_some() && !list_ok(object.get("skills"), skill_ok) {
        return Err("skills inválido".into());
    }
    let mut kept = value.clone();
    if kept.get("slashCommands").is_none() {
        kept["slashCommands"] = Value::Array(Vec::new());
    }
    if kept.get("skills").is_none() {
        kept["skills"] = Value::Array(Vec::new());
    }
    if let Some(limits) = object.get("usageLimits") {
        let limits = limits.as_object().ok_or("usageLimits inválido")?;
        if text(limits.get("checkedAt")).is_none() {
            return Err("usageLimits.checkedAt ausente".into());
        }
        let windows = limits.get("windows").and_then(Value::as_array).ok_or("windows ausente")?;
        let mut next = limits.clone();
        next.insert(
            "windows".into(),
            Value::Array(windows.iter().filter_map(usage_window).collect()),
        );
        kept["usageLimits"] = Value::Object(next);
    }
    Ok(kept)
}

pub fn decode_server_providers(value: &Value) -> Result<Vec<Value>, String> {
    let list = value.as_array().ok_or("provedores não são lista")?;
    Ok(list.iter().filter_map(|item| decode_server_provider(item).ok()).collect())
}

fn same_list(left: &Value, right: &Value, key: &str) -> bool {
    left.get(key) == right.get(key)
}

/// Tira `models`, `slashCommands` e `skills` quando a lista é a mesma que o leitor já tem.
/// Provedor que o leitor não viu viaja inteiro.
pub fn server_provider_deltas(previous: &[Value], next: &[Value]) -> Vec<Value> {
    let mut held = Map::new();
    for provider in previous {
        if let Some(id) = provider.get("instanceId").and_then(Value::as_str) {
            held.insert(id.to_owned(), provider.clone());
        }
    }
    next.iter()
        .map(|provider| {
            let id = provider.get("instanceId").and_then(Value::as_str).unwrap_or("");
            let Some(base) = held.get(id) else {
                return provider.clone();
            };
            let mut delta = provider.clone();
            if let Some(object) = delta.as_object_mut() {
                for key in LIST_KEYS {
                    if same_list(base, provider, key) {
                        object.remove(*key);
                    }
                }
            }
            delta
        })
        .collect()
}

/// Remonta a lista. Sem a base e sem a lista no delta, o provedor sai.
pub fn apply_server_provider_deltas(previous: &[Value], deltas: &[Value]) -> Vec<Value> {
    let mut held = Map::new();
    for provider in previous {
        if let Some(id) = provider.get("instanceId").and_then(Value::as_str) {
            held.insert(id.to_owned(), provider.clone());
        }
    }
    deltas
        .iter()
        .filter_map(|delta| {
            let id = delta.get("instanceId").and_then(Value::as_str).unwrap_or("");
            let base = held.get(id);
            let mut full = delta.clone();
            let object = full.as_object_mut()?;
            for key in LIST_KEYS {
                if object.get(*key).is_none() {
                    let inherited = base.and_then(|provider| provider.get(*key)).cloned()?;
                    object.insert((*key).to_owned(), inherited);
                }
            }
            Some(full)
        })
        .collect()
}

pub fn machine_kind(value: Option<&str>) -> Option<&'static str> {
    value.and_then(|kind| MACHINES.iter().copied().find(|known| *known == kind))
}

/// O ícone gravado ganha. Tipo desconhecido no descritor some e cai em `server`.
pub fn resolve_environment_machine_kind(
    settings_icon: Option<&str>,
    detected: Option<&str>,
) -> &'static str {
    machine_kind(settings_icon)
        .or_else(|| machine_kind(detected))
        .unwrap_or("server")
}

pub fn decode_observability(value: &Value) -> Result<Value, String> {
    let object = value.as_object().ok_or("observabilidade não é objeto")?;
    if text(object.get("logsDirectoryPath")).is_none() {
        return Err("logsDirectoryPath ausente".into());
    }
    for key in ["localTracingEnabled", "otlpTracesEnabled", "otlpMetricsEnabled"] {
        if !object.get(key).and_then(Value::as_bool).is_some() {
            return Err(format!("{key} ausente"));
        }
    }
    for key in ["otlpTracesSource", "otlpMetricsSource", "otlpLogsSource"] {
        if let Some(source) = object.get(key) {
            let source = source.as_str().unwrap_or("");
            if !OTLP_SOURCES.contains(&source) {
                return Err("origem OTLP desconhecida".into());
            }
        }
    }
    Ok(value.clone())
}

pub fn decode_otlp_endpoint(value: &Value) -> Result<Value, String> {
    let object = value.as_object().ok_or("checagem OTLP não é objeto")?;
    let signal = object.get("signal").and_then(Value::as_str).unwrap_or("");
    if !matches!(signal, "traces" | "metrics" | "logs") {
        return Err("sinal OTLP inválido".into());
    }
    let url = object.get("url").and_then(Value::as_str).unwrap_or("");
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("o receptor OTLP precisa ser HTTP".into());
    }
    Ok(value.clone())
}
