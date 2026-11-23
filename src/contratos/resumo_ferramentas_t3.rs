//! Resumo de um grupo de chamadas às ferramentas MCP do T3 no log de trabalho ("Delegated 2
//! tasks", "Sent 1 message to 1 thread", "Re-ran 1 check, 1 refused"), com a contagem das que
//! falharam. Lê os envelopes de resultado dos provedores (texto JSON, `structuredContent`,
//! `content`, `isError`, `_tag` de erro) sem confundir JSON dentro da mensagem com o resultado.
//!
//! Portions adapted from t3code (`packages/client-runtime/src/t3ToolSummary.ts`), Copyright (c)
//! 2026 T3 Tools Inc., MIT. Os 70 casos de uma contagem só vêm da tabela gerada
//! `resumo_ferramentas_t3_tabela.rs`; os 13 casos especiais estão à mão abaixo.

use serde_json::{Map, Value};
use std::collections::HashSet;

/// `(ação, contagem, mensagem feita, mensagem tentada)`. A contagem é `selected`, `threadIds`,
/// `projectIds` ou `entityIds("chave")`.
pub const TABELA: &[(&str, &str, &str, &str)] = include!("resumo_ferramentas_t3_tabela.rs");

/// Os 13 casos que não cabem numa contagem só.
pub const ESPECIAIS: [&str; 13] = [
    "list-thread-issues",
    "thread-read",
    "thread-wait",
    "thread-send",
    "thread-create",
    "attachment-send",
    "link-pr",
    "unlink-pr",
    "list-prs",
    "write-pr-guides",
    "create-pr",
    "merge-pr",
    "ci-rerun",
];

/// `T3ToolSummaryCall`.
#[derive(Clone, Debug)]
pub struct ChamadaFerramenta {
    pub input: Value,
    pub output: Value,
    /// `completed`, `failed` ou `unfinished`.
    pub outcome: &'static str,
}

impl ChamadaFerramenta {
    pub fn concluida(input: Value, output: Value) -> Self {
        Self { input, output, outcome: "completed" }
    }
}

/// O resumo: o rótulo e quantas falharam.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumoFerramentas {
    pub label: String,
    pub failed_count: usize,
}

fn as_record(v: &Value) -> Option<&Map<String, Value>> {
    v.as_object()
}

fn id(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
        _ => None,
    }
}

struct Resultado {
    data: Option<Map<String, Value>>,
    failed: bool,
}

fn read_result(valor: &Value, depth: u32) -> Resultado {
    if depth > 4 {
        return Resultado { data: None, failed: false };
    }
    match valor {
        Value::String(s) => match serde_json::from_str::<Value>(s) {
            Ok(v) => read_result(&v, depth + 1),
            Err(_) => Resultado { data: None, failed: false },
        },
        Value::Array(blocos) => {
            let mut data = None;
            let mut failed = false;
            for b in blocos {
                let rec = as_record(b);
                let text = nn(rec.and_then(|r| r.get("text")))
                    .or_else(|| nn(rec.and_then(|r| r.get("content")).and_then(as_record).and_then(|c| c.get("text"))));
                let alvo = nn(text.and_then(as_record).and_then(|t| t.get("text"))).or(text).cloned().unwrap_or(Value::Null);
                let r = read_result(&alvo, depth + 1);
                if data.is_none() {
                    data = r.data;
                }
                failed |= r.failed;
            }
            Resultado { data, failed }
        }
        Value::Object(r) => {
            let tag_erro = r.get("_tag").and_then(Value::as_str).is_some_and(|t| t.ends_with("Error") || t.ends_with("Failure"));
            let failed = r.get("isError") == Some(&Value::Bool(true))
                || r.get("is_error") == Some(&Value::Bool(true))
                || tag_erro
                || r.get("error").is_some_and(|e| !e.is_null());
            // `structuredContent ?? content`: um `null` cai para o seguinte.
            let content = r.get("structuredContent").filter(|v| !v.is_null()).or_else(|| r.get("content").filter(|v| !v.is_null()));
            if let Some(c) = content {
                let inner = read_result(c, depth + 1);
                return Resultado { data: inner.data, failed: failed || inner.failed };
            }
            Resultado { data: Some(r.clone()), failed }
        }
        _ => Resultado { data: None, failed: false },
    }
}

fn nn(v: Option<&Value>) -> Option<&Value> {
    v.filter(|v| !v.is_null())
}

fn read_input(valor: &Value) -> Option<Map<String, Value>> {
    let input = read_result(valor, 0).data?;
    // Itens antigos do Cursor guardam o envelope de argumentos do MCP.
    if input.get("toolName").is_some_and(Value::is_string) {
        return input.get("args").and_then(as_record).cloned();
    }
    Some(input)
}

/// `t3ToolResultIndicatesFailure`: o erro do MCP pode vir como dado numa chamada concluída.
pub fn t3_tool_result_indicates_failure(output: &Value) -> bool {
    read_result(output, 0).failed
}

fn count_entities(ids: &[Option<String>]) -> usize {
    let distintos: HashSet<&String> = ids.iter().flatten().collect();
    distintos.len() + ids.iter().filter(|i| i.is_none()).count()
}

struct Lida {
    input: Option<Map<String, Value>>,
    output: Option<Map<String, Value>>,
}

impl Lida {
    fn out(&self, k: &str) -> Option<&Value> {
        self.output.as_ref().and_then(|o| o.get(k))
    }
    fn inp(&self, k: &str) -> Option<&Value> {
        self.input.as_ref().and_then(|o| o.get(k))
    }
}

/// `pullRequestCount`: um por chamada simples; um lote conta o que o resultado informa; `None`
/// quando uma contagem se perdeu (o rótulo fica sem número).
fn pull_request_count(chamadas: &[&Lida], chave: &str) -> Option<i64> {
    let mut n = 0i64;
    for c in chamadas {
        if let Some(r) = c.out(chave).and_then(Value::as_f64) {
            n += r as i64;
        } else if c.inp("url").is_some() || c.inp("number").is_some() {
            n += 1;
        } else {
            return None;
        }
    }
    Some(n)
}

/// Resolve uma mensagem ICU em inglês com `{nome, plural, =N {...} one {...} other {...}}`
/// (aninhada) e marcadores `{nome}` (o `mFallback` do T3).
pub fn resolve_icu_plural(mensagem: &str, vars: &[(&str, i64)]) -> String {
    let c: Vec<char> = mensagem.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] != '{' {
            out.push(c[i]);
            i += 1;
            continue;
        }
        let fim = fecha(&c, i);
        let dentro: String = c[i + 1..fim].iter().collect();
        out.push_str(&resolve_bloco(&dentro, vars));
        i = fim + 1;
    }
    out
}

fn fecha(c: &[char], abre: usize) -> usize {
    let mut nivel = 0;
    for (j, ch) in c.iter().enumerate().skip(abre) {
        match ch {
            '{' => nivel += 1,
            '}' => {
                nivel -= 1;
                if nivel == 0 {
                    return j;
                }
            }
            _ => {}
        }
    }
    c.len().saturating_sub(1)
}

fn resolve_bloco(dentro: &str, vars: &[(&str, i64)]) -> String {
    let valor = |nome: &str| vars.iter().find(|(k, _)| *k == nome.trim()).map(|(_, v)| *v);
    let partes: Vec<&str> = dentro.splitn(3, ',').collect();
    if partes.len() == 3 && partes[1].trim() == "plural" {
        let n = valor(partes[0]).unwrap_or(0);
        let c: Vec<char> = partes[2].chars().collect();
        let mut casos: Vec<(String, String)> = Vec::new();
        let mut i = 0;
        while i < c.len() {
            while i < c.len() && c[i].is_whitespace() {
                i += 1;
            }
            let ini = i;
            while i < c.len() && c[i] != '{' && !c[i].is_whitespace() {
                i += 1;
            }
            let chave: String = c[ini..i].iter().collect();
            while i < c.len() && c[i] != '{' {
                i += 1;
            }
            if i >= c.len() {
                break;
            }
            let f = fecha(&c, i);
            casos.push((chave, c[i + 1..f].iter().collect()));
            i = f + 1;
        }
        let exato = format!("={n}");
        let categoria = if n == 1 { "one" } else { "other" };
        let escolhido = casos
            .iter()
            .find(|(k, _)| *k == exato)
            .or_else(|| casos.iter().find(|(k, _)| k == categoria))
            .or_else(|| casos.iter().find(|(k, _)| k == "other"))
            .map(|(_, t)| t.clone())
            .unwrap_or_default();
        return resolve_icu_plural(&escolhido.replace('#', &n.to_string()), vars);
    }
    match valor(dentro) {
        Some(v) => v.to_string(),
        None => format!("{{{dentro}}}"),
    }
}

/// `summarizeT3ToolCalls`, com o resolvedor padrão (inglês, a fonte do T3).
pub fn summarize_t3_tool_calls(action: &str, calls: &[ChamadaFerramenta]) -> ResumoFerramentas {
    summarize_t3_tool_calls_com(action, calls, &resolve_icu_plural)
}

/// `summarizeT3ToolCalls` com um resolvedor de mensagens (tradução).
pub fn summarize_t3_tool_calls_com(action: &str, calls: &[ChamadaFerramenta], resolve: &dyn Fn(&str, &[(&str, i64)]) -> String) -> ResumoFerramentas {
    let lidas: Vec<(Lida, &'static str)> = calls
        .iter()
        .map(|c| {
            let r = read_result(&c.output, 0);
            (Lida { input: read_input(&c.input), output: r.data }, if r.failed { "failed" } else { c.outcome })
        })
        .collect();
    let concluidas: Vec<&Lida> = lidas.iter().filter(|(_, o)| *o == "completed").map(|(l, _)| l).collect();
    let mut failed_count = lidas.iter().filter(|(_, o)| *o == "failed").count();
    let done = !concluidas.is_empty();
    let selected: Vec<&Lida> = if done { concluidas.clone() } else { lidas.iter().map(|(l, _)| l).collect() };
    let entity_ids = |k: &str| -> Vec<Option<String>> { selected.iter().map(|c| id(c.out(k)).or_else(|| id(c.inp(k)))).collect() };
    let project_ids: Vec<Option<String>> = selected.iter().map(|c| id(c.out("id")).or_else(|| id(c.out("projectId"))).or_else(|| id(c.inp("projectId")))).collect();
    let thread_ids: Vec<Option<String>> = selected
        .iter()
        .map(|c| id(c.out("threadId")).or_else(|| id(c.out("thread").and_then(as_record).and_then(|t| t.get("threadId")))).or_else(|| id(c.inp("threadId"))))
        .collect();
    let n = selected.len() as i64;
    let todos_threads = thread_ids.iter().all(Option::is_some);
    let threads_distintos = thread_ids.iter().collect::<HashSet<_>>().len() as i64;
    let r = |m: &str, v: &[(&str, i64)]| resolve(m, v);
    let dt = |feito: &str, tentou: &str, v: &[(&str, i64)]| if done { resolve(feito, v) } else { resolve(tentou, v) };

    if let Some((_, contagem, feito, tentou)) = TABELA.iter().find(|t| t.0 == action) {
        let count = match *contagem {
            "selected" => n,
            "threadIds" => count_entities(&thread_ids) as i64,
            "projectIds" => count_entities(&project_ids) as i64,
            outro => {
                let chave = outro.trim_start_matches("entityIds(\"").trim_end_matches("\")");
                count_entities(&entity_ids(chave)) as i64
            }
        };
        return ResumoFerramentas { label: dt(feito, tentou, &[("count", count)]), failed_count };
    }

    let label = match action {
        "list-thread-issues" | "list-prs" => {
            let (um_f, um_t, f, t) = if action == "list-prs" {
                (
                    "Checked linked pull requests",
                    "Tried to check linked pull requests",
                    "{count, plural, one {Checked linked pull requests {count} time} other {Checked linked pull requests {count} times}}",
                    "{count, plural, one {Tried to check linked pull requests {count} time} other {Tried to check linked pull requests {count} times}}",
                )
            } else {
                (
                    "Checked linked issues",
                    "Tried to check linked issues",
                    "{count, plural, one {Checked linked issues {count} time} other {Checked linked issues {count} times}}",
                    "{count, plural, one {Tried to check linked issues {count} time} other {Tried to check linked issues {count} times}}",
                )
            };
            if n == 1 {
                dt(um_f, um_t, &[])
            } else {
                dt(f, t, &[("count", n)])
            }
        }
        "thread-read" | "thread-wait" => {
            let leitura = action == "thread-read";
            if todos_threads {
                let count = threads_distintos;
                if leitura {
                    dt("{count, plural, one {Read {count} thread} other {Read {count} threads}}", "{count, plural, one {Tried to read {count} thread} other {Tried to read {count} threads}}", &[("count", count)])
                } else {
                    dt(
                        "{count, plural, one {Waited on {count} thread} other {Waited on {count} threads}}",
                        "{count, plural, one {Tried to wait on {count} thread} other {Tried to wait on {count} threads}}",
                        &[("count", count)],
                    )
                }
            } else if leitura {
                dt(
                    "{count, plural, one {Read threads {count} time} other {Read threads {count} times}}",
                    "{count, plural, one {Tried to read threads {count} time} other {Tried to read threads {count} times}}",
                    &[("count", n)],
                )
            } else {
                dt(
                    "{count, plural, one {Waited on threads {count} time} other {Waited on threads {count} times}}",
                    "{count, plural, one {Tried to wait on threads {count} time} other {Tried to wait on threads {count} times}}",
                    &[("count", n)],
                )
            }
        }
        "thread-send" => {
            let ids: Vec<Option<String>> = selected.iter().map(|c| id(c.out("messageId"))).collect();
            let messages = count_entities(&ids) as i64;
            let threads = threads_distintos;
            if !todos_threads {
                dt("{count, plural, one {Sent {count} message} other {Sent {count} messages}}", "{count, plural, one {Tried to send {count} message} other {Tried to send {count} messages}}", &[("count", messages)])
            } else if messages == threads && messages > 1 {
                dt(
                    "{threads, plural, one {Sent messages to {threads} thread} other {Sent messages to {threads} threads}}",
                    "{threads, plural, one {Tried to send messages to {threads} thread} other {Tried to send messages to {threads} threads}}",
                    &[("threads", threads)],
                )
            } else {
                dt(
                    "{messages, plural, one {Sent {messages} message to {threads, plural, one {{threads} thread} other {{threads} threads}}} other {Sent {messages} messages to {threads, plural, one {{threads} thread} other {{threads} threads}}}}",
                    "{messages, plural, one {Tried to send {messages} message to {threads, plural, one {{threads} thread} other {{threads} threads}}} other {Tried to send {messages} messages to {threads, plural, one {{threads} thread} other {{threads} threads}}}}",
                    &[("messages", messages), ("threads", threads)],
                )
            }
        }
        "thread-create" => {
            let mut criados: Vec<String> = Vec::new();
            let conhecidos = done
                && concluidas.iter().all(|c| {
                    let lista: Vec<Value> = match c.out("threads") {
                        Some(Value::Array(a)) => a.clone(),
                        _ => vec![c.output.clone().map(Value::Object).unwrap_or(Value::Null)],
                    };
                    lista.iter().all(|t| {
                        let rec = as_record(t);
                        if rec.and_then(|r| r.get("status")).and_then(Value::as_str) == Some("rolled_back") {
                            return true;
                        }
                        match id(rec.and_then(|r| r.get("threadId"))) {
                            Some(t) => {
                                criados.push(t);
                                true
                            }
                            None => false,
                        }
                    })
                });
            if conhecidos {
                let count = criados.iter().collect::<HashSet<_>>().len() as i64;
                r("{count, plural, one {Created {count} thread} other {Created {count} threads}}", &[("count", count)])
            } else {
                r("{count, plural, one {Requested thread creation {count} time} other {Requested thread creation {count} times}}", &[("count", n)])
            }
        }
        "attachment-send" => {
            // Uma chamada por mensagem: a última chamada de cada `messageId` vale.
            let mut por_mensagem: Vec<(String, &Lida)> = Vec::new();
            for (i, c) in selected.iter().enumerate() {
                let chave = id(c.out("messageId")).unwrap_or_else(|| format!("call-{i}"));
                match por_mensagem.iter_mut().find(|(k, _)| *k == chave) {
                    Some(e) => e.1 = c,
                    None => por_mensagem.push((chave, c)),
                }
            }
            let anexos_de = |c: &Lida| c.inp("attachments").and_then(Value::as_array).map(|a| a.len());
            let attachments: i64 = por_mensagem.iter().map(|(_, c)| anexos_de(c).unwrap_or(0) as i64).sum();
            let conhecidos = por_mensagem.iter().all(|(_, c)| anexos_de(c).is_some_and(|n| n > 0));
            let threads = threads_distintos;
            if todos_threads {
                if conhecidos {
                    dt(
                        "{attachments, plural, one {Sent {attachments} attachment to {threads, plural, one {{threads} thread} other {{threads} threads}}} other {Sent {attachments} attachments to {threads, plural, one {{threads} thread} other {{threads} threads}}}}",
                        "{attachments, plural, one {Tried to send {attachments} attachment to {threads, plural, one {{threads} thread} other {{threads} threads}}} other {Tried to send {attachments} attachments to {threads, plural, one {{threads} thread} other {{threads} threads}}}}",
                        &[("attachments", attachments), ("threads", threads)],
                    )
                } else {
                    dt(
                        "{count, plural, one {Sent attachments to {threads, plural, one {{threads} thread} other {{threads} threads}} {count} time} other {Sent attachments to {threads, plural, one {{threads} thread} other {{threads} threads}} {count} times}}",
                        "{count, plural, one {Tried to send attachments to {threads, plural, one {{threads} thread} other {{threads} threads}} {count} time} other {Tried to send attachments to {threads, plural, one {{threads} thread} other {{threads} threads}} {count} times}}",
                        &[("threads", threads), ("count", n)],
                    )
                }
            } else if conhecidos {
                dt(
                    "{attachments, plural, one {Sent {attachments} attachment} other {Sent {attachments} attachments}}",
                    "{attachments, plural, one {Tried to send {attachments} attachment} other {Tried to send {attachments} attachments}}",
                    &[("attachments", attachments)],
                )
            } else {
                dt(
                    "{count, plural, one {Sent attachments {count} time} other {Sent attachments {count} times}}",
                    "{count, plural, one {Tried to send attachments {count} time} other {Tried to send attachments {count} times}}",
                    &[("count", n)],
                )
            }
        }
        "link-pr" => match pull_request_count(&selected, "linkedCount") {
            None => dt("Linked pull requests", "Tried to link pull requests", &[]),
            Some(count) => dt(
                "{count, plural, one {Linked {count} pull request} other {Linked {count} pull requests}}",
                "{count, plural, one {Tried to link {count} pull request} other {Tried to link {count} pull requests}}",
                &[("count", count)],
            ),
        },
        "unlink-pr" => match pull_request_count(&selected, "unlinkedCount") {
            None => dt("Unlinked pull requests", "Tried to unlink pull requests", &[]),
            Some(count) => dt(
                "{count, plural, one {Unlinked {count} pull request} other {Unlinked {count} pull requests}}",
                "{count, plural, one {Tried to unlink {count} pull request} other {Tried to unlink {count} pull requests}}",
                &[("count", count)],
            ),
        },
        "write-pr-guides" => {
            // Uma chamada escreve vários guias e informa a recusa por guia, sem falhar.
            let resultados: Vec<Option<String>> = selected
                .iter()
                .flat_map(|c| match c.out("guides") {
                    Some(Value::Array(a)) => a.iter().map(|g| as_record(g).and_then(|r| r.get("outcome")).and_then(Value::as_str).map(String::from)).collect(),
                    _ => Vec::new(),
                })
                .collect();
            let started = resultados.iter().filter(|o| o.as_deref() != Some("failed")).count() as i64;
            let failed = resultados.len() as i64 - started;
            failed_count += failed as usize;
            if resultados.is_empty() {
                if n == 1 {
                    dt("Started writing review guides", "Tried to start writing review guides", &[])
                } else {
                    dt(
                        "{count, plural, one {Started writing review guides {count} time} other {Started writing review guides {count} times}}",
                        "{count, plural, one {Tried to start writing review guides {count} time} other {Tried to start writing review guides {count} times}}",
                        &[("count", n)],
                    )
                }
            } else if started == 0 {
                r("{failed, plural, one {Could not start {failed} review guide} other {Could not start {failed} review guides}}", &[("failed", failed)])
            } else if failed > 0 {
                dt(
                    "{started, plural, one {Started {started} review guide, {failed} failed} other {Started {started} review guides, {failed} failed}}",
                    "{started, plural, one {Tried to start {started} review guide, {failed} failed} other {Tried to start {started} review guides, {failed} failed}}",
                    &[("started", started), ("failed", failed)],
                )
            } else {
                dt(
                    "{started, plural, one {Started {started} review guide} other {Started {started} review guides}}",
                    "{started, plural, one {Tried to start {started} review guide} other {Tried to start {started} review guides}}",
                    &[("started", started)],
                )
            }
        }
        "create-pr" => {
            // Um PR aberto do ramo volta em vez de duplicar.
            let existing = selected.iter().filter(|c| c.out("created") == Some(&Value::Bool(false))).count() as i64;
            let opened = n - existing;
            if !done {
                r("{count, plural, one {Tried to open {count} pull request} other {Tried to open {count} pull requests}}", &[("count", n)])
            } else if opened == 0 {
                r("{count, plural, one {Found {count} open pull request} other {Found {count} open pull requests}}", &[("count", existing)])
            } else if existing == 0 {
                r("{count, plural, one {Opened {count} pull request} other {Opened {count} pull requests}}", &[("count", opened)])
            } else {
                r(
                    "{opened, plural, one {Opened {opened} pull request, found {existing} open} other {Opened {opened} pull requests, found {existing} open}}",
                    &[("opened", opened), ("existing", existing)],
                )
            }
        }
        "merge-pr" => {
            // Auto-merge e fila de merge deixam o PR aberto até entrar.
            let queued = selected
                .iter()
                .filter(|c| match c.out("state") {
                    None => c.inp("auto") == Some(&Value::Bool(true)),
                    Some(s) => s.as_str() != Some("merged"),
                })
                .count() as i64;
            let merged = n - queued;
            if !done {
                r("{count, plural, one {Tried to merge {count} pull request} other {Tried to merge {count} pull requests}}", &[("count", n)])
            } else if merged == 0 {
                r("{count, plural, one {Queued {count} pull request to merge} other {Queued {count} pull requests to merge}}", &[("count", queued)])
            } else if queued == 0 {
                r("{count, plural, one {Merged {count} pull request} other {Merged {count} pull requests}}", &[("count", merged)])
            } else {
                r(
                    "{merged, plural, one {Merged {merged} pull request, queued {queued}} other {Merged {merged} pull requests, queued {queued}}}",
                    &[("merged", merged), ("queued", queued)],
                )
            }
        }
        "ci-rerun" => {
            // O host pode recusar um check que não sabe rodar de novo (fora do CI dele).
            let resultados: Vec<bool> = selected
                .iter()
                .flat_map(|c| match c.out("checks") {
                    Some(Value::Array(a)) => a.iter().map(|k| as_record(k).and_then(|r| r.get("rerun")) == Some(&Value::Bool(true))).collect(),
                    _ => Vec::new(),
                })
                .collect();
            let rerun = resultados.iter().filter(|b| **b).count() as i64;
            let refused = resultados.len() as i64 - rerun;
            failed_count += refused as usize;
            if !done {
                r("{count, plural, one {Tried to re-run CI {count} time} other {Tried to re-run CI {count} times}}", &[("count", n)])
            } else if resultados.is_empty() {
                // Lista vazia: nenhum check tinha falhado, nada foi pedido ao host.
                if selected.iter().any(|c| c.out("checks").is_some_and(Value::is_array)) {
                    r("Found no failed checks to re-run", &[])
                } else {
                    r("{count, plural, one {Re-ran CI {count} time} other {Re-ran CI {count} times}}", &[("count", n)])
                }
            } else if rerun == 0 {
                r("{count, plural, one {Could not re-run {count} check} other {Could not re-run {count} checks}}", &[("count", refused)])
            } else if refused == 0 {
                r("{count, plural, one {Re-ran {count} check} other {Re-ran {count} checks}}", &[("count", rerun)])
            } else {
                r("{rerun, plural, one {Re-ran {rerun} check, {refused} refused} other {Re-ran {rerun} checks, {refused} refused}}", &[("rerun", rerun), ("refused", refused)])
            }
        }
        // O T3 tipa a ação; fora da lista não há rótulo.
        _ => String::new(),
    };
    ResumoFerramentas { label, failed_count }
}
