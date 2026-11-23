//! Utilitários pequenos do T3:
//! - `packages/shared/src/String.ts` (`truncate` por ponto de código, depois de aparar);
//! - `packages/shared/src/Struct.ts` (`deepMerge`: objeto com objeto se funde; `undefined` não apaga);
//! - `packages/client-runtime/src/diffCount.ts` (contagem do diff no formato do idioma, pt-BR: `1.234`);
//! - `packages/client-runtime/src/state/threadRetention.ts` (snapshot ocioso vive 5 min);
//! - `packages/shared/src/terminalLabels.ts` e `terminalLabelsCopy.ts` (número do terminal, rótulo,
//!   próximo id livre e rótulo da sessão: processo rodando ou "Terminal N" traduzido);
//! - `packages/client-runtime/src/work-log/userInput.ts` (respostas a perguntas sem o envelope de contexto);
//! - `composerContextProviderTextForDisplay` de `packages/shared/src/composerContextReferences.ts`.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// `truncate(text, maxLength = 50)`.
pub fn truncate(text: &str, max: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= max {
        return t.to_owned();
    }
    format!("{}...", t.chars().take(max).collect::<String>())
}

/// `deepMerge`: só objetos se fundem; arrays e escalares do remendo substituem.
pub fn deep_merge(atual: &Value, remendo: &Value) -> Value {
    let (Some(a), Some(r)) = (atual.as_object(), remendo.as_object()) else { return remendo.clone() };
    let mut n: Map<String, Value> = a.clone();
    for (k, v) in r {
        let fundido = match n.get(k) {
            Some(e) if e.is_object() && v.is_object() => deep_merge(e, v),
            _ => v.clone(),
        };
        n.insert(k.clone(), fundido);
    }
    Value::Object(n)
}

/// `formatDiffCount` com o formato numérico do pt-BR (ponto nos milhares).
pub fn format_diff_count(n: i64) -> String {
    let d = n.unsigned_abs().to_string();
    let mut o = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    if n < 0 { format!("-{o}") } else { o }
}

pub const THREAD_SNAPSHOT_IDLE_TTL_MS: u64 = 5 * 60_000;

/// O snapshot de uma conversa sem ninguém olhando sai da memória depois do TTL.
pub fn snapshot_expirado(ocioso_desde_ms: u64, agora_ms: u64) -> bool {
    agora_ms.saturating_sub(ocioso_desde_ms) >= THREAD_SNAPSHOT_IDLE_TTL_MS
}

fn uuid_valido(s: &str) -> bool {
    let partes: Vec<&str> = s.split('-').collect();
    partes.len() == 5
        && partes.iter().zip([8, 4, 4, 4, 12]).all(|(p, n)| p.len() == n && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// `terminalNumber`: `term-N` ou `terminal-N`, com um UUID opcional no fim.
pub fn terminal_number(id: &str) -> Option<String> {
    let baixo = id.to_ascii_lowercase();
    let resto = baixo.strip_prefix("terminal-").or_else(|| baixo.strip_prefix("term-"))?;
    let digitos: String = resto.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digitos.is_empty() {
        return None;
    }
    let depois = &resto[digitos.len()..];
    (depois.is_empty() || depois.strip_prefix('-').is_some_and(uuid_valido)).then_some(digitos)
}

/// `getTerminalLabel` (o rótulo "Terminal N" é igual em pt-BR).
pub fn get_terminal_label(id: &str) -> String {
    terminal_number(id).map(|n| format!("Terminal {n}")).unwrap_or_else(|| id.to_owned())
}

/// `nextTerminalId`: o menor `term-N` livre; sem metadados, um sufixo único evita sessões não vistas.
pub fn next_terminal_id(existentes: &[&str], sufixo: Option<&str>) -> String {
    let usados: Vec<Option<String>> = existentes.iter().map(|i| terminal_number(i)).collect();
    let mut n = 1;
    while usados.contains(&Some(n.to_string())) {
        n += 1;
    }
    match sufixo {
        Some(s) => format!("term-{n}-{s}"),
        None => format!("term-{n}"),
    }
}

/// `resolveTerminalSessionLabel`: o nome do processo, ou o padrão ocioso (em inglês do servidor) traduzido.
pub fn resolve_terminal_session_label(id: &str, rotulo: Option<(&str, bool)>, traduz: impl Fn(&str) -> String) -> String {
    let local = || terminal_number(id).map(|n| traduz(&n)).unwrap_or_else(|| id.to_owned());
    match rotulo {
        Some((l, rodando)) => {
            let t = l.trim();
            let ocioso = !rodando && t == get_terminal_label(id);
            if !t.is_empty() && !ocioso { t.to_owned() } else { local() }
        }
        None => local(),
    }
}

fn escape_attribute(v: &str) -> String {
    v.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

const ENVELOPE_CLOSE: &str = "</t3_context>";
const MARKER_ENVELOPE_PREFIX: &str = "\n\n<t3_context version=\"1\">\n<context kind=\"";

/// Casa `\[([A-Z][^[\]:;\n]*): ([^[\];\n]*); ref=([^[\]\s]+)\]` começando em `i`; devolve (fim, rótulo, valor, ref).
fn marcador(t: &str, i: usize) -> Option<(usize, &str, &str, &str)> {
    let r = t[i..].strip_prefix('[')?;
    let base = i + 1;
    if !r.starts_with(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    let dois = r.find(": ")?;
    let tipo = &r[..dois];
    if tipo.contains(['[', ']', ':', ';', '\n']) {
        return None;
    }
    let r2 = &r[dois + 2..];
    let pv = r2.find("; ref=")?;
    let valor = &r2[..pv];
    if valor.contains(['[', ']', ';', '\n']) {
        return None;
    }
    let r3 = &r2[pv + 6..];
    let fecha = r3.find(']')?;
    let refe = &r3[..fecha];
    if refe.is_empty() || refe.contains(|c: char| c == '[' || c.is_whitespace()) {
        return None;
    }
    let fim = base + dois + 2 + pv + 6 + fecha + 1;
    Some((fim, tipo, valor, refe))
}

/// `composerContextProviderTextForDisplay`: só tira o envelope logo depois do próprio marcador; XML digitado fica.
pub fn composer_context_provider_text_for_display(t: &str) -> String {
    let mut out = String::new();
    let mut cursor = 0;
    let mut i = 0;
    while i < t.len() {
        if !t.is_char_boundary(i) || t.as_bytes()[i] != b'[' {
            i += 1;
            continue;
        }
        let Some((fim, tipo, valor, refe)) = marcador(t, i) else {
            i += 1;
            continue;
        };
        let ok = t[fim..].starts_with(MARKER_ENVELOPE_PREFIX)
            && t[fim + MARKER_ENVELOPE_PREFIX.len()..].find('"').is_some_and(|k| {
                let kind_end = fim + MARKER_ENVELOPE_PREFIX.len() + k;
                t[kind_end + 1..].starts_with(&format!(" id=\"{}\"", escape_attribute(refe)))
                    && t[kind_end..].find(ENVELOPE_CLOSE).is_some_and(|c| {
                        out.push_str(&t[cursor..i]);
                        out.push_str(&format!("[{tipo}: {valor}]"));
                        cursor = kind_end + c + ENVELOPE_CLOSE.len();
                        true
                    })
            });
        i = if ok { cursor } else { fim };
    }
    out.push_str(&t[cursor..]);
    out
}

/// Resposta de pergunta guardada no histórico (`UserInputAttachmentAnswerPayload`).
#[derive(Clone, Debug, Default)]
pub struct RespostaPergunta {
    pub answers: BTreeMap<String, Value>,
    pub attachments_by_question_id: BTreeMap<String, Vec<String>>,
    pub question_text_by_id: BTreeMap<String, String>,
}

fn espacos(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `getQuestionAnswerText`.
pub fn get_question_answer_text(v: &Value) -> String {
    match v {
        Value::String(s) => composer_context_provider_text_for_display(s),
        Value::Array(a) => a.iter().map(get_question_answer_text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
        Value::Object(o) => o.get("answers").map(get_question_answer_text).unwrap_or_default(),
        _ => String::new(),
    }
}

pub fn get_question_text_preview(r: &RespostaPergunta) -> String {
    r.question_text_by_id.values().map(|t| espacos(t)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
}

pub fn get_question_answer_preview(r: &RespostaPergunta) -> String {
    let respostas: Vec<String> = r.answers.values().map(get_question_answer_text).filter(|s| !s.is_empty()).collect();
    let anexos: Vec<&String> = r.attachments_by_question_id.values().flatten().collect();
    let bruto = if !respostas.is_empty() {
        respostas.join(" · ")
    } else if !anexos.is_empty() {
        anexos.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
    } else {
        r.question_text_by_id.values().cloned().collect::<Vec<_>>().join(" · ")
    };
    espacos(&bruto)
}

pub fn has_question_answer(r: &RespostaPergunta) -> bool {
    r.answers.values().any(|v| !get_question_answer_text(v).is_empty()) || r.attachments_by_question_id.values().any(|a| !a.is_empty())
}
