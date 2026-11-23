//! Apresentação guardada da ferramenta (`packages/client-runtime/src/work-log/toolPresentation.ts`): só o que o
//! item guardou (superfície, ícone, origem, imagem vista), validado; uma chamada do REPL que usa `sky` recupera
//! a origem "Computer Use".
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::atividade_ferramenta::dynamic_tool_surface;
use serde_json::{json, Map, Value};

fn trimmed_max(v: Option<&Value>, max: usize) -> Option<String> {
    let t = v?.as_str()?.trim();
    (!t.is_empty() && t.encode_utf16().count() <= max).then(|| t.to_owned())
}

fn url_com(v: Option<&Value>, protocolos: &[&str]) -> Option<String> {
    let raw = trimmed_max(v, 4096)?;
    let u = crate::contratos::url::parse_url(&raw, None)?;
    protocolos.contains(&u.protocolo.as_str()).then(|| u.href())
}

fn native_app(v: Option<&Value>) -> Option<Value> {
    let a = v?.as_object()?;
    let tag = a.get("_tag").and_then(Value::as_str);
    if let Some(id) = trimmed_max(a.get("appId"), 512) {
        if tag == Some("app-id") && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
            return Some(json!({"_tag": "app-id", "appId": id}));
        }
    }
    let nome = trimmed_max(a.get("displayName"), 160)?;
    (tag == Some("display-name")).then(|| json!({"_tag": "display-name", "displayName": nome}))
}

fn activity_icon(v: Option<&Value>) -> Option<Value> {
    let i = v?.as_object()?;
    let mut o = Map::new();
    match i.get("_tag").and_then(Value::as_str)? {
        "website" => {
            let page = url_com(i.get("pageUrl"), &["http", "https"])?;
            o.insert("_tag".into(), "website".into());
            o.insert("pageUrl".into(), page.into());
            for k in ["faviconUrl", "faviconUrlDark"] {
                if let Some(u) = url_com(i.get(k), &["http", "https", "data"]) {
                    o.insert(k.into(), u.into());
                }
            }
        }
        "native-app" => {
            o.insert("_tag".into(), "native-app".into());
            o.insert("app".into(), native_app(i.get("app"))?);
        }
        "themed-logo" => {
            let logo = url_com(i.get("logoUrl"), &["http", "https", "data"])?;
            o.insert("_tag".into(), "themed-logo".into());
            o.insert("logoUrl".into(), logo.into());
            if let Some(u) = url_com(i.get("logoUrlDark"), &["http", "https", "data"]) {
                o.insert("logoUrlDark".into(), u.into());
            }
        }
        _ => return None,
    }
    Some(Value::Object(o))
}

fn activity_source(v: Option<&Value>) -> Option<Value> {
    let s = v?.as_object()?;
    let key = trimmed_max(s.get("key"), 512)?;
    let name = trimmed_max(s.get("name"), 160)?;
    let kind = s.get("kind").and_then(Value::as_str).filter(|k| matches!(*k, "browser" | "computer" | "integration"))?;
    let mut o = json!({"key": key, "name": name, "kind": kind});
    if let Some(i) = activity_icon(s.get("icon")) {
        o["icon"] = i;
    }
    Some(o)
}

/// `COMPUTER_USE_TOOL_SOURCE`.
pub fn computer_use_tool_source() -> Value {
    json!({"key": "computer-use", "name": "Computer Use", "kind": "computer"})
}

/// `extractToolActivityPresentation`.
pub fn extract_tool_activity_presentation(payload: &Value) -> Value {
    let p = payload.as_object();
    let g = |k: &str| p.and_then(|p| p.get(k));
    let retida = activity_source(g("toolSource"));
    let tipo_retido = retida.as_ref().and_then(|r| r["kind"].as_str().map(str::to_owned));
    let superficie: Option<String> = match g("toolSurface").and_then(Value::as_str) {
        Some(s @ ("browser" | "computer")) => Some(s.to_owned()),
        _ => match tipo_retido.as_deref() {
            Some(k @ ("computer" | "browser")) => Some(k.to_owned()),
            _ if g("type").and_then(Value::as_str) == Some("dynamic_tool") => {
                dynamic_tool_surface(g("toolName").and_then(Value::as_str), g("input").unwrap_or(&Value::Null)).map(str::to_owned)
            }
            _ => None,
        },
    };
    let origem = if superficie.as_deref() == Some("computer") && tipo_retido.as_deref() != Some("computer") {
        Some(computer_use_tool_source())
    } else {
        retida
    };
    let mut o = Map::new();
    if let Some(s) = superficie {
        o.insert("toolSurface".into(), s.into());
    }
    if let Some(i) = activity_icon(g("toolIcon")) {
        o.insert("toolIcon".into(), i);
    }
    if let Some(s) = origem {
        o.insert("toolSource".into(), s);
    }
    if let Some(img) = trimmed_max(g("viewedImagePath"), 4096) {
        if !img.contains(['\r', '\n']) && crate::contratos::preview_arquivo::is_workspace_image_preview_path(&img) {
            o.insert("viewedImagePath".into(), img.into());
        }
    }
    Value::Object(o)
}
