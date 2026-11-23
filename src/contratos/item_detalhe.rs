//! Detalhe de um item do registro de trabalho (T3 `packages/client-runtime/src/work-log/itemDetail.ts`).
//!
//! O item segue o JSON do contrato `OrchestrationV2TurnItem` (`type`, `status`, `updatedAt`,
//! `output`, `input`...). Texto de saída de comando, ferramenta dinâmica (com o embrulho de app MCP
//! e marcadores `[image]` para imagens sem prévia), busca de arquivo e busca na web; JSON
//! reformatado só quando reformatar não muda nenhum número; linhas da chamada (comando ou
//! argumentos); quando o item precisa de busca de detalhe e se tem detalhe para abrir.

use serde_json::Value;

use crate::contratos::comando_saida::command_item_output;
use crate::contratos::json_js::{self, Json};
use crate::contratos::saida_ferramenta::{mcp_tool_result_output, tool_output_image_blocks, tool_output_images};

const MAX_TEXT_BLOCK_DEPTH: usize = 4;
pub const MCP_APP_OUTPUT_KEY: &str = "t3McpApp";

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn is_summarized_value(v: &Value) -> bool {
    v.is_object() && v.get("truncated") == Some(&Value::Bool(true)) && v.get("summary").is_some_and(Value::is_string)
}

fn contains_ptr(blocks: &[&Value], v: &Value) -> bool {
    blocks.iter().any(|b| std::ptr::eq(*b, v))
}

fn text_from_blocks(value: &Value, depth: usize, image_blocks: &[&Value]) -> Option<String> {
    if depth > MAX_TEXT_BLOCK_DEPTH {
        return None;
    }
    match value {
        Value::String(t) => return Some(t.clone()),
        Value::Array(a) => {
            let parts: Option<Vec<String>> = a.iter().map(|b| text_from_blocks(b, depth + 1, image_blocks)).collect();
            return parts.map(|p| p.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n"));
        }
        Value::Object(_) => {}
        _ => return None,
    }
    let tipo = s(value, "type");
    if tipo == Some("text") {
        if let Some(t) = s(value, "text") {
            return Some(t.to_string());
        }
    }
    if tipo == Some("image") {
        return Some(if contains_ptr(image_blocks, value) { String::new() } else { "[image]".into() });
    }
    if tipo == Some("resource_link") {
        if let Some(u) = s(value, "uri") {
            return Some(u.to_string());
        }
    }
    if tipo == Some("resource") {
        if let Some(r) = value.get("resource").filter(|r| r.is_object()) {
            if let Some(t) = s(r, "text") {
                return Some(t.to_string());
            }
            if let Some(u) = s(r, "uri") {
                return Some(u.to_string());
            }
        }
    }
    let obj = value.as_object().unwrap();
    let keys: Vec<&String> = obj.keys().filter(|k| *k != "isError" && *k != "is_error").collect();
    if keys.len() == 1 && keys[0] == "content" {
        return text_from_blocks(&obj["content"], depth + 1, image_blocks);
    }
    if keys.len() == 2 && obj.contains_key("content") && obj.contains_key("structuredContent") {
        let content = &obj["content"];
        let text = text_from_blocks(content, depth + 1, image_blocks);
        let images: Vec<Value> = match content {
            Value::Array(a) => a.iter().filter(|b| s(b, "type") == Some("image")).cloned().collect(),
            _ => Vec::new(),
        };
        let structured = format_json_value(&obj["structuredContent"]);
        let texto_vazio = text.as_deref().map_or(true, |t| t.trim().is_empty());
        if let Some(structured) = structured {
            if !images.is_empty() || texto_vazio {
                // As imagens filtradas são as mesmas do conteúdo: o marcador depende de terem prévia.
                let refs: Vec<&Value> = match content {
                    Value::Array(a) => a.iter().filter(|b| s(b, "type") == Some("image")).collect(),
                    _ => Vec::new(),
                };
                let markers: Option<String> = {
                    let parts: Vec<String> = refs.iter().map(|b| if contains_ptr(image_blocks, b) { String::new() } else { "[image]".into() }).collect();
                    Some(parts.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n"))
                };
                return Some([Some(structured), markers].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n"));
            }
        }
        return if texto_vazio { None } else { text };
    }
    None
}

/// Divide em documentos separados por linha em branco (`/\n\s*\n/`).
fn split_documents(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut ini = 0;
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\n' {
            let mut j = i + 1;
            let mut achou = false;
            while j < b.len() && (b[j] as char).is_ascii_whitespace() {
                if b[j] == b'\n' {
                    achou = true;
                    // `\s*` é guloso: o separador vai até o último `\n` da sequência de brancos.
                    let mut k = j + 1;
                    let mut ultimo = j;
                    while k < b.len() && (b[k] as char).is_ascii_whitespace() {
                        if b[k] == b'\n' {
                            ultimo = k;
                        }
                        k += 1;
                    }
                    j = ultimo;
                    break;
                }
                j += 1;
            }
            if achou {
                out.push(&text[ini..i]);
                ini = j + 1;
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out.push(&text[ini..]);
    out
}

pub fn is_json_tool_text(text: &str) -> bool {
    if json_js::parse(text).is_some() {
        return true;
    }
    let docs = split_documents(text.trim());
    docs.len() > 1 && docs.iter().all(|d| json_js::parse(d).is_some())
}

/// Números do JSON que o `JSON.parse` arredondaria (inteiro além de 2^53) ou estouraria.
fn has_lossy_json_number(json: &str) -> bool {
    let b = json.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            continue;
        }
        let comeca = c.is_ascii_digit() || (c == b'-' && b.get(i + 1).is_some_and(u8::is_ascii_digit));
        if comeca {
            let ini = i;
            if c == b'-' {
                i += 1;
            }
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if matches!(b.get(i), Some(b'e' | b'E')) {
                let mut j = i + 1;
                if matches!(b.get(j), Some(b'+' | b'-')) {
                    j += 1;
                }
                if b.get(j).is_some_and(u8::is_ascii_digit) {
                    i = j;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let v: f64 = json[ini..i].parse().unwrap_or(f64::INFINITY);
            if !v.is_finite() || (v.fract() == 0.0 && v.abs() > 9_007_199_254_740_991.0) {
                return true;
            }
            continue;
        }
        i += 1;
    }
    false
}

fn pretty_json_text(text: &str) -> String {
    let trimmed = text.trim();
    if !trimmed.starts_with(['[', '{']) {
        return text.to_string();
    }
    if let Some(whole) = json_js::parse(trimmed) {
        return if has_lossy_json_number(trimmed) { text.to_string() } else { json_js::stringify_pretty(&whole) };
    }
    let docs: Option<Vec<Json>> = trimmed.split('\n').filter(|l| !l.trim().is_empty()).map(|l| json_js::parse(l.trim())).collect();
    match docs {
        Some(d) if !has_lossy_json_number(trimmed) => d.iter().map(json_js::stringify_pretty).collect::<Vec<_>>().join("\n\n"),
        _ => text.to_string(),
    }
}

fn format_json_value(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(t) if t.trim().is_empty() => None,
        _ => {
            let json = json_js::stringify_value_pretty(v);
            (json != "{}" && json != "[]").then_some(json)
        }
    }
}

fn format_tool_value(value: Option<&Value>, has_image_preview: bool, previewed: Option<Vec<&Value>>) -> Option<String> {
    let value = value?;
    if value.is_null() {
        return None;
    }
    if has_image_preview && s(value, "type") == Some("image") {
        return None;
    }
    let previewed = previewed.unwrap_or_else(|| tool_output_image_blocks(value));
    match text_from_blocks(value, 0, &previewed) {
        Some(t) => (!t.trim().is_empty()).then(|| pretty_json_text(&t)),
        None => format_json_value(value),
    }
}

/// As linhas da chamada: o comando, os argumentos chave/valor ou o texto dos argumentos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCallLines {
    pub command: Option<String>,
    pub args: Option<Vec<(String, String)>>,
    pub args_text: Option<String>,
}

/// `command: Some(..)` para comando; senão `args`.
pub fn tool_call_lines(command: Option<&str>, args: Option<&Value>) -> ToolCallLines {
    if let Some(c) = command {
        let c = c.trim();
        return ToolCallLines { command: (!c.is_empty()).then(|| c.to_string()), args: None, args_text: None };
    }
    if let Some(Value::Object(o)) = args {
        if !is_summarized_value(args.unwrap()) {
            // Vazio ou null pode ser o objetivo da chamada (limpar), então aparece.
            let entries: Vec<(String, String)> = o
                .iter()
                .map(|(k, v)| {
                    let t = match v {
                        Value::String(x) if !x.is_empty() => x.clone(),
                        other => other.to_string(),
                    };
                    (k.clone(), t)
                })
                .collect();
            return ToolCallLines { command: None, args: (!entries.is_empty()).then_some(entries), args_text: None };
        }
    }
    ToolCallLines { command: None, args: None, args_text: format_tool_value(args, false, None) }
}

fn tool_call_has_lines(l: &ToolCallLines) -> bool {
    l.command.is_some() || l.args.is_some() || l.args_text.is_some()
}

/// Item ao vivo mantém uma chave só: a linha aberta busca uma vez enquanto corre e outra no fim.
pub fn turn_item_detail_revision(item: &Value) -> String {
    match s(item, "status") {
        Some("idle" | "pending" | "running" | "waiting") => "live".into(),
        _ => s(item, "updatedAt").unwrap_or("").to_string(),
    }
}

fn omitted(item: &Value) -> bool {
    item.get("outputOmitted") == Some(&Value::Bool(true))
}

pub fn turn_item_needs_detail_fetch(item: &Value) -> bool {
    match s(item, "type") {
        Some("command_execution") => omitted(item),
        Some("dynamic_tool") => omitted(item) || item.get("input").is_some_and(is_summarized_value),
        _ => false,
    }
}

fn dynamic_tool_output_text(item: &Value) -> Option<String> {
    let output = item.get("output");
    let app = output.filter(|o| o.is_object() && o.get(MCP_APP_OUTPUT_KEY).is_some() && o.get("result").is_some());
    let Some(o) = app else {
        return format_tool_value(output, item.get("viewedImagePath").is_some(), None);
    };
    let result = &o["result"];
    if result.is_object() {
        let saida = mcp_tool_result_output(result.get("content"), result.get("structuredContent"));
        format_tool_value(saida.as_ref(), false, Some(Vec::new()))
    } else {
        format_tool_value(Some(result), false, Some(Vec::new()))
    }
}

fn nao_vazio(t: Option<&str>) -> Option<String> {
    t.map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

pub fn turn_item_output_text(item: &Value) -> Option<String> {
    match s(item, "type")? {
        "command_execution" => {
            let driver = item.get("nativeItemRef").and_then(|r| s(r, "driver")).unwrap_or("");
            let started = s(item, "startedAt").or_else(|| s(item, "updatedAt"));
            let out = command_item_output(driver, started, s(item, "output"))?;
            (!out.trim().is_empty()).then_some(out)
        }
        "dynamic_tool" => {
            if omitted(item) {
                None
            } else {
                dynamic_tool_output_text(item)
            }
        }
        "file_search" => {
            let results = item.get("results").and_then(Value::as_array).filter(|r| !r.is_empty())?;
            Some(
                results
                    .iter()
                    .map(|r| {
                        let linha = r.get("line").and_then(Value::as_i64).map(|l| format!(":{l}")).unwrap_or_default();
                        let cabeca = format!("{}{linha}", s(r, "fileName").unwrap_or(""));
                        [Some(cabeca), nao_vazio(s(r, "preview"))].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n")
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        }
        "web_search" => {
            let results = item.get("results").and_then(Value::as_array).filter(|r| !r.is_empty())?;
            Some(
                results
                    .iter()
                    .map(|r| {
                        let url = s(r, "url").unwrap_or("").to_string();
                        let titulo = nao_vazio(s(r, "title")).unwrap_or_else(|| url.clone());
                        let segundo = s(r, "title").filter(|t| !t.is_empty()).map(|_| url.clone());
                        [Some(titulo), segundo, nao_vazio(s(r, "snippet"))].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n")
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n"),
            )
        }
        _ => None,
    }
}

/// Recurso de imagem de saída de ferramenta (`AssetResource` `tool-output-image`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolOutputImageResource {
    pub thread_id: String,
    pub item_id: String,
    pub index: usize,
}

pub fn turn_item_output_images(item: &Value) -> Vec<ToolOutputImageResource> {
    if s(item, "type") != Some("dynamic_tool") || omitted(item) {
        return Vec::new();
    }
    let Some(output) = item.get("output") else { return Vec::new() };
    (0..tool_output_images(output).len())
        .map(|index| ToolOutputImageResource { thread_id: s(item, "threadId").unwrap_or("").into(), item_id: s(item, "id").unwrap_or("").into(), index })
        .collect()
}

fn len_of(item: &Value, k: &str) -> usize {
    item.get(k).and_then(Value::as_array).map_or(0, Vec::len)
}

fn has_text(item: &Value, k: &str) -> bool {
    s(item, k).is_some_and(|t| !t.trim().is_empty())
}

pub fn turn_item_has_detail(item: &Value) -> bool {
    match s(item, "type").unwrap_or("") {
        "reasoning" => has_text(item, "text"),
        "command_execution" => {
            tool_call_lines(Some(s(item, "input").unwrap_or("")), None).command.is_some()
                || omitted(item)
                || has_text(item, "output")
                || item.get("exitCode").and_then(Value::as_i64).is_some_and(|c| c != 0)
        }
        "file_change" | "checkpoint" | "fork" | "handoff" => true,
        "file_search" => len_of(item, "results") > 0 || has_text(item, "pattern"),
        "web_search" => len_of(item, "results") > 0 || len_of(item, "patterns") > 0,
        "dynamic_tool" => omitted(item) || tool_call_has_lines(&tool_call_lines(None, item.get("input"))),
        "approval_request" => has_text(item, "prompt"),
        "user_input_request" => len_of(item, "questions") > 0,
        "notification" => has_text(item, "detail"),
        "system_notice" => has_text(item, "message"),
        "error" => item.get("failure").is_some_and(|f| has_text(f, "message")),
        "proposed_plan" => has_text(item, "markdown"),
        "todo_list" => len_of(item, "steps") > 0,
        "subagent" => item.get("childThreadId").is_some_and(|c| !c.is_null()),
        _ => false,
    }
}
