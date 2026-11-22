//! `t3.json` do repositório, inclusive JSONC.
//! Espelha `packages/shared/src/t3ProjectFile.ts` e o schema de
//! `packages/contracts/src/t3ProjectFile.ts`.

use serde_json::{Map, Value};

use super::json_leniente::lenient_json;

pub const FILE_NAME: &str = "t3.json";
pub const SCHEMA_URL: &str = "https://t3.codes/schema/t3.json";
const PATH_MAX: usize = 512;
const MAX_SCRIPTS: usize = 50;
const ICONS: &[&str] = &["play", "test", "lint", "configure", "build", "debug"];

pub fn parse_t3_project_file(contents: &str) -> Option<Value> {
    let value = lenient_json(contents).ok()?;
    let object = value.as_object()?;
    let mut out = Map::new();
    if let Some(schema) = object.get("$schema") {
        let text = schema.as_str()?;
        out.insert("$schema".into(), Value::String(text.to_owned()));
    }
    if let Some(path) = optional_path(object, "iconPath")? {
        out.insert("iconPath".into(), Value::String(path));
    }
    if let Some(mode) = optional_enum(object, "defaultThreadEnvMode", &["local", "worktree"])? {
        out.insert("defaultThreadEnvMode".into(), Value::String(mode));
    }
    if let Some(mode) = optional_enum(object, "worktreeSubmodules", &["recursive", "top-level", "none"])? {
        out.insert("worktreeSubmodules".into(), Value::String(mode));
    }
    if let Some(path) = optional_path(object, "worktreeSparsePatternsPath")? {
        out.insert("worktreeSparsePatternsPath".into(), Value::String(path));
    }
    if object.contains_key("scripts") {
        out.insert("scripts".into(), scripts(object.get("scripts")?)?);
    }
    Some(Value::Object(out))
}

fn optional_path(object: &Map<String, Value>, key: &str) -> Option<Option<String>> {
    let Some(value) = object.get(key) else {
        return Some(None);
    };
    let text = trimmed_nonempty(value.as_str()?)?;
    (utf16_len(&text) <= PATH_MAX).then_some(Some(text))
}

fn optional_enum(object: &Map<String, Value>, key: &str, allowed: &[&str]) -> Option<Option<String>> {
    let Some(value) = object.get(key) else {
        return Some(None);
    };
    let text = value.as_str()?;
    allowed.contains(&text).then_some(Some(text.to_owned()))
}

fn scripts(value: &Value) -> Option<Value> {
    let items = value.as_array()?;
    if items.len() > MAX_SCRIPTS {
        return None;
    }
    let mut out = Vec::new();
    for item in items {
        let object = item.as_object()?;
        let mut script = Map::new();
        script.insert("name".into(), Value::String(trimmed_nonempty(object.get("name")?.as_str()?)?));
        script.insert("command".into(), Value::String(trimmed_nonempty(object.get("command")?.as_str()?)?));
        if let Some(icon) = object.get("icon") {
            let icon = icon.as_str()?;
            if !ICONS.contains(&icon) {
                return None;
            }
            script.insert("icon".into(), Value::String(icon.to_owned()));
        }
        for key in ["runOnWorktreeCreate", "runOnSettle", "stopOnSettle", "async", "autoOpenPreview"] {
            if let Some(flag) = object.get(key) {
                script.insert(key.to_string(), Value::Bool(flag.as_bool()?));
            }
        }
        if let Some(url) = object.get("previewUrl") {
            script.insert("previewUrl".into(), Value::String(trimmed_nonempty(url.as_str()?)?));
        }
        out.push(Value::Object(script));
    }
    Some(Value::Array(out))
}

fn trimmed_nonempty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn utf16_len(value: &str) -> usize {
    value.encode_utf16().count()
}
