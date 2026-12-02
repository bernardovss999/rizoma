//! Leitura das linhas de transcrição do Claude Code e do Codex: um registro por pedido ao modelo.

use super::*;

pub(super) fn n(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)).unwrap_or(0)
}

/// Um pedido ao modelo lido de uma linha.
#[derive(Clone, Debug, PartialEq)]
pub struct Rec {
    pub key: Option<String>,
    pub ms: i64,
    pub model: String,
    pub surface: String,
    pub tokens: Tokens,
}

/// Uma linha da transcrição do Claude Code. Linhas sem `"usage"` nem são decodificadas.
pub fn parse_claude_line(line: &str) -> Vec<Rec> {
    if !line.contains("\"usage\"") || !line.contains("\"assistant\"") {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    if v["type"] != "assistant" {
        return Vec::new();
    }
    let message = &v["message"];
    let usage = &message["usage"];
    if !usage.is_object() {
        return Vec::new();
    }
    let Some(ms) = v["timestamp"].as_str().and_then(parse_rfc3339) else { return Vec::new() };
    let model = message["model"].as_str().unwrap_or_default();
    if model.is_empty() || model == "<synthetic>" {
        return Vec::new();
    }
    let key = match (message["id"].as_str(), v["requestId"].as_str()) {
        (None, None) => None,
        (a, b) => Some(format!("{}:{}", a.unwrap_or_default(), b.unwrap_or_default())),
    };
    let surface = v["entrypoint"].as_str().unwrap_or("desconhecida").to_owned();
    let tokens = |u: &Value| Tokens {
        uncached: n(&u["input_tokens"]),
        cache_read: n(&u["cache_read_input_tokens"]),
        cache_write: n(&u["cache_creation_input_tokens"]),
        output: n(&u["output_tokens"]),
        reasoning: 0,
        requests: 1,
        reported_usd: v["costUSD"].as_f64().unwrap_or(0.0),
    };
    let mut out = vec![Rec { key: key.clone(), ms, model: model.to_owned(), surface: surface.clone(), tokens: tokens(usage) }];
    if let Some(iterations) = usage["iterations"].as_array() {
        for (i, it) in iterations.iter().enumerate() {
            if it["type"] != "advisor_message" {
                continue;
            }
            let advisor = it["model"].as_str().unwrap_or_default();
            if advisor.is_empty() || advisor == "<synthetic>" {
                continue;
            }
            let mut t = tokens(it);
            t.reported_usd = 0.0;
            out.push(Rec { key: key.as_ref().map(|k| format!("{k}:advisor:{i}")), ms, model: advisor.to_owned(), surface: surface.clone(), tokens: t });
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CodexState {
    pub model: String,
    pub saw_meta: bool,
    pub source: String,
    pub last_cumulative: Option<[u64; 5]>,
    pub last_signature: Option<[u64; 5]>,
    pub ledger_active: bool,
}

pub(super) fn codex_usage(v: &Value) -> Option<[u64; 5]> {
    let input = v["input_tokens"].as_u64()?;
    let output = v["output_tokens"].as_u64()?;
    let cached = n(&v["cached_input_tokens"]);
    let write = n(&v["cache_write_input_tokens"]);
    let reasoning = n(&v["reasoning_output_tokens"]);
    (cached + write <= input && reasoning <= output).then_some([input, cached, write, output, reasoning])
}

pub(super) fn codex_tokens(u: [u64; 5]) -> Tokens {
    Tokens { uncached: u[0] - u[1] - u[2], cache_read: u[1], cache_write: u[2], output: u[3], reasoning: u[4], requests: 1, reported_usd: 0.0 }
}

/// Uma linha do rollout do Codex (`~/.codex/sessions`).
pub fn parse_codex_line(line: &str, state: &mut CodexState) -> Vec<Rec> {
    let interesting = ["\"token_count\"", "\"token_usage_record\"", "\"turn_context\"", "\"session_meta\""];
    if !interesting.iter().any(|m| line.contains(m)) {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    let payload = &v["payload"];
    let ms = v["timestamp"].as_str().and_then(parse_rfc3339);
    match v["type"].as_str() {
        Some("session_meta") => {
            if !state.saw_meta {
                state.saw_meta = true;
                state.source = payload["originator"].as_str().or(payload["source"].as_str()).unwrap_or("codex").to_owned();
            }
            return Vec::new();
        }
        Some("turn_context") => {
            state.ledger_active = false;
            if let Some(model) = payload["model"].as_str() {
                state.model = model.to_owned();
            }
            return Vec::new();
        }
        Some("token_usage_record") => {
            let (Some(ms), Some(u)) = (ms, codex_usage(&payload["usage"])) else { return Vec::new() };
            if state.model.is_empty() {
                return Vec::new();
            }
            state.ledger_active = true;
            let prev = state.last_cumulative.unwrap_or_default();
            state.last_cumulative = Some([prev[0] + u[0], prev[1] + u[1], prev[2] + u[2], prev[3] + u[3], prev[4] + u[4]]);
            let key = payload["response_id"].as_str().map(|id| format!("codex:{id}"));
            return vec![Rec { key, ms, model: state.model.clone(), surface: state.source.clone(), tokens: codex_tokens(u) }];
        }
        _ => {}
    }
    if payload["type"] != "token_count" {
        return Vec::new();
    }
    let info = &payload["info"];
    let (Some(ms), false) = (ms, state.model.is_empty()) else { return Vec::new() };
    let cumulative = codex_usage(&info["total_token_usage"]);
    if state.ledger_active {
        if cumulative.is_some() {
            state.last_cumulative = cumulative;
        }
        return Vec::new();
    }
    let Some(last) = codex_usage(&info["last_token_usage"]) else { return Vec::new() };
    if last[0] + last[3] == 0 {
        state.last_signature = None;
        return Vec::new();
    }
    if let Some(c) = cumulative {
        // O mesmo total acumulado repetido: é a mesma contagem reenviada.
        if state.last_cumulative == Some(c) {
            return Vec::new();
        }
        state.last_cumulative = Some(c);
    } else if state.last_signature == Some(last) {
        return Vec::new();
    }
    state.last_signature = Some(last);
    vec![Rec { key: None, ms, model: state.model.clone(), surface: state.source.clone(), tokens: codex_tokens(last) }]
}
