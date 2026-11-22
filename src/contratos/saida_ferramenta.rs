//! Saída de ferramenta (T3 `packages/shared/src/toolOutput.ts`): resumo compacto com orçamento, falha por texto e imagens.
//! Fica de fora: `htmlRender` e app MCP (sem os módulos `htmlRender`/`mcpApp`) e o nome canônico de ferramenta T3 MCP.

use crate::contratos::anexos::{MAX_IMAGE_BYTES, is_supported_image_mime_type};
use serde_json::{Map, Value};

pub const SEND_TO_USER_TOOL_NAME: &str = "send_to_user";
pub const SEND_TO_USER_MAX_LENGTH: usize = 4_000;
pub const MAX_TOOL_OUTPUT_IMAGES: usize = 8;
pub const MAX_TOOL_OUTPUT_IMAGE_BASE64_LENGTH: u64 = MAX_IMAGE_BYTES.div_ceil(3) * 4;

const MAX_PARSED_BYTES: usize = 16_384;
const MAX_METADATA_BYTES: usize = 8_192;
const MAX_ID_LENGTH: usize = 256;
const MAX_THREADS: usize = 100;
const MAX_CONTENT_BLOCKS: usize = 32;
const MAX_ENVELOPE_DEPTH: usize = 4;
const MAX_ENVELOPE_NODES: i64 = 128;
const TERMINAL_OUTPUT_MARKER: &str = "\nCommand output:\n";
const OPENCODE_CODE_MODE_TOOL_NAME: &str = "execute";

struct Budget {
    remaining_bytes: usize,
    remaining_nodes: i64,
    exceeded: bool,
}

impl Budget {
    fn new() -> Self {
        Budget { remaining_bytes: MAX_PARSED_BYTES, remaining_nodes: MAX_ENVELOPE_NODES, exceeded: false }
    }
}

#[derive(Default)]
struct Envelope {
    data: Option<Map<String, Value>>,
    failed: bool,
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn read_result(value: &Value, budget: &mut Budget, depth: usize) -> Envelope {
    let node = budget.remaining_nodes;
    budget.remaining_nodes -= 1;
    if depth > MAX_ENVELOPE_DEPTH || node <= 0 {
        budget.exceeded = true;
        return Envelope::default();
    }
    match value {
        Value::String(text) => {
            if utf16_len(text) > budget.remaining_bytes || text.len() > budget.remaining_bytes {
                budget.exceeded = true;
                return Envelope::default();
            }
            budget.remaining_bytes -= text.len();
            match serde_json::from_str::<Value>(text) {
                Ok(parsed) => read_result(&parsed, budget, depth + 1),
                Err(_) => Envelope::default(),
            }
        }
        Value::Array(blocks) => {
            if blocks.len() > MAX_CONTENT_BLOCKS {
                budget.exceeded = true;
                return Envelope::default();
            }
            let mut data = None;
            let mut failed = false;
            for block in blocks {
                let text = block.as_object().and_then(|o| o.get("text"));
                let inner = match text {
                    Some(Value::Object(o)) => match o.get("text") {
                        Some(t) if !t.is_null() => Some(t),
                        _ => text,
                    },
                    other => other,
                };
                let result = match inner {
                    Some(v) => read_result(v, budget, depth + 1),
                    None => read_result(&Value::Null, budget, depth + 1),
                };
                if data.is_none() {
                    data = result.data;
                }
                failed = failed || result.failed;
                if budget.exceeded {
                    break;
                }
            }
            Envelope { data, failed }
        }
        Value::Object(map) => {
            let failed = map.get("isError") == Some(&Value::Bool(true))
                || map.get("is_error") == Some(&Value::Bool(true))
                || map.get("_tag").and_then(Value::as_str) == Some("OrchestratorMcpFailure")
                || map.get("error").is_some_and(|e| !e.is_null());
            let terminal = map.get("output").and_then(Value::as_str).unwrap_or("");
            let tail = terminal.find(TERMINAL_OUTPUT_MARKER).map(|i| Value::String(terminal[i + TERMINAL_OUTPUT_MARKER.len()..].to_string()));
            let content = [map.get("structuredContent"), map.get("content")]
                .into_iter()
                .flatten()
                .find(|v| !v.is_null())
                .cloned()
                .or(tail);
            match content {
                Some(content) => {
                    let nested = read_result(&content, budget, depth + 1);
                    Envelope { data: nested.data, failed: failed || nested.failed }
                }
                None => Envelope { data: Some(map.clone()), failed },
            }
        }
        _ => Envelope::default(),
    }
}

fn bounded_id(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?;
    (utf16_len(text) <= MAX_ID_LENGTH && !text.trim().is_empty()).then(|| text.to_string())
}

fn safe_integer(value: &Value) -> Option<Value> {
    let n = value.as_number()?;
    if let Some(i) = n.as_i64() {
        return (i.unsigned_abs() <= 9_007_199_254_740_991).then(|| Value::from(i));
    }
    let f = n.as_f64()?;
    (f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0).then(|| Value::from(f as i64))
}

fn json_len(map: &Map<String, Value>) -> usize {
    serde_json::to_string(map).map(|s| s.len()).unwrap_or(0)
}

/// Resumo compacto da saída: só ids, contagens e marca de falha; nenhum corpo de resultado.
pub fn compact_dynamic_tool_output(value: &Value) -> Option<Map<String, Value>> {
    let mut budget = Budget::new();
    let result = read_result(value, &mut budget, 0);
    let mut output = Map::new();
    if result.failed {
        output.insert("isError".into(), Value::Bool(true));
    }
    let data = if budget.exceeded { None } else { result.data };
    if let Some(data) = data {
        for key in ["threadId", "messageId", "taskId", "scheduledTaskId"] {
            if let Some(id) = bounded_id(data.get(key)) {
                output.insert(key.into(), Value::String(id));
            }
        }
        if data.get("status").and_then(Value::as_str) == Some("rolled_back") {
            output.insert("status".into(), "rolled_back".into());
        }
        for key in ["linkedCount", "unlinkedCount"] {
            if let Some(count) = data.get(key).and_then(safe_integer) {
                output.insert(key.into(), count);
            }
        }
        if let Some(sent) = data.get("sentMessage").and_then(Value::as_str) {
            if !sent.trim().is_empty() && utf16_len(sent) <= SEND_TO_USER_MAX_LENGTH {
                output.insert("sentMessage".into(), sent.into());
            }
        }
        if let Some(id) = data.get("thread").and_then(Value::as_object).and_then(|t| bounded_id(t.get("threadId"))) {
            let mut thread = Map::new();
            thread.insert("threadId".into(), id.into());
            output.insert("thread".into(), Value::Object(thread));
        }
        if let Some(Value::Array(entries)) = data.get("threads") {
            let mut complete = entries.len() <= MAX_THREADS;
            let mut threads = Vec::new();
            if complete {
                for entry in entries {
                    let Some(entry) = entry.as_object() else {
                        complete = false;
                        break;
                    };
                    let id = bounded_id(entry.get("threadId"));
                    let rolled_back = entry.get("status").and_then(Value::as_str) == Some("rolled_back");
                    if id.is_none() && !rolled_back {
                        complete = false;
                        break;
                    }
                    let mut row = Map::new();
                    if let Some(id) = id {
                        row.insert("threadId".into(), id.into());
                    }
                    if rolled_back {
                        row.insert("status".into(), "rolled_back".into());
                    }
                    threads.push(Value::Object(row));
                }
            }
            if complete {
                output.insert("threads".into(), Value::Array(threads));
            } else {
                output.remove("threadId");
                output.remove("status");
            }
        }
    }
    if json_len(&output) > MAX_METADATA_BYTES {
        output.remove("threads");
        output.remove("threadId");
        output.remove("status");
    }
    (!output.is_empty()).then_some(output)
}

fn is_code_mode_or(tool_name: Option<&str>, expected: &str) -> bool {
    matches!(tool_name, Some(name) if name == OPENCODE_CODE_MODE_TOOL_NAME || name == expected)
}

/// Texto que `send_to_user` mostrou ao usuário. Só reconhece `execute` e o nome exato (sem o nome canônico T3 MCP).
pub fn sent_message_from_tool_item(tool_name: Option<&str>, output: &Value) -> Option<String> {
    if !is_code_mode_or(tool_name, SEND_TO_USER_TOOL_NAME) {
        return None;
    }
    let compact = compact_dynamic_tool_output(output)?;
    if compact.contains_key("isError") {
        return None;
    }
    compact.get("sentMessage").and_then(Value::as_str).map(str::to_string)
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn skip_space(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}

fn nonzero_number_at(chars: &[char], i: usize, word_boundary: bool) -> bool {
    if !matches!(chars.get(i), Some('1'..='9')) {
        return false;
    }
    let mut j = i;
    while matches!(chars.get(j), Some('0'..='9')) {
        j += 1;
    }
    !word_boundary || chars.get(j).is_none_or(|c| !is_word_char(*c))
}

fn occurrences(chars: &[char], needle: &str) -> Vec<usize> {
    let n: Vec<char> = needle.chars().collect();
    if chars.len() < n.len() {
        return Vec::new();
    }
    (0..=chars.len() - n.len()).filter(|&i| chars[i..i + n.len()] == n[..]).collect()
}

/// Alguns provedores marcam como concluído um comando cuja saída descreve falha.
pub fn tool_output_indicates_failure(text: &str) -> bool {
    let lower = text.to_lowercase();
    const HINTS: [&str; 9] = ["enoent", "no such", "no files found", "not found", "commandnotfound", "not recognized", "cannot find path", "cannot be found", "exit"];
    if !HINTS.iter().any(|h| lower.contains(h)) {
        return false;
    }
    const PHRASES: [&str; 8] = [
        "file not found",
        "no files found",
        "enoent",
        "no such file",
        "commandnotfoundexception",
        "command not found",
        "is not recognized as the name of a cmdlet",
        "a parameter cannot be found that matches parameter name",
    ];
    if PHRASES.iter().any(|p| lower.contains(p)) {
        return true;
    }
    if lower.contains("cannot find path") && lower.contains("because it does not exist") {
        return true;
    }
    if lower.contains("is not recognized") && lower.contains("the term '") {
        return true;
    }
    let chars: Vec<char> = lower.chars().collect();
    for prefix in ["exit with exit code", "exited with exit code"] {
        let len = prefix.chars().count();
        for at in occurrences(&chars, prefix) {
            let after = at + len;
            let digits = skip_space(&chars, after);
            if digits > after && nonzero_number_at(&chars, digits, false) {
                return true;
            }
        }
    }
    for at in occurrences(&chars, "exit code") {
        let after = at + "exit code".len();
        let spaced = skip_space(&chars, after);
        if spaced > after && nonzero_number_at(&chars, spaced, true) {
            return true;
        }
        if chars.get(spaced) == Some(&':') && nonzero_number_at(&chars, skip_space(&chars, spaced + 1), true) {
            return true;
        }
    }
    false
}

/// Se o comando falhou. O código de saída informado vale mais que o texto da saída.
pub fn command_indicates_failure(exit_code: Option<i64>, output_indicates_failure: Option<bool>, output: Option<&str>) -> bool {
    if let Some(code) = exit_code {
        return code != 0;
    }
    output_indicates_failure == Some(true)
        || output.is_some_and(|text| {
            let units: Vec<u16> = text.encode_utf16().take(32_768).collect();
            tool_output_indicates_failure(&String::from_utf16_lossy(&units))
        })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutputImage {
    pub mime_type: String,
    pub data: Option<String>,
}

/// Só imagens raster, para que SVG/HTML do agente não sejam servidos inline.
pub fn read_tool_output_image(block: &Value) -> Option<ToolOutputImage> {
    let object = block.as_object()?;
    if object.get("type").and_then(Value::as_str) != Some("image") {
        return None;
    }
    let source = object.get("source").filter(|s| s.is_object() || s.is_array()).map(|s| s.as_object());
    let (mime, data) = match source {
        Some(source) => {
            let source = source?;
            if source.get("type").and_then(Value::as_str) != Some("base64") {
                return None;
            }
            (source.get("media_type"), source.get("data"))
        }
        None => (object.get("mimeType"), object.get("data")),
    };
    let mime = mime?.as_str().filter(|m| is_supported_image_mime_type(m))?;
    Some(ToolOutputImage { mime_type: mime.to_lowercase(), data: data.and_then(Value::as_str).map(str::to_string) })
}

fn output_blocks(value: &Value) -> Vec<&Value> {
    match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(map) => match map.get("content") {
            Some(Value::Array(items)) => items.iter().collect(),
            _ => vec![value],
        },
        _ => vec![value],
    }
}

pub fn tool_output_image_blocks(value: &Value) -> Vec<&Value> {
    let mut blocks = Vec::new();
    for block in output_blocks(value) {
        if read_tool_output_image(block).is_none() {
            continue;
        }
        blocks.push(block);
        if blocks.len() == MAX_TOOL_OUTPUT_IMAGES {
            break;
        }
    }
    blocks
}

pub fn tool_output_images(value: &Value) -> Vec<ToolOutputImage> {
    tool_output_image_blocks(value).into_iter().filter_map(read_tool_output_image).collect()
}

pub fn mcp_tool_result_output(content: Option<&Value>, structured: Option<&Value>) -> Option<Value> {
    let empty = |v: &Value| match v {
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    };
    let structured = structured.filter(|s| !empty(s));
    if let (Some(s), Some(c)) = (structured.filter(|s| !s.is_null()), content) {
        if !tool_output_images(c).is_empty() {
            let mut both = Map::new();
            both.insert("content".into(), c.clone());
            both.insert("structuredContent".into(), s.clone());
            return Some(Value::Object(both));
        }
    }
    structured.filter(|s| !s.is_null()).or(content).cloned()
}

pub fn omit_tool_output_image_data(value: &Value) -> Value {
    let omit = |block: &Value| match read_tool_output_image(block) {
        Some(image) if image.data.is_some() => {
            let mut stripped = Map::new();
            stripped.insert("type".into(), "image".into());
            stripped.insert("mimeType".into(), image.mime_type.into());
            Value::Object(stripped)
        }
        _ => block.clone(),
    };
    match value {
        Value::Array(items) => Value::Array(items.iter().map(omit).collect()),
        Value::Object(map) => match map.get("content") {
            Some(Value::Array(items)) => {
                let mut copy = map.clone();
                copy.insert("content".into(), Value::Array(items.iter().map(omit).collect()));
                Value::Object(copy)
            }
            _ => omit(value),
        },
        _ => omit(value),
    }
}
