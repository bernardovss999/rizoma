//! Tradução da saída JSON, linha a linha, de cada CLI (Claude Code, Codex, OpenCode, Hermes e Grok) para [`Event`].

use serde_json::Value;

use super::*;

pub(super) fn str_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

pub(super) fn num_of(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// Uma linha só, sem espaços repetidos, cortada em `max` caracteres.
pub(super) fn shorten(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let mut cut: String = flat.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

pub(super) fn eh_comando(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("bash") || n.contains("shell") || n.contains("powershell") || n.contains("command") || n.contains("comando") || n == "exec"
}

/// O markdown do plano vem inteiro: `tool_detail` corta em 200 caracteres e não lê a chave `plan`.
pub(super) fn plano_do_input(name: &str, input: &Value) -> String {
    if !crate::t3::atividade_blocos::eh_plano(name) {
        return String::new();
    }
    str_of(input, "plan").or_else(|| str_of(input, "markdown")).unwrap_or("").to_string()
}

pub(super) fn saida_agregada(item: &Value) -> String {
    str_of(item, "aggregated_output")
        .or_else(|| str_of(item, "aggregatedOutput"))
        .or_else(|| str_of(item, "output"))
        .unwrap_or("")
        .to_string()
}

/// O que mostrar de uma chamada de ferramenta: o comando, o arquivo, o padrão ou o endereço, o que existir.
pub(super) fn tool_detail(input: &Value) -> String {
    for key in ["command", "file_path", "filePath", "notebook_path", "path", "pattern", "url", "query", "description", "prompt"] {
        if let Some(text) = input.get(key).and_then(Value::as_str) {
            if !text.trim().is_empty() {
                return shorten(text, 200);
            }
        }
    }
    match input {
        Value::Null => String::new(),
        Value::Object(map) if map.is_empty() => String::new(),
        other => shorten(&other.to_string(), 200),
    }
}

pub(super) fn path_of(input: &Value) -> Option<String> {
    ["file_path", "filePath", "notebook_path", "path"]
        .iter()
        .find_map(|key| input.get(*key).and_then(Value::as_str))
        .map(str::to_string)
}

pub(super) fn parse_json(line: &str) -> Option<Value> {
    if !line.trim_start().starts_with('{') {
        return None;
    }
    serde_json::from_str(line).ok()
}

/// Linha do `claude -p --output-format stream-json --verbose --include-partial-messages`.
///
/// O texto vem só dos `text_delta` (a mensagem `assistant` repete o mesmo texto inteiro, então é ignorada), a não ser nas
/// respostas sintéticas do próprio CLI (ex.: falta de login). Mensagens de subagente (`parent_tool_use_id`) não geram texto.
pub fn parse_claude_line(line: &str) -> Vec<Event> {
    let Some(v) = parse_json(line) else { return Vec::new() };
    let from_subagent = v.get("parent_tool_use_id").is_some_and(|p| !p.is_null());
    let mut events = Vec::new();
    match str_of(&v, "type") {
        Some("system") => {
            if str_of(&v, "subtype") == Some("init") {
                if let Some(id) = str_of(&v, "session_id") {
                    events.push(Event::Started { session_id: id.to_string() });
                }
            }
        }
        Some("stream_event") if !from_subagent => {
            let delta = v.get("event").filter(|e| str_of(e, "type") == Some("content_block_delta")).and_then(|e| e.get("delta"));
            if let Some(delta) = delta {
                match str_of(delta, "type") {
                    Some("text_delta") => {
                        if let Some(text) = str_of(delta, "text") {
                            events.push(Event::Text(text.to_string()));
                        }
                    }
                    Some("thinking_delta") => {
                        if let Some(text) = str_of(delta, "thinking").filter(|t| !t.is_empty()) {
                            events.push(Event::Thinking(text.to_string()));
                        }
                    }
                    _ => {}
                }
            }
        }
        Some("assistant") => {
            let message = v.get("message");
            let synthetic = message.and_then(|m| str_of(m, "model")) == Some("<synthetic>");
            let blocks = message.and_then(|m| m.get("content")).and_then(Value::as_array);
            for block in blocks.into_iter().flatten() {
                match str_of(block, "type") {
                    Some("tool_use") => {
                        let name = str_of(block, "name").unwrap_or("ferramenta");
                        let input = block.get("input").cloned().unwrap_or(Value::Null);
                        if from_subagent {
                            // Passo de um subagente: vai para o cartão dele, não para os passos do agente principal.
                            let parent = str_of(&v, "parent_tool_use_id").unwrap_or_default().to_string();
                            events.push(Event::SubagentStep { parent, name: name.to_string(), detail: tool_detail(&input) });
                            continue;
                        }
                        if matches!(name, "Task" | "Agent") {
                            // Como o t3code (`withoutSubagentDelegationRows`): a chamada vira o cartão do subagente.
                            let kind = str_of(&input, "subagent_type").filter(|t| !t.trim().is_empty());
                            let description = str_of(&input, "description").unwrap_or_default();
                            events.push(Event::Subagent {
                                id: str_of(block, "id").unwrap_or_default().to_string(),
                                name: kind.unwrap_or(description).to_string(),
                                model: str_of(&input, "model").unwrap_or_default().to_string(),
                                task: shorten(if description.is_empty() { str_of(&input, "prompt").unwrap_or_default() } else { description }, 300),
                            });
                            continue;
                        }
                        events.push(Event::Tool { name: name.to_string(), detail: tool_detail(&input), output: plano_do_input(name, &input), truncated: false });
                        if name == "AskUserQuestion" {
                            let perguntas = crate::t3::pergunta::perguntas_do_claude(&input);
                            if !perguntas.is_empty() {
                                events.push(Event::Question(perguntas));
                            }
                        }
                        if name == "TodoWrite" && !from_subagent {
                            if let Some(list) = block.get("input").and_then(|i| i.get("todos")) {
                                events.push(Event::Todo(todo_items(list)));
                            }
                        }
                    }
                    Some("text") if synthetic && !from_subagent => {
                        if let Some(text) = str_of(block, "text") {
                            events.push(Event::Text(text.to_string()));
                        }
                    }
                    _ => {}
                }
            }
            // O contexto em uso é a entrada da última chamada (com o cache): é o que ocupa a janela.
            if !from_subagent && !synthetic {
                if let Some(usage) = message.and_then(|m| m.get("usage")) {
                    let used = num_of(usage, "input_tokens") + num_of(usage, "cache_read_input_tokens") + num_of(usage, "cache_creation_input_tokens");
                    if used > 0 {
                        let model = message.and_then(|m| str_of(m, "model")).unwrap_or("").to_string();
                        events.push(Event::Context { model, used });
                    }
                }
            }
        }
        Some("rate_limit_event") => {
            let info = v.get("rate_limit_info").unwrap_or(&Value::Null);
            let mut pushed = false;
            if let Some(windows) = info.get("unifiedWindows").and_then(Value::as_object) {
                for (window, data) in windows {
                    if let Some(u) = data.get("utilization").and_then(Value::as_f64) {
                        let resets_at = data.get("resetsAt").and_then(Value::as_i64).unwrap_or(0);
                        events.push(Event::RateLimit { window: window.clone(), pct: (u * 100.0).clamp(0.0, 100.0), resets_at });
                        pushed = true;
                    }
                }
            }
            if !pushed {
                if let (Some(window), Some(u)) = (str_of(info, "rateLimitType"), info.get("utilization").and_then(Value::as_f64)) {
                    let resets_at = info.get("resetsAt").and_then(Value::as_i64).unwrap_or(0);
                    events.push(Event::RateLimit { window: window.to_string(), pct: (u * 100.0).clamp(0.0, 100.0), resets_at });
                }
            }
        }
        Some("user") => {
            // Write, Edit e NotebookEdit devolvem `tool_use_result.filePath`; Read devolve o caminho dentro de `file`.
            let failed = v
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_array)
                .is_some_and(|blocks| blocks.iter().any(|b| b.get("is_error").and_then(Value::as_bool) == Some(true)));
            if failed {
                let blocks = v["message"]["content"].as_array().into_iter().flatten();
                events.extend(blocks.filter(|b| b["type"] == "tool_result" && b["is_error"] == true).map(|_| Event::ToolFailure));
            } else {
                if let Some(path) = v.get("tool_use_result").and_then(|r| str_of(r, "filePath")) {
                    events.push(Event::FileChange { path: path.to_string() });
                }
            }
            // Resultado de um subagente (`Task`/`Agent`): o `tool_use_result` traz `agentId`/`totalToolUseCount`.
            let result = v.get("tool_use_result").unwrap_or(&Value::Null);
            if !from_subagent && (result.get("agentId").is_some() || result.get("totalToolUseCount").is_some()) {
                let blocks = v["message"]["content"].as_array().into_iter().flatten();
                for block in blocks.filter(|b| b["type"] == "tool_result") {
                    let summary = result["content"].as_array().into_iter().flatten().find_map(|c| str_of(c, "text")).unwrap_or_default();
                    events.push(Event::SubagentDone {
                        id: str_of(block, "tool_use_id").unwrap_or_default().to_string(),
                        ok: block["is_error"] != true && str_of(result, "status").is_none_or(|s| s == "completed"),
                        summary: summary.to_string(),
                    });
                }
            }
        }
        // ENCAIXE paridade-b (T3 #28047): chega depois do `result`, com `--prompt-suggestions`.
        Some("prompt_suggestion") => events.extend(str_of(&v, "suggestion").map(str::trim).filter(|s| !s.is_empty()).map(|s| Event::PromptSuggestion(s.into()))),
        Some("result") => {
            let usage = v.get("usage").cloned().unwrap_or(Value::Null);
            // os três campos cobrados da entrada (cache lido e escrito incluídos); a saída já tem o pensamento
            let details = TokenDetails {
                uncached: usage["input_tokens"].as_u64(),
                cache_read: usage["cache_read_input_tokens"].as_u64(),
                cache_write: usage["cache_creation_input_tokens"].as_u64(),
                reasoning: usage["output_tokens_details"]["thinking_tokens"].as_u64(),
            };
            let input = details.uncached.unwrap_or(0) + details.cache_read.unwrap_or(0) + details.cache_write.unwrap_or(0);
            events.push(Event::Usage {
                input_tokens: input,
                output_tokens: num_of(&usage, "output_tokens"),
                cost_usd: v.get("total_cost_usd").and_then(Value::as_f64),
                details: (details != TokenDetails::default()).then_some(details),
            });
            if let Some(models) = v.get("modelUsage").and_then(Value::as_object) {
                let list: Vec<ModelUse> = models
                    .iter()
                    .map(|(model, u)| ModelUse {
                        model: model.clone(),
                        input_tokens: num_of(u, "inputTokens") + num_of(u, "cacheReadInputTokens") + num_of(u, "cacheCreationInputTokens"),
                        output_tokens: num_of(u, "outputTokens"),
                        cost_usd: u.get("costUSD").and_then(Value::as_f64).unwrap_or(0.0),
                        context_window: num_of(u, "contextWindow"),
                        details: Some(TokenDetails {
                            uncached: u["inputTokens"].as_u64(),
                            cache_read: u["cacheReadInputTokens"].as_u64(),
                            cache_write: u["cacheCreationInputTokens"].as_u64(),
                            reasoning: None,
                        }),
                    })
                    .collect();
                if !list.is_empty() {
                    events.push(Event::Models(list));
                }
            }
            for denial in v.get("permission_denials").and_then(Value::as_array).into_iter().flatten() {
                events.push(Event::Tool {
                    name: format!("Negado: {}", str_of(denial, "tool_name").unwrap_or("ferramenta")),
                    detail: denial.get("tool_input").map(tool_detail).unwrap_or_default(), output: String::new(), truncated: false });
            }
            let ok = v.get("is_error").and_then(Value::as_bool) != Some(true) && str_of(&v, "subtype").is_none_or(|s| s == "success");
            let summary = str_of(&v, "result")
                .map(str::to_string)
                .or_else(|| {
                    let errors: Vec<&str> = v.get("errors").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
                    (!errors.is_empty()).then(|| errors.join(" "))
                })
                .unwrap_or_default();
            if !ok {
                let message = if summary.is_empty() { format!("Claude Code terminou com {}.", str_of(&v, "subtype").unwrap_or("erro")) } else { summary.clone() };
                events.push(Event::Error(message.clone()));
                events.push(Event::Done { ok: false, summary: message });
            } else {
                events.push(Event::Done { ok: true, summary });
            }
        }
        _ => {}
    }
    events
}

/// `"C:\...\powershell.exe" -Command '<script>'` vira só o script.
pub(super) fn clean_command(raw: &str) -> String {
    let text = raw.trim();
    if let Some(rest) = text.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            let exe = rest[..end].to_lowercase();
            if exe.ends_with("powershell.exe") || exe.ends_with("pwsh.exe") || exe.ends_with("cmd.exe") {
                let after = rest[end + 1..].trim_start();
                let after = match after.get(..8) {
                    Some(flag) if flag.eq_ignore_ascii_case("-command") => &after[8..],
                    _ => after.strip_prefix("/c").unwrap_or(after),
                };
                let after = after.trim();
                // o Codex monta o argumento como '…'"'"'…', então a aspa de abertura e a de fechamento podem diferir
                let unquoted = after.strip_prefix(['\'', '"']).unwrap_or(after);
                let unquoted = unquoted.strip_suffix(['\'', '"']).unwrap_or(unquoted);
                return shorten(unquoted, 200);
            }
        }
    }
    shorten(text, 200)
}

/// Linha do `codex exec --json`. Os itens de texto chegam inteiros (não há streaming por trecho).
pub fn parse_codex_line(line: &str) -> Vec<Event> {
    let Some(v) = parse_json(line) else { return Vec::new() };
    let mut events = Vec::new();
    match str_of(&v, "type") {
        Some("thread.started") => {
            if let Some(id) = str_of(&v, "thread_id") {
                events.push(Event::Started { session_id: id.to_string() });
            }
        }
        Some(kind @ ("item.started" | "item.completed")) => {
            let completed = kind == "item.completed";
            let Some(item) = v.get("item") else { return events };
            // o app-server do Codex fala camelCase; o `exec --json`, snake_case. Os dois são aceitos.
            match str_of(item, "type") {
                Some("agent_message" | "agentMessage") if completed => {
                    if let Some(text) = str_of(item, "text") {
                        events.push(Event::Text(text.to_string()));
                    }
                }
                Some("command_execution" | "commandExecution") if !completed => events.push(Event::Tool {
                    name: "Comando".into(),
                    detail: clean_command(str_of(item, "command").unwrap_or("")),
                    output: String::new(),
                    truncated: false,
                }),
                Some("command_execution" | "commandExecution") if completed => {
                    let saida = saida_agregada(item);
                    if !saida.is_empty() {
                        events.push(Event::Tool {
                            name: "Comando".into(),
                            detail: clean_command(str_of(item, "command").unwrap_or("")),
                            output: saida,
                            truncated: item.get("truncated").and_then(Value::as_bool).unwrap_or(false),
                        });
                    }
                    let codigo = item.get("exit_code").and_then(Value::as_i64).or_else(|| item.get("exitCode").and_then(Value::as_i64));
                    if str_of(item, "status") == Some("failed") || codigo.is_some_and(|c| c != 0) {
                        events.push(Event::ToolFailure);
                    }
                }
                Some("plan") if completed => {
                    if let Some(text) = str_of(item, "text").filter(|t| !t.trim().is_empty()) {
                        events.push(Event::Tool {
                            name: "proposed_plan".into(),
                            detail: String::new(),
                            output: text.to_string(),
                            truncated: false,
                        });
                    }
                }
                Some("file_change" | "fileChange") if completed => {
                    if str_of(item, "status") != Some("failed") {
                        for change in item.get("changes").and_then(Value::as_array).into_iter().flatten() {
                            if let Some(path) = str_of(change, "path") {
                                events.push(Event::FileChange { path: path.to_string() });
                            }
                        }
                    }
                }
                Some("mcp_tool_call" | "mcpToolCall") if !completed => events.push(Event::Tool {
                    name: format!("{}/{}", str_of(item, "server").unwrap_or("mcp"), str_of(item, "tool").unwrap_or("ferramenta")),
                    detail: String::new(), output: String::new(), truncated: false }),
                Some("web_search" | "webSearch") if !completed => events.push(Event::Tool {
                    name: "Busca na web".into(),
                    detail: shorten(str_of(item, "query").unwrap_or(""), 200), output: String::new(), truncated: false }),
                Some("reasoning") if completed => {
                    if let Some(text) = str_of(item, "text").filter(|t| !t.trim().is_empty()) {
                        events.push(Event::Thinking(format!("{}\n\n", text.trim())));
                    }
                }
                Some("todo_list" | "todoList") => {
                    if let Some(items) = item.get("items") {
                        events.push(Event::Todo(todo_items(items)));
                    }
                }
                Some("error") if completed => events.push(Event::Tool {
                    name: "Aviso".into(),
                    detail: shorten(str_of(item, "message").unwrap_or(""), 200), output: String::new(), truncated: false }),
                _ => {}
            }
        }
        Some("item.updated") => {
            let item = v.get("item").unwrap_or(&Value::Null);
            if matches!(str_of(item, "type"), Some("todo_list" | "todoList")) {
                if let Some(items) = item.get("items") {
                    events.push(Event::Todo(todo_items(items)));
                }
            }
        }
        Some("turn.completed") => {
            let usage = v.get("usage").cloned().unwrap_or(Value::Null);
            // O Codex já inclui os campos de cache na entrada e o raciocínio na saída.
            let cached = usage["cached_input_tokens"].as_u64();
            let details = TokenDetails {
                uncached: usage["input_tokens"].as_u64().zip(cached)
                    .and_then(|(total, read)| total.checked_sub(read)),
                cache_read: cached,
                cache_write: usage["cache_write_input_tokens"].as_u64(),
                reasoning: usage["reasoning_output_tokens"].as_u64(),
            };
            events.push(Event::Usage {
                input_tokens: num_of(&usage, "input_tokens"),
                output_tokens: num_of(&usage, "output_tokens"),
                cost_usd: None,
                details: (details != TokenDetails::default()).then_some(details),
            });
            events.push(Event::Done { ok: true, summary: String::new() });
        }
        Some("turn.failed") => {
            let message = v
                .get("error")
                .and_then(|e| str_of(e, "message"))
                .unwrap_or("O Codex não terminou o turno.")
                .to_string();
            events.push(Event::Error(message.clone()));
            events.push(Event::Done { ok: false, summary: message });
        }
        Some("error") => {
            if let Some(message) = str_of(&v, "message") {
                events.push(Event::Error(message.to_string()));
            }
        }
        _ => {}
    }
    events
}

/// Linha do `opencode run --format json`. O texto chega inteiro; o CLI nem sempre manda um evento final, então o `Done`
/// vem do fim do processo.
pub fn parse_opencode_line(line: &str) -> Vec<Event> {
    let Some(v) = parse_json(line) else { return Vec::new() };
    let part = v.get("part").unwrap_or(&Value::Null);
    let mut events = Vec::new();
    match str_of(&v, "type") {
        Some("step_start") => {
            if let Some(id) = str_of(&v, "sessionID") {
                events.push(Event::Started { session_id: id.to_string() });
            }
        }
        Some("text") => {
            if let Some(text) = str_of(part, "text") {
                events.push(Event::Text(text.to_string()));
            }
        }
        Some("tool_use") => {
            let name = str_of(part, "tool").unwrap_or("ferramenta");
            let state = part.get("state").unwrap_or(&Value::Null);
            let input = state.get("input").unwrap_or(&Value::Null);
            let output = if eh_comando(name) { str_of(state, "output").unwrap_or("").to_string() } else { plano_do_input(name, input) };
            events.push(Event::Tool { name: name.to_string(), detail: tool_detail(input), output, truncated: false });
            if crate::provedores::opencode::comando_falhou(name, state) {
                events.push(Event::ToolFailure);
            }
            if matches!(name, "write" | "edit" | "multiedit" | "patch" | "apply_patch") && str_of(state, "status") == Some("completed") {
                if let Some(path) = path_of(input) {
                    events.push(Event::FileChange { path });
                }
            }
        }
        Some("step_finish") => {
            let tokens = part.get("tokens").unwrap_or(&Value::Null);
            let cache = tokens.get("cache").unwrap_or(&Value::Null);
            let cost = part.get("cost").and_then(Value::as_f64).filter(|c| *c > 0.0);
            events.push(Event::Usage {
                input_tokens: num_of(tokens, "input") + num_of(cache, "read") + num_of(cache, "write"),
                output_tokens: num_of(tokens, "output") + num_of(tokens, "reasoning"),
                cost_usd: cost,
                details: crate::provedores::opencode::detalhes_de_tokens(tokens),
            });
        }
        Some("error") => {
            let error = v.get("error");
            let message = error
                .and_then(|e| str_of(e, "message").or_else(|| e.get("data").and_then(|d| str_of(d, "message"))))
                .unwrap_or("O OpenCode devolveu um erro.");
            let segura = crate::provedores::nucleo::falha_do_provedor(Some(message), None, "provider_error", None).mensagem;
            events.push(Event::Error(segura));
        }
        _ => {}
    }
    events
}

/// Linha do `hermes chat --query-file - --format stream-json`. O Hermes só informa o id da sessão no `result`, no fim.
/// Linhas que não são JSON (avisos) são ignoradas.
pub fn parse_hermes_line(line: &str) -> Vec<Event> {
    let Some(v) = parse_json(line) else { return Vec::new() };
    let mut events = Vec::new();
    match str_of(&v, "type") {
        Some("text") => {
            if let Some(text) = str_of(&v, "text") {
                events.push(Event::Text(text.to_string()));
            }
        }
        Some("tool_use") => {
            let name = str_of(&v, "name").unwrap_or("ferramenta");
            let input = v.get("input").cloned().unwrap_or(Value::Null);
            events.push(Event::Tool {
                name: name.to_string(),
                detail: tool_detail(&input),
                output: plano_do_input(name, &input),
                truncated: false,
            });
        }
        Some("tool_result") => {
            let nome = str_of(&v, "name").unwrap_or("");
            let bruto = str_of(&v, "output").unwrap_or("");
            if eh_comando(nome) && !bruto.is_empty() {
                events.push(Event::Tool { name: String::new(), detail: String::new(), output: bruto.to_string(), truncated: false });
            }
            if v.get("is_error").and_then(Value::as_bool) == Some(true) {
                events.push(Event::ToolFailure);
            } else if v.get("is_error").and_then(Value::as_bool) != Some(true) {
                // a saída da ferramenta é um JSON dentro de uma string; `files_modified` lista o que mudou
                let output = str_of(&v, "output").and_then(parse_json);
                for path in output.as_ref().and_then(|o| o.get("files_modified")).and_then(Value::as_array).into_iter().flatten() {
                    if let Some(path) = path.as_str() {
                        events.push(Event::FileChange { path: path.to_string() });
                    }
                }
            }
        }
        Some("result") => {
            if let Some(id) = str_of(&v, "session_id").filter(|id| !id.is_empty()) {
                events.push(Event::Started { session_id: id.to_string() });
            }
            let tokens = v.get("tokens").cloned().unwrap_or(Value::Null);
            events.push(Event::Usage {
                input_tokens: num_of(&tokens, "input"),
                output_tokens: num_of(&tokens, "output"),
                cost_usd: None,
                details: None,
            });
            let ok = v.get("exit_code").and_then(Value::as_i64).unwrap_or(0) == 0;
            let summary = str_of(&v, "text").unwrap_or("").to_string();
            if !ok {
                let message = if summary.is_empty() { "O Hermes terminou com erro.".to_string() } else { summary.clone() };
                events.push(Event::Error(message.clone()));
                events.push(Event::Done { ok: false, summary: message });
            } else {
                events.push(Event::Done { ok: true, summary });
            }
        }
        _ => {}
    }
    events
}

/// Linha do `grok -p … --output-format streaming-json`. O texto chega em pedaços (`data`). O id da sessão e o gasto
/// fechado vêm só no `end`; as linhas `usage` do meio repetem o mesmo turno e não viram evento.
pub fn parse_grok_line(line: &str) -> Vec<Event> {
    let Some(v) = parse_json(line) else { return Vec::new() };
    let mut events = Vec::new();
    match str_of(&v, "type") {
        Some("text") => {
            if let Some(text) = str_of(&v, "data").filter(|t| !t.is_empty()) {
                events.push(Event::Text(text.to_string()));
            }
        }
        Some("thought") => {
            if let Some(text) = str_of(&v, "data").filter(|t| !t.trim().is_empty()) {
                events.push(Event::Thinking(text.to_string()));
            }
        }
        Some("tool_call") => {
            let name = str_of(&v, "toolName").or_else(|| str_of(&v, "title")).unwrap_or("ferramenta");
            let input = v.get("rawInput").cloned().unwrap_or(Value::Null);
            events.push(Event::Tool { name: name.to_string(), detail: tool_detail(&input), output: plano_do_input(name, &input), truncated: false });
        }
        Some("tool_call_update") => {
            if str_of(&v, "status") == Some("completed")
                && grok_escreve(&v)
                && let Some(path) = grok_path(&v)
            {
                events.push(Event::FileChange { path });
            }
        }
        Some("end") => {
            if let Some(id) = str_of(&v, "sessionId").filter(|id| !id.is_empty()) {
                events.push(Event::Started { session_id: id.to_string() });
            }
            let usage = v.get("usage").cloned().unwrap_or(Value::Null);
            let cached = usage.get("cache_read_input_tokens").and_then(Value::as_u64);
            let written = usage.get("cache_creation_input_tokens").and_then(Value::as_u64);
            let uncached = usage.get("input_tokens").and_then(Value::as_u64);
            let details = TokenDetails {
                uncached,
                cache_read: cached,
                cache_write: written,
                reasoning: usage.get("reasoning_tokens").and_then(Value::as_u64),
            };
            let input = uncached.unwrap_or(0) + cached.unwrap_or(0) + written.unwrap_or(0);
            let output = num_of(&usage, "output_tokens");
            if input > 0 || output > 0 {
                events.push(Event::Usage {
                    input_tokens: input,
                    output_tokens: output,
                    cost_usd: v.get("total_cost_usd").and_then(Value::as_f64).filter(|c| *c > 0.0),
                    details: (details != TokenDetails::default()).then_some(details),
                });
            }
            let reason = str_of(&v, "stopReason").unwrap_or("");
            let ok = reason == "end_turn";
            if ok {
                events.push(Event::Done { ok: true, summary: String::new() });
            } else {
                let message = if reason.is_empty() { "O Grok não terminou o turno.".into() } else { format!("O Grok parou: {reason}.") };
                events.push(Event::Error(message.clone()));
                events.push(Event::Done { ok: false, summary: message });
            }
        }
        Some("error") => {
            let message = str_of(&v, "message").unwrap_or("O Grok devolveu um erro.").to_string();
            events.push(Event::Error(message.clone()));
            events.push(Event::Done { ok: false, summary: message });
        }
        _ => {}
    }
    events
}

pub(super) fn grok_escreve(v: &Value) -> bool {
    matches!(str_of(v, "kind"), Some("edit" | "write" | "delete" | "move"))
        || matches!(str_of(v, "toolName"), Some("search_replace" | "write" | "delete_file" | "apply_patch"))
}

pub(super) fn grok_path(v: &Value) -> Option<String> {
    v.get("locations")
        .and_then(Value::as_array)
        .and_then(|items| items.iter().find_map(|item| str_of(item, "path").map(str::to_string)))
        .or_else(|| v.get("rawInput").and_then(path_of))
}
