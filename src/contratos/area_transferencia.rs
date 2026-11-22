//! Fragmento de contexto no clipboard do compositor.
//! Espelha `packages/contracts/src/composerContextClipboard.ts` e
//! `packages/shared/src/composerContextClipboard.ts`.

use serde_json::{Map, Value};

use super::contexto::decode_composer_record;

pub const CLIPBOARD_MIME: &str = "web application/x-t3-context-fragment+json";
const MAX_FRAGMENT_CHARS: usize = 16_000_000;
const MAX_RECORDS: usize = 200;
const HTML_SLACK: usize = 4096;

pub fn encode_composer_context_fragment(fragment: &Value) -> Option<String> {
    let encoded = serde_json::to_string(fragment).ok()?;
    (encoded.chars().count() <= MAX_FRAGMENT_CHARS).then_some(encoded)
}

pub fn decode_composer_context_fragment(raw: Option<&str>) -> Option<Value> {
    let raw = raw?;
    if raw.is_empty() || raw.chars().count() > MAX_FRAGMENT_CHARS {
        return None;
    }
    let value: Value = serde_json::from_str(raw).ok()?;
    decode_fragment(&value)
}

pub fn encode_composer_context_clipboard_html(text: &str, fragment: &str, html: Option<&str>) -> String {
    let encoded = encode_uri_component(fragment);
    if let Some(html) = html {
        return format!(r#"<div data-t3-context-fragment="{encoded}">{html}</div>"#);
    }
    let escaped = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(r#"<pre data-t3-context-fragment="{encoded}">{escaped}</pre>"#)
}

pub fn decode_composer_context_clipboard_html(html: Option<&str>) -> Option<Value> {
    let html = html?;
    if html.chars().count() > MAX_FRAGMENT_CHARS * 9 + HTML_SLACK {
        return None;
    }
    let encoded = fragment_attribute(html)?;
    let decoded = decode_uri_component(encoded)?;
    decode_composer_context_fragment(Some(&decoded))
}

fn decode_fragment(value: &Value) -> Option<Value> {
    let object = value.as_object()?;
    if object.get("version")?.as_u64()? != 1 {
        return None;
    }
    let source = object.get("source")?.as_object()?;
    let environment_id = trimmed(source.get("environmentId")?.as_str()?)?;
    let mut source_out = Map::new();
    source_out.insert("environmentId".into(), Value::String(environment_id));
    for key in ["threadId", "messageId"] {
        if let Some(value) = source.get(key) {
            source_out.insert(key.into(), Value::String(trimmed(value.as_str()?)?));
        }
    }
    let records = object.get("records")?.as_array()?;
    if records.len() > MAX_RECORDS {
        return None;
    }
    let kept = records.iter().filter_map(decode_composer_record).collect();
    let mut out = Map::new();
    out.insert("version".into(), Value::from(1));
    out.insert("source".into(), Value::Object(source_out));
    out.insert("records".into(), Value::Array(kept));
    Some(Value::Object(out))
}

fn trimmed(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn fragment_attribute(html: &str) -> Option<&str> {
    let marker = "data-t3-context-fragment=";
    let start = html.find(marker)? + marker.len();
    let quote = html[start..].chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let body = &html[start + quote.len_utf8()..];
    let end = body.find(quote)?;
    Some(&body[..end])
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(*byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode_uri_component(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(out).ok()
}
