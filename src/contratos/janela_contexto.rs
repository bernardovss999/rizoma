//! Janela de contexto da conversa (T3 `packages/client-runtime/src/state/contextWindow.ts`).
//!
//! Último uso de tokens do provedor ativo (com o uso herdado de um fork ainda não iniciado), o
//! retrato da janela (compactação concluída depois do último uso, uso ao vivo, uso guardado na
//! conversa do provedor, ou a última compactação), se o diálogo de retomada do Claude foi
//! respondido com "Don't ask again", se cabe oferecer compactar ao voltar, e quantos tokens um
//! envio simples numa conversa ociosa compacta antes. Os objetos seguem o JSON do contrato.

use serde_json::Value;

use crate::contratos::compactacao_claude::{is_claude_resume_compaction_question, NEVER_ANSWER, SUGGESTION_MIN_TOKENS};
use crate::contratos::data_iso::parse_iso_ms;

/// Cache de 1 h do Claude mais folga.
pub const CLAUDE_RESUME_COMPACTION_FALLBACK_MS: i64 = 70 * 60_000;

/// `/compact` digitado (com ou sem instruções) já é a compactação.
pub fn is_compact_command(text: &str) -> bool {
    let Some(prefix) = text.get(..8) else { return false };
    if !prefix.eq_ignore_ascii_case("/compact") {
        return false;
    }
    text[8..].chars().next().map_or(true, char::is_whitespace)
}

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|n| n.is_finite())
}

fn ms(t: Option<&str>) -> f64 {
    t.and_then(parse_iso_ms).map_or(f64::NAN, |m| m as f64)
}

/// Retrato da janela de contexto (`ContextWindowSnapshot`), só com os campos que a tela usa.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextWindowSnapshot {
    pub used_tokens: f64,
    pub total_processed_tokens: Option<f64>,
    pub max_tokens: Option<f64>,
    pub remaining_tokens: Option<f64>,
    pub used_percentage: Option<f64>,
    pub remaining_percentage: Option<f64>,
    pub input_tokens: Option<f64>,
    pub cached_input_tokens: Option<f64>,
    pub output_tokens: Option<f64>,
    pub reasoning_output_tokens: Option<f64>,
    pub compacts_automatically: Option<bool>,
    pub auto_compact_threshold: Option<f64>,
    pub updated_at: String,
}

fn porcentagens(used: f64, max: Option<f64>) -> (Option<f64>, Option<f64>, Option<f64>) {
    let used_pct = max.filter(|m| *m > 0.0).map(|m| (used / m * 100.0).min(100.0));
    let remaining = max.map(|m| (m - used).round().max(0.0));
    (used_pct, remaining, used_pct.map(|p| (100.0 - p).max(0.0)))
}

/// O relatório mais novo entre os turnos da conversa ativa do provedor; sem conversa ativa, todos
/// contam. Sem relatório, um fork ainda não iniciado herda o uso da origem.
pub fn latest_provider_turn_token_usage(turns: &[Value], projection: Option<&Value>, provider_thread: Option<&Value>) -> Option<Value> {
    let mut latest: Option<&Value> = None;
    for t in turns {
        let Some(usage) = t.get("tokenUsage").filter(|u| !u.is_null()) else { continue };
        if let Some(pt) = provider_thread {
            if s(t, "providerThreadId") != s(pt, "id") {
                continue;
            }
        }
        // Empate vai para o posterior: as atualizações ao vivo acrescentam no fim.
        if latest.map_or(true, |l| ms(s(usage, "updatedAt")) >= ms(s(l, "updatedAt"))) {
            latest = Some(usage);
        }
    }
    if latest.is_some() || projection.is_none() || provider_thread.is_some_and(|p| p.get("contextUsage").is_some_and(|c| !c.is_null())) {
        return latest.cloned();
    }
    let projection = projection.unwrap();
    let thread = projection.get("thread")?;
    let forked = thread.get("forkedFrom").filter(|f| s(f, "type") == Some("run"))?;
    let transfers = projection.get("contextTransfers").and_then(Value::as_array)?;
    transfers
        .iter()
        .find(|tr| {
            s(tr, "type") == Some("fork")
                && s(tr, "targetThreadId") == s(thread, "id")
                && s(tr, "sourceThreadId") == s(forked, "threadId")
                && tr.get("sourcePoint").and_then(|p| s(p, "runId")) == s(forked, "runId")
                && s(tr, "sourceProviderInstanceId") == thread.get("modelSelection").and_then(|m| s(m, "instanceId"))
                && (s(tr, "status") == Some("pending") || tr.get("resolution").and_then(|r| s(r, "strategy")) == Some("native_fork"))
        })
        .and_then(|tr| tr.get("sourceTokenUsage").filter(|u| !u.is_null()).cloned())
}

fn is_retired(item: &Value, provider_thread: Option<&Value>) -> bool {
    match (provider_thread, s(item, "providerThreadId")) {
        (Some(pt), Some(id)) => Some(id) != s(pt, "id"),
        _ => false,
    }
}

fn compaction_snapshot(item: &Value, max_tokens: Option<f64>, updated_at: String) -> Option<ContextWindowSnapshot> {
    let used = finite(item.get("afterTokenCount")).filter(|u| *u >= 0.0)?;
    let (used_pct, remaining, remaining_pct) = porcentagens(used, max_tokens);
    Some(ContextWindowSnapshot {
        used_tokens: used,
        total_processed_tokens: finite(item.get("beforeTokenCount")),
        max_tokens,
        remaining_tokens: remaining,
        used_percentage: used_pct,
        remaining_percentage: remaining_pct,
        input_tokens: None,
        cached_input_tokens: None,
        output_tokens: None,
        reasoning_output_tokens: None,
        compacts_automatically: Some(true),
        auto_compact_threshold: None,
        updated_at,
    })
}

fn iso(t: Option<&str>) -> String {
    t.and_then(parse_iso_ms).map(crate::contratos::formato_uso::instant_iso).unwrap_or_default()
}

/// `entries` são os itens visíveis do turno (cada um o JSON do item).
pub fn derive_latest_context_window_snapshot(entries: &[Value], live_usage: Option<&Value>, provider_thread: Option<&Value>) -> Option<ContextWindowSnapshot> {
    let context_usage = provider_thread.and_then(|p| p.get("contextUsage")).filter(|c| !c.is_null());
    let latest_completed = entries.iter().rev().find(|i| s(i, "type") == Some("compaction") && s(i, "status") == Some("completed") && !is_retired(i, provider_thread));
    let usage_updated_at: Option<String> = live_usage
        .and_then(|l| s(l, "updatedAt").map(str::to_string))
        .or_else(|| context_usage.map(|_| iso(provider_thread.and_then(|p| s(p, "updatedAt")))));
    if let Some(c) = latest_completed {
        let compacted_at = iso(s(c, "completedAt").or_else(|| s(c, "updatedAt")));
        // Uso anterior à compactação descreve o contexto descartado; no mesmo instante é o relatório pós-compactação.
        if usage_updated_at.as_deref().map_or(true, |u| ms(Some(&compacted_at)) > ms(Some(u))) {
            let max = live_usage.and_then(|l| finite(l.get("maxTokens"))).or_else(|| finite(context_usage.and_then(|c| c.get("maxTokens"))));
            return compaction_snapshot(c, max, compacted_at);
        }
    }
    if let Some(l) = live_usage {
        let used = finite(l.get("usedTokens")).unwrap_or(0.0).max(0.0);
        let max = finite(l.get("maxTokens"));
        let (used_pct, remaining, remaining_pct) = porcentagens(used, max);
        return Some(ContextWindowSnapshot {
            used_tokens: used,
            total_processed_tokens: None,
            max_tokens: max,
            remaining_tokens: remaining,
            used_percentage: used_pct,
            remaining_percentage: remaining_pct,
            input_tokens: finite(l.get("inputTokens")),
            cached_input_tokens: finite(l.get("cachedInputTokens")),
            output_tokens: finite(l.get("outputTokens")),
            reasoning_output_tokens: finite(l.get("reasoningOutputTokens")),
            compacts_automatically: Some(true),
            auto_compact_threshold: finite(l.get("autoCompactThreshold")),
            updated_at: s(l, "updatedAt").unwrap_or("").to_string(),
        });
    }
    if let (Some(u), Some(updated)) = (context_usage, provider_thread.and_then(|p| s(p, "updatedAt"))) {
        let used = finite(u.get("usedTokens")).unwrap_or(0.0);
        let max = finite(u.get("maxTokens"));
        let (used_pct, remaining, remaining_pct) = porcentagens(used, max);
        return Some(ContextWindowSnapshot {
            used_tokens: used,
            total_processed_tokens: finite(u.get("totalProcessedTokens")),
            max_tokens: max,
            remaining_tokens: remaining,
            used_percentage: used_pct,
            remaining_percentage: remaining_pct,
            input_tokens: finite(u.get("inputTokens")),
            cached_input_tokens: finite(u.get("cachedInputTokens")),
            output_tokens: finite(u.get("outputTokens")),
            reasoning_output_tokens: finite(u.get("reasoningOutputTokens")),
            compacts_automatically: u.get("compactsAutomatically").and_then(Value::as_bool),
            auto_compact_threshold: finite(u.get("autoCompactThreshold")),
            updated_at: iso(Some(updated)),
        });
    }
    for item in entries.iter().rev() {
        if s(item, "type") != Some("compaction") || is_retired(item, provider_thread) {
            continue;
        }
        if let Some(snap) = compaction_snapshot(item, None, iso(s(item, "startedAt").or_else(|| s(item, "updatedAt")))) {
            return Some(snap);
        }
    }
    None
}

/// Se o diálogo de retomada do Claude foi respondido "Don't ask again" (atividades `user-input.resolved`).
pub fn has_dismissed_resume_compaction(activities: &[(String, Value)]) -> bool {
    activities.iter().any(|(kind, payload)| {
        kind == "user-input.resolved"
            && payload
                .get("answers")
                .and_then(Value::as_object)
                .is_some_and(|answers| answers.iter().any(|(q, a)| is_claude_resume_compaction_question(q) && a.as_str() == Some(NEVER_ANSWER)))
    })
}

/// Só Claude, com pelo menos 200K tokens, passado o TTL do cache de prompt (informado ou 70 min).
pub fn should_offer_resume_compaction(provider: Option<&str>, used_tokens: Option<f64>, updated_at: Option<&str>, prompt_cache_ttl_ms: Option<i64>, now: &str) -> bool {
    if provider != Some("claudeAgent") || used_tokens.unwrap_or(0.0) < SUGGESTION_MIN_TOKENS as f64 {
        return false;
    }
    match (updated_at.and_then(parse_iso_ms), parse_iso_ms(now)) {
        (Some(u), Some(n)) => n - u >= prompt_cache_ttl_ms.unwrap_or(CLAUDE_RESUME_COMPACTION_FALLBACK_MS),
        _ => false,
    }
}

/// O que `compact_before_send_tokens` precisa, já resolvido pelo chamador: o provedor da seleção
/// (driver e comandos de barra), o modo de compactação ociosa (`resolve_idle_compaction`) e se há
/// passagem pendente (`resolve_pending_handoff`).
pub struct EnvioOcioso<'a> {
    pub projection: &'a Value,
    pub visible_turn_items: &'a [Value],
    pub selection_instance_id: &'a str,
    pub provider_driver: Option<&'a str>,
    pub provider_slash_commands: &'a [&'a str],
    pub idle_compaction: &'a str,
    pub pending_handoff: bool,
    pub text: &'a str,
    pub thread_idle: bool,
    pub now: &'a str,
}

fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

/// Os tokens que um envio simples numa conversa ociosa compacta antes ("Ao voltar"), ou `None`.
pub fn compact_before_send_tokens(e: &EnvioOcioso) -> Option<f64> {
    let p = e.projection;
    e.provider_driver?;
    let runs = arr(p, "runs");
    let requests = arr(p, "runtimeRequests");
    let tem_conversa = e.visible_turn_items.iter().any(|i| {
        s(i, "type") == Some("user_message") && (s(i, "text").unwrap_or("").trim().to_lowercase() != "/compact" || !arr(i, "attachments").is_empty())
    }) || runs.iter().any(|r| {
        s(r, "status") != Some("rolled_back")
            && r.get("startedAt").is_some_and(|x| !x.is_null())
            && !e.visible_turn_items.iter().any(|i| s(i, "type") == Some("user_message") && s(i, "runId") == s(r, "id"))
    });
    let dispensado = has_dismissed_resume_compaction(
        &requests
            .iter()
            .filter(|r| s(r, "kind") == Some("user_input") && s(r, "status") == Some("resolved"))
            .map(|r| ("user-input.resolved".to_string(), serde_json::json!({ "answers": r.get("answers").cloned().unwrap_or(Value::Null) })))
            .collect::<Vec<_>>(),
    );
    if !e.thread_idle
        || is_compact_command(e.text)
        || e.idle_compaction == "off"
        || !e.provider_slash_commands.contains(&"compact")
        || e.pending_handoff
        || requests.iter().any(|r| s(r, "status") == Some("pending"))
        || runs.iter().any(|r| s(r, "status") == Some("queued") && r.get("queueHeld") == Some(&Value::Bool(true)))
        || !tem_conversa
        || dispensado
    {
        return None;
    }
    let thread = p.get("thread")?;
    let active = s(thread, "activeProviderThreadId");
    let provider_thread = arr(p, "providerThreads").iter().find(|t| active.is_some() && s(t, "id") == active);
    let turns: Vec<Value> = arr(p, "providerTurns").iter().filter(|t| s(t, "providerThreadId") == active).cloned().collect();
    let mesma_instancia = Some(e.selection_instance_id) == thread.get("modelSelection").and_then(|m| s(m, "instanceId"));
    let live = latest_provider_turn_token_usage(&turns, mesma_instancia.then_some(p), provider_thread);
    let window = derive_latest_context_window_snapshot(e.visible_turn_items, live.as_ref(), provider_thread)?;
    let ttl = live.as_ref().and_then(|l| l.get("promptCacheTtlMs")).and_then(Value::as_i64);
    should_offer_resume_compaction(e.provider_driver, Some(window.used_tokens), Some(&window.updated_at), ttl, e.now).then_some(window.used_tokens)
}
