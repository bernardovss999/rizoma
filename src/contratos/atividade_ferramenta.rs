//! Atividade de ferramenta na linha do tempo, do T3:
//! - `packages/shared/src/toolActivity.ts` (classifica comando/leitura/alteração/busca, junta atualizações ACP,
//!   acha comando e caminhos, título de ferramenta dinâmica, resumo e detalhe);
//! - `packages/shared/src/toolActivityCopy.ts` (os textos, aqui já em pt-BR).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use serde_json::{Map, Value};

type Registro = Map<String, Value>;

fn as_record(v: Option<&Value>) -> Option<&Registro> {
    v.and_then(Value::as_object)
}

fn as_trimmed(v: Option<&Value>) -> Option<String> {
    let t = v?.as_str()?.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// `claudeSkillInvocation`: a ferramenta `Skill` do Claude com o nome da skill e os argumentos.
pub fn claude_skill_invocation(tool: Option<&str>, input: &Value) -> Option<(String, Option<String>)> {
    if tool != Some("Skill") {
        return None;
    }
    let r = input.as_object();
    let nome = as_trimmed(r.and_then(|r| r.get("skill")))?;
    Some((nome, as_trimmed(r.and_then(|r| r.get("args")))))
}

pub fn is_javascript_repl_tool(tool: Option<&str>) -> bool {
    matches!(tool, Some("js" | "cua_repl.js" | "node_repl.js"))
}

fn usa_sky(code: &str) -> bool {
    if code.contains("\"@oai/sky\"") || code.contains("'@oai/sky'") || code.contains("\"@oai/sky'") || code.contains("'@oai/sky\"") {
        return true;
    }
    let b = code.as_bytes();
    let mut i = 0;
    while let Some(p) = code[i..].find("sky") {
        let at = i + p;
        let antes_ok = at == 0 || !(b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_');
        let resto = code[at + 3..].trim_start();
        if antes_ok && resto.starts_with('.') {
            return true;
        }
        i = at + 3;
    }
    false
}

/// `dynamicToolSurface`: o REPL de computador, ou um REPL de JS que usa `sky`.
pub fn dynamic_tool_surface(tool: Option<&str>, input: &Value) -> Option<&'static str> {
    if tool == Some("cua_repl.js") {
        return Some("computer");
    }
    let code = input.get("code").and_then(Value::as_str)?;
    (is_javascript_repl_tool(tool) && usa_sky(code)).then_some("computer")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TituloFerramentaDinamica {
    Title(String),
    ComputerUse,
    RunJavascript,
    Skill(String),
}

pub fn describe_dynamic_tool_title(tool: Option<&str>, input: &Value, retido: Option<&str>) -> Option<TituloFerramentaDinamica> {
    if is_javascript_repl_tool(tool) {
        let titulo = retido.map(str::trim).filter(|t| !t.is_empty());
        let significativo = titulo.filter(|t| {
            let l = t.to_lowercase();
            l != "js" && Some(l.as_str()) != tool.map(|x| x.to_lowercase()).as_deref()
        });
        let mostrado = as_trimmed(input.get("title")).or(significativo.map(str::to_owned));
        if let Some(m) = mostrado {
            return Some(TituloFerramentaDinamica::Title(m));
        }
        return Some(if dynamic_tool_surface(tool, input) == Some("computer") {
            TituloFerramentaDinamica::ComputerUse
        } else {
            TituloFerramentaDinamica::RunJavascript
        });
    }
    claude_skill_invocation(tool, input).map(|(n, _)| TituloFerramentaDinamica::Skill(n))
}

/// `dynamicToolTitle` (cópia em pt-BR).
pub fn dynamic_tool_title(tool: Option<&str>, input: &Value, retido: Option<&str>) -> Option<String> {
    Some(match describe_dynamic_tool_title(tool, input, retido)? {
        TituloFerramentaDinamica::Title(t) => t,
        TituloFerramentaDinamica::ComputerUse => "Uso do computador".to_owned(),
        TituloFerramentaDinamica::RunJavascript => "Executar JavaScript".to_owned(),
        TituloFerramentaDinamica::Skill(n) => format!("Skill: {n}"),
    })
}

fn normalize_command_value(v: Option<&Value>) -> Option<String> {
    if let Some(d) = as_trimmed(v) {
        return Some(d);
    }
    let partes: Vec<String> = v?.as_array()?.iter().filter_map(|e| as_trimmed(Some(e))).collect();
    (!partes.is_empty()).then(|| partes.join(" "))
}

/// Tira o `<exited with exit code N>` do fim.
fn strip_trailing_exit_code(v: Option<String>) -> Option<String> {
    let t = v?.trim().to_owned();
    if t.is_empty() {
        return None;
    }
    let baixo = t.to_lowercase();
    let mut saida = t.clone();
    if baixo.ends_with('>') {
        if let Some(p) = baixo.rfind("<exited with exit code ") {
            let num = &baixo[p + "<exited with exit code ".len()..baixo.len() - 1];
            if !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) {
                saida = t[..p].trim().to_owned();
            }
        }
    }
    (!saida.is_empty()).then_some(saida)
}

fn command_from_title(title: Option<&str>) -> Option<String> {
    let t = title?;
    let a = t.find('`')?;
    let b = t[a + 1..].find('`')?;
    let dentro = t[a + 1..a + 1 + b].trim();
    (b > 0 && !dentro.is_empty()).then(|| dentro.to_owned())
}

fn extract_tool_command(data: Option<&Registro>, title: Option<&str>) -> Option<String> {
    let g = |r: Option<&Registro>, k: &str| r.and_then(|r| r.get(k)).cloned();
    let item = as_record(data.and_then(|d| d.get("item")));
    let item_input = as_record(item.and_then(|i| i.get("input")));
    let item_result = as_record(item.and_then(|i| i.get("result")));
    let raw = as_record(data.and_then(|d| d.get("rawInput")));
    for c in [g(item, "command"), g(item_input, "command"), g(item_result, "command"), g(data, "command"), g(raw, "command")] {
        if let Some(v) = normalize_command_value(c.as_ref()) {
            return Some(v);
        }
    }
    let exe = as_trimmed(raw.and_then(|r| r.get("executable")));
    let args = normalize_command_value(raw.and_then(|r| r.get("args")));
    match (exe, args) {
        (Some(e), Some(a)) => Some(format!("{e} {a}")),
        (Some(e), None) => Some(e),
        _ => command_from_title(title),
    }
}

const PATH_KEYS: [&str; 8] = ["path", "filePath", "file_path", "relativePath", "filename", "fileName", "newPath", "oldPath"];

fn collect_paths(v: &Value, paths: &mut Vec<String>, depth: usize) {
    if depth > 4 || paths.len() >= 8 {
        return;
    }
    if let Some(a) = v.as_array() {
        for e in a {
            collect_paths(e, paths, depth + 1);
            if paths.len() >= 8 {
                return;
            }
        }
        return;
    }
    let Some(r) = v.as_object() else { return };
    for k in PATH_KEYS {
        if let Some(c) = as_trimmed(r.get(k)) {
            if !paths.contains(&c) {
                paths.push(c);
                if paths.len() >= 8 {
                    return;
                }
            }
        }
    }
    for k in ["locations", "item", "input", "result", "rawInput", "data", "changes"] {
        if let Some(n) = r.get(k) {
            collect_paths(n, paths, depth + 1);
            if paths.len() >= 8 {
                return;
            }
        }
    }
}

/// `collectToolFilePaths`: até 8 caminhos, sem repetir, até 4 níveis.
pub fn collect_tool_file_paths(data: &Value) -> Vec<String> {
    let mut p = Vec::new();
    collect_paths(data, &mut p, 0);
    p
}

fn has_keys(r: Option<&Registro>) -> bool {
    r.is_some_and(|r| !r.is_empty())
}

/// `mergeToolActivityData`: nulo apaga o campo; `rawInput` vazio mantém o anterior; não vazio substitui.
pub fn merge_tool_activity_data(anterior: &Value, novo: &Value) -> Option<Value> {
    let ant = anterior.as_object();
    let Some(nov) = novo.as_object() else { return ant.map(|a| Value::Object(a.clone())) };
    let mut m = ant.cloned().unwrap_or_default();
    for (k, v) in nov {
        m.insert(k.clone(), v.clone());
    }
    m.retain(|_, v| !v.is_null());
    let Some(ant) = ant else { return Some(Value::Object(m)) };
    if nov.get("rawInput").is_some_and(Value::is_null) {
        return Some(Value::Object(m));
    }
    let ai = as_record(ant.get("rawInput"));
    let ni = as_record(nov.get("rawInput"));
    let raw = if has_keys(ni) { ni } else { ai.or(ni) };
    match raw {
        Some(r) if !r.is_empty() => {
            m.insert("rawInput".into(), Value::Object(r.clone()));
        }
        _ => {
            m.remove("rawInput");
        }
    }
    Some(Value::Object(m))
}

fn normalize_equivalent(v: Option<&str>) -> Option<String> {
    let t = v?.trim();
    if t.is_empty() {
        return None;
    }
    let mut s = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let baixo = s.to_lowercase();
    for suf in ["completed", "complete", "started"] {
        if baixo.ends_with(suf) && baixo.len() > suf.len() && baixo[..baixo.len() - suf.len()].ends_with(' ') {
            s.truncate(s.len() - suf.len());
            break;
        }
    }
    Some(s.trim().to_owned())
}

fn is_equivalent(a: Option<&str>, b: Option<&str>) -> bool {
    match (normalize_equivalent(a), normalize_equivalent(b)) {
        (Some(x), Some(y)) => x.to_lowercase() == y.to_lowercase(),
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcaoFerramenta {
    Command,
    Read,
    FileChange,
    Search,
    Other,
}

fn tool_name_token(v: Option<String>) -> Option<String> {
    let t = v?;
    if t.contains("__") || t.contains('.') || t.contains('/') {
        return None;
    }
    Some(t.chars().filter(|c| !matches!(c, '_' | '-') && !c.is_whitespace()).collect::<String>().to_lowercase())
}

/// `classifyToolActivity`: pelo tipo do item, pelo tipo do pedido e pelo nome da ferramenta (sem ler o título).
pub fn classify_tool_activity(item_type: Option<&str>, request_kind: Option<&str>, data: Option<&Value>) -> AcaoFerramenta {
    let d = data.and_then(Value::as_object);
    let rk = request_kind.map(|r| r.trim().to_lowercase()).filter(|r| !r.is_empty());
    let kind = as_trimmed(d.and_then(|d| d.get("kind"))).map(|k| k.to_lowercase());
    let tool = tool_name_token(
        as_trimmed(d.and_then(|d| d.get("toolName"))).or_else(|| as_trimmed(as_record(d.and_then(|d| d.get("item"))).and_then(|i| i.get("tool")))),
    );
    let (rk, kind, tool) = (rk.as_deref(), kind.as_deref(), tool.as_deref());
    match item_type {
        Some("command_execution") => return AcaoFerramenta::Command,
        Some("image_view") => return AcaoFerramenta::Read,
        Some("file_change") => return AcaoFerramenta::FileChange,
        Some("web_search") => return AcaoFerramenta::Search,
        _ => {}
    }
    if rk == Some("command") || kind == Some("execute") {
        return AcaoFerramenta::Command;
    }
    if rk == Some("file-change") || matches!(kind, Some("edit" | "move" | "delete" | "write")) {
        return AcaoFerramenta::FileChange;
    }
    if kind == Some("search") || matches!(tool, Some("find" | "grep" | "glob" | "rg" | "ls")) {
        return AcaoFerramenta::Search;
    }
    if rk == Some("file-read") || kind == Some("read") {
        return AcaoFerramenta::Read;
    }
    if matches!(tool, Some("terminal" | "bash" | "shell")) {
        return AcaoFerramenta::Command;
    }
    if matches!(tool, Some("read" | "readfile")) {
        return AcaoFerramenta::Read;
    }
    AcaoFerramenta::Other
}

const SEARCH_QUERY_KEYS: [&str; 6] = ["pattern", "query", "searchTerm", "regex", "grep", "needle"];
const SEARCH_GLOB_KEYS: [&str; 6] = ["glob", "globPattern", "glob_pattern", "include", "filePattern", "file_pattern"];
const SEARCH_TARGET_KEYS: [&str; 6] = ["path", "target_directory", "targetDirectory", "directory", "cwd", "root"];

fn first_input(r: Option<&Registro>, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| as_trimmed(r?.get(*k)))
}

/// (consulta, glob, alvo) da ferramenta de busca.
pub fn search_tool_label_parts(data: Option<&Value>) -> (Option<String>, Option<String>, Option<String>) {
    let d = data.and_then(Value::as_object);
    let candidatos = [
        d.and_then(|d| d.get("rawInput")),
        d.and_then(|d| d.get("input")),
        as_record(d.and_then(|d| d.get("item"))).and_then(|i| i.get("input")),
    ];
    let input = candidatos.into_iter().map(as_record).find(|r| has_keys(*r)).flatten().or(d);
    let alvo = first_input(input, &SEARCH_TARGET_KEYS)
        .and_then(|v| v.split(['\\', '/']).filter(|p| !p.is_empty() && *p != ".").last().map(str::to_owned));
    (first_input(input, &SEARCH_QUERY_KEYS), first_input(input, &SEARCH_GLOB_KEYS), alvo)
}

pub fn format_search_tool_label(data: Option<&Value>) -> Option<String> {
    Some(match search_tool_label_parts(data) {
        (Some(q), _, Some(t)) => format!("Buscou {q} em {t}"),
        (None, Some(g), Some(t)) => format!("Buscou arquivos {g} em {t}"),
        (None, Some(g), None) => format!("Buscou arquivos {g}"),
        (Some(q), _, None) => format!("Buscou {q}"),
        (None, None, Some(t)) => format!("Buscou em {t}"),
        (None, None, None) => return None,
    })
}

pub fn format_read_tool_label(path: &str, extra: usize) -> String {
    let t = path.trim();
    let suf = if extra > 0 { format!(" +{extra}") } else { String::new() };
    if t.is_empty() { format!("Leu arquivo{suf}") } else { format!("Leu {t}{suf}") }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApresentacaoFerramenta {
    pub summary: String,
    pub detail: Option<String>,
}

/// `deriveToolActivityPresentation`.
pub fn derive_tool_activity_presentation(
    item_type: Option<&str>,
    title: Option<&str>,
    detail: Option<&str>,
    data: Option<&Value>,
    fallback: Option<&str>,
) -> ApresentacaoFerramenta {
    let title = title.map(str::trim).filter(|t| !t.is_empty());
    let detail = strip_trailing_exit_code(detail.map(str::to_owned));
    let fallback = fallback.map(str::trim).filter(|t| !t.is_empty()).unwrap_or("Ferramenta");
    let d = data.and_then(Value::as_object);
    let command = extract_tool_command(d, title);
    let primeiro = data.and_then(|v| collect_tool_file_paths(v).into_iter().next());
    let ap = |s: String, det: Option<String>| ApresentacaoFerramenta { summary: s, detail: det };
    match classify_tool_activity(item_type, None, data) {
        AcaoFerramenta::Command => ap("Executou comando".into(), command),
        AcaoFerramenta::Read => ap(primeiro.map(|p| format_read_tool_label(&p, 0)).unwrap_or_else(|| "Leu arquivo".into()), None),
        AcaoFerramenta::FileChange => ap("Alterou arquivos".into(), primeiro),
        AcaoFerramenta::Search => ap(format_search_tool_label(data).unwrap_or_else(|| "Buscou arquivos".into()), None),
        AcaoFerramenta::Other => {
            let resumo = title.unwrap_or(fallback).to_owned();
            match detail {
                Some(det) if !is_equivalent(Some(&det), title) && !is_equivalent(Some(&det), Some(fallback)) => ap(resumo, Some(det)),
                _ => ap(resumo, None),
            }
        }
    }
}
