//! Integração com o stream JSON do Claude Code e o app-server do Codex.
use super::{Access, Event, Provider, Request, TokenDetails, num_of, str_of};
use serde_json::{Value, json};
use std::collections::HashMap;
#[cfg(test)]
#[path = "../tests/regression/codex_quebra_palavras_no_streaming.rs"]
mod codex_quebra_palavras_no_streaming;
#[cfg(test)]
#[path = "../tests/regression/controle_do_turno_perdido.rs"]
mod controle_do_turno_perdido;
#[cfg(test)]
#[path = "../tests/regression/turno_ao_vivo_cortado_depois_de_mil_linhas.rs"]
mod turno_ao_vivo_cortado_depois_de_mil_linhas;
#[cfg(test)]
#[path = "../tests/regression/stop_mata_o_processo_em_vez_de_interromper_o_turno.rs"]
mod stop_mata_o_processo_em_vez_de_interromper_o_turno;
#[cfg(test)]
#[path = "../tests/regression/aprovacao_desconhecida_recebe_erro_de_protocolo.rs"]
mod aprovacao_desconhecida_recebe_erro_de_protocolo;
#[cfg(test)]
#[path = "../tests/regression/criar_fica_mudo.rs"]
mod criar_fica_mudo;
#[cfg(test)]
#[path = "../tests/regression/gancho_de_ferramenta_enche_a_conversa.rs"]
mod gancho_de_ferramenta_enche_a_conversa;
use std::{
    collections::{BTreeMap, HashSet},
    sync::{Mutex, mpsc::Sender},
};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Approval {
    pub id: String,
    pub tool: String,
    pub detail: String,
}

#[derive(Default)]
struct State {
    writer: Option<Sender<Value>>,
    thread: String,
    turn: String,
    ready: bool,
    pending: BTreeMap<String, (Approval, Value)>,
    steer: Option<(String, String)>,
    sequence: u64,
    /// Teto do T3: 1000 eventos ou 8 MiB retidos ao mesmo tempo (cada linha é solta ao ser despachada).
    orcamento: crate::servico::stream::Orcamento,
}

impl State {
    fn send(&self, frame: Value) -> Result<(), String> {
        self.writer
            .as_ref()
            .ok_or("O turno já encerrou.")?
            .send(frame)
            .map_err(|_| "O canal do provedor fechou.".into())
    }

    fn can_steer(&self) -> bool {
        self.ready && self.writer.is_some() && self.pending.is_empty() && self.steer.is_none()
    }

    fn end(&mut self, mut events: Vec<Event>) -> Vec<Event> {
        self.ready = false;
        if let Some((_, text)) = self.steer.take() {
            events.insert(0, Event::SteerRejected(text));
        }
        events
    }

    fn ask(&mut self, id: String, tool: String, detail: String, frame: &Value) -> Vec<Event> {
        self.pending
            .insert(id.clone(), (Approval { id, tool, detail }, frame.clone()));
        vec![Event::Wake]
    }
}

pub(super) struct Live {
    provider: Provider,
    state: Mutex<State>,
}

impl Live {
    pub fn new(provider: Provider, writer: Sender<Value>) -> Self {
        Self {
            provider,
            state: Mutex::new(State {
                writer: Some(writer),
                ..Default::default()
            }),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn close(&self) {
        let mut state = self.state();
        state.writer = None;
        state.ready = false;
        state.pending.clear();
    }

    pub fn approval(&self) -> Option<Approval> {
        self.state().pending.values().next().map(|(a, _)| a.clone())
    }

    pub fn decide(&self, id: &str, allow: bool) -> Result<(), String> {
        self.responder(id, if allow { Decisao::Permitir } else { Decisao::Recusar })
    }

    pub fn decide_sessao(&self, id: &str) -> Result<(), String> {
        self.responder(id, Decisao::Sessao)
    }

    fn responder(&self, id: &str, decisao: Decisao) -> Result<(), String> {
        let mut state = self.state();
        let (_, frame) = state.pending.get(id).ok_or("Esse pedido já encerrou.")?;
        state.send(approval_response(self.provider, frame, decisao))?;
        state.pending.remove(id);
        Ok(())
    }

    /// Pede ao provedor que interrompa o turno em curso, como o botão Parar do T3 (`interrupt()` do SDK do Claude,
    /// `turn/interrupt` do Codex). A sessão continua viva; o provedor fecha o turno com o próprio resultado. O canal
    /// não é fechado aqui. `Err` quando não há como interromper (ainda sem turno, canal fechado): quem chama cai no
    /// encerramento do processo.
    pub fn interrupt(&self) -> Result<(), String> {
        let state = self.state();
        let frame = match self.provider {
            Provider::ClaudeCode => json!({
                "type": "control_request",
                "request_id": format!("rizoma-interrupt-{}", claude_message_id(state.sequence)),
                "request": {"subtype": "interrupt"}
            }),
            Provider::Codex => {
                if state.thread.is_empty() || state.turn.is_empty() {
                    return Err("O turno ainda não começou no provedor.".into());
                }
                rpc("rizoma-interrupt", "turn/interrupt", json!({"threadId": state.thread, "turnId": state.turn}))
            }
            _ => return Err("Este provedor não aceita interrupção.".into()),
        };
        state.send(frame)
    }

    pub fn can_steer(&self) -> bool {
        self.state().can_steer()
    }

    pub fn steer(&self, text: &str) -> Result<(), String> {
        let (caps, provedor) = match self.provider {
            Provider::ClaudeCode => (crate::servico::comando::do_claude(), "claude"),
            Provider::Codex => (crate::servico::comando::do_codex(), "codex"),
            _ => (crate::servico::comando::do_grok(), "grok"),
        };
        if let Err(recusa) = crate::servico::comando::decidir_desvio(caps, false) {
            let texto = crate::servico::erros::mensagem_de_capacidade(&recusa.capacidade, provedor).unwrap_or(recusa.detalhe);
            return Err(texto);
        }
        let mut state = self.state();
        if !state.can_steer() || text.trim().is_empty() {
            return Err("Aguarde o provedor ou resolva o pedido de aprovação.".into());
        }
        state.sequence += 1;
        let (id, frame) = match self.provider {
            Provider::ClaudeCode => {
                let id = claude_message_id(state.sequence);
                let mut message = claude_user(text, &state.thread, true);
                message["uuid"] = json!(id);
                (id, message)
            }
            Provider::Codex => {
                let id = format!("rizoma-steer-{}", state.sequence);
                let frame = rpc(
                    &id,
                    "turn/steer",
                    json!({
                        "threadId":state.thread,"expectedTurnId":state.turn,"input":[text_input(text)]
                    }),
                );
                (id, frame)
            }
            _ => unreachable!(),
        };
        state.send(frame)?;
        state.steer = Some((id, text.into()));
        Ok(())
    }
}

/// O que a pessoa vê enquanto um gancho do Codex roda ou falha. Sucesso quieto não vira passo.
fn aviso_de_gancho(params: &Value) -> Option<Event> {
    let run = &params["run"];
    let status = str_of(run, "status").unwrap_or("");
    let nome = str_of(run, "statusMessage")
        .filter(|s| !s.trim().is_empty())
        .or_else(|| str_of(run, "eventName"))
        .unwrap_or("gancho");
    let erros: Vec<&str> = run["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| matches!(e["kind"].as_str(), Some("error" | "stop" | "warning")))
        .filter_map(|e| e["text"].as_str().filter(|t| !t.trim().is_empty()))
        .collect();
    let ruim = matches!(status, "failed" | "blocked" | "stopped");
    // Só os ganchos que seguram o turno antes do modelo aparecem enquanto rodam; os de cada ferramenta encheriam a conversa.
    let segura_o_turno = status == "running" && matches!(str_of(run, "eventName"), Some("userPromptSubmit" | "sessionStart"));
    if !ruim && erros.is_empty() && !segura_o_turno {
        return None;
    }
    let mut detail = nome.to_string();
    if !erros.is_empty() {
        detail = format!("{detail} — {}", erros.join(" "));
    } else if ruim {
        detail = format!("{detail} ({status})");
    }
    Some(Event::Tool { name: "gancho".into(), detail, output: String::new(), truncated: false })
}

/// A resposta "não" no formato de cada pedido do Codex que o Rizoma não mostra à pessoa.
fn recusa_do_pedido(method: &str) -> Value {
    match method {
        "item/tool/requestUserInput" => json!({"answers": {}}),
        "item/permissions/requestApproval" => json!({"permissions": {}, "scope": "turn"}),
        "mcpServer/elicitation/request" => json!({"action": "cancel", "content": null}),
        _ => json!({"decision": "decline"}),
    }
}

fn rpc(id: &str, method: &str, params: Value) -> Value {
    json!({"id":id,"method":method,"params":params})
}

fn text_input(text: &str) -> Value {
    json!({"type":"text","text":text,"text_elements":[]})
}

fn claude_message_id(sequence: u64) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tail = (nanos as u64 ^ sequence) & 0xffff_ffff_ffff;
    let first = (nanos >> 32) as u32;
    let second = ((nanos >> 16) & 0xffff) as u16;
    let pid = std::process::id() & 0x0fff;
    format!(
        "{first:08x}-{second:04x}-4{pid:03x}-8{:03x}-{tail:012x}",
        sequence & 0x0fff
    )
}

fn claude_user(text: &str, session: &str, steer: bool) -> Value {
    let mut frame = json!({"type":"user","message":{"role":"user","content":text},"parent_tool_use_id":null,"session_id":session});
    if steer {
        frame["priority"] = json!("next");
    }
    frame
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Decisao {
    Permitir,
    Sessao,
    Recusar,
}

fn approval_response(provider: Provider, frame: &Value, decisao: Decisao) -> Value {
    if provider == Provider::ClaudeCode {
        let mut answer = if decisao == Decisao::Recusar {
            json!({"behavior":"deny","message":"A pessoa recusou esta ação."})
        } else {
            json!({"behavior":"allow","updatedInput":frame["request"]["input"]})
        };
        if decisao == Decisao::Sessao {
            let ferramenta = frame["request"]["tool_name"].as_str().unwrap_or("");
            answer["updatedPermissions"] = json!([{
                "type": "addRules",
                "behavior": "allow",
                "destination": "session",
                "rules": [{"toolName": ferramenta}]
            }]);
        }
        json!({"type":"control_response","response":{"subtype":"success","request_id":frame["request_id"],"response":answer}})
    } else {
        let decision = match decisao {
            Decisao::Permitir => "accept",
            Decisao::Sessao => "acceptForSession",
            Decisao::Recusar => "decline",
        };
        json!({"id":frame["id"],"result":{"decision":decision}})
    }
}

/// O pedido de inicialização do canal do Claude (também usado no pré-aquecimento).
pub(super) fn initialize_frame() -> Value {
    json!({"type":"control_request","request_id":"rizoma-init","request":{"subtype":"initialize"}})
}

pub(super) struct Driver {
    /// O processo já recebeu o `initialize` (pré-aquecido): mandar de novo seria recusado.
    pub initialized: bool,
    req: Request,
    streamed: HashSet<String>,
    has_text: bool,
    baseline: Option<Value>,
    usage: Option<Usage>,
    model: String,
    /// Subagentes do Codex: thread do filho → id do cartão (`collabAgentToolCall`), para os passos dele irem ao cartão.
    children: HashMap<String, String>,
}

impl Driver {
    pub fn new(req: Request) -> Self {
        Self {
            initialized: false,
            req,
            streamed: HashSet::new(),
            has_text: false,
            baseline: None,
            usage: None,
            model: String::new(),
            children: HashMap::new(),
        }
    }

    pub fn start(&self, live: &Live) -> Result<(), String> {
        let state = live.state();
        if live.provider == Provider::ClaudeCode {
            if !self.initialized {
                state.send(initialize_frame())?;
            }
            state.send(claude_user(
                &self.req.effective_prompt(),
                self.req.resume.as_deref().unwrap_or_default(),
                false,
            ))
        } else {
            state.send(rpc("rizoma-init", "initialize", json!({"clientInfo":{"name":"rizoma","title":"Rizoma","version":env!("CARGO_PKG_VERSION")}})))
        }
    }

    pub fn line(&mut self, live: &Live, line: &str) -> Vec<Event> {
        {
            let mut state = live.state();
            if let Err(msg) = state.orcamento.reter(line.len()) {
                return state.end(vec![Event::Done { ok: false, summary: msg }]);
            }
        }
        let events = self.processar(live, line);
        // Semântica do `LiveStreamBudget.ts` do T3: retém ao enfileirar, solta ao entregar. Aqui o consumo é síncrono
        // (a linha já foi despachada), então a retenção acaba com ela; só o que ainda está em fila conta no teto.
        live.state().orcamento.soltar(1, line.len());
        events
    }

    fn processar(&mut self, live: &Live, line: &str) -> Vec<Event> {
        let Ok(frame) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        let mut state = live.state();
        let result = if live.provider == Provider::ClaudeCode {
            self.claude(&mut state, &frame, line)
        } else {
            self.codex(&mut state, &frame)
        };
        result.unwrap_or_else(|summary| state.end(vec![Event::Done { ok: false, summary }]))
    }

    fn claude(
        &mut self,
        state: &mut State,
        frame: &Value,
        line: &str,
    ) -> Result<Vec<Event>, String> {
        match str_of(frame, "type") {
            Some("system") if frame["subtype"] == "init" => {
                state.thread = str_of(frame, "session_id").unwrap_or_default().into()
            }
            Some("stream_event" | "assistant") if !state.thread.is_empty() => state.ready = true,
            Some("control_request") => {
                let id = str_of(frame, "request_id")
                    .ok_or("O Claude enviou um pedido sem identificador.")?;
                let request = &frame["request"];
                if request["subtype"] == "can_use_tool" {
                    let tool = str_of(request, "tool_name").unwrap_or("Ferramenta");
                    let input = &request["input"];
                    if self.req.effective_access() == Access::Approve
                        && tool != "ExitPlanMode"
                        && input.is_object()
                    {
                        return Ok(state.ask(
                            id.into(),
                            tool.into(),
                            serde_json::to_string_pretty(input).unwrap_or_default(),
                            frame,
                        ));
                    }
                    state.send(approval_response(Provider::ClaudeCode, frame, Decisao::Recusar))?;
                    return Ok(vec![Event::Notice(format!(
                        "O pedido de {tool} exige outro modo ou uma resposta estruturada."
                    ))]);
                }
                state.send(
                    json!({"type":"control_response","response":{"subtype":"error","request_id":id,
                    "error":"Solicitação não suportada pelo Rizoma."}}),
                )?;
                return Ok(Vec::new());
            }
            Some("control_cancel_request") => {
                if let Some(id) = str_of(frame, "request_id") {
                    state.pending.remove(id);
                }
                return Ok(vec![Event::Wake]);
            }
            Some("control_response") if frame["response"]["subtype"] == "error" => {
                return Err(str_of(&frame["response"], "error")
                    .unwrap_or("O Claude recusou iniciar o canal.")
                    .into());
            }
            Some("command_lifecycle") if frame["state"] == "started" => {
                let id = str_of(frame, "command_uuid");
                if state
                    .steer
                    .as_ref()
                    .is_some_and(|(pending, _)| Some(pending.as_str()) == id)
                    && let Some((_, accepted)) = state.steer.take()
                {
                    return Ok(vec![Event::SteerAccepted(accepted)]);
                }
            }
            Some("user") if frame["isReplay"] == true => {
                let content = &frame["message"]["content"];
                let text = content.as_str().or_else(|| content[0]["text"].as_str());
                if state
                    .steer
                    .as_ref()
                    .is_some_and(|(_, pending)| Some(pending.as_str()) == text)
                    && let Some((_, accepted)) = state.steer.take()
                {
                    return Ok(vec![Event::SteerAccepted(accepted)]);
                }
            }
            Some("result") => return Ok(state.end(super::parse_claude_line(line))),
            _ => {}
        }
        Ok(super::parse_claude_line(line))
    }

    fn codex(&mut self, state: &mut State, frame: &Value) -> Result<Vec<Event>, String> {
        if let Some(method) = str_of(frame, "method") {
            return self.codex_event(state, method, frame);
        }
        let id = str_of(frame, "id").unwrap_or_default();
        if state
            .steer
            .as_ref()
            .is_some_and(|(expected, _)| expected == id)
            && let Some((_, text)) = state.steer.take()
        {
            return Ok(vec![if frame.get("error").is_some() {
                Event::SteerRejected(text)
            } else {
                Event::SteerAccepted(text)
            }]);
        }
        if let Some(error) = frame.get("error") {
            return Err(str_of(error, "message")
                .unwrap_or("O Codex recusou a solicitação.")
                .into());
        }
        let result = &frame["result"];
        match id {
            "rizoma-init" => {
                state.send(json!({"method":"initialized"}))?;
                let access = self.req.effective_access();
                let sandbox = match access {
                    Access::ReadOnly => "read-only",
                    Access::EditFiles | Access::Approve => "workspace-write",
                    Access::Full => "danger-full-access",
                };
                let policy = if access == Access::Approve {
                    "on-request"
                } else {
                    "never"
                };
                let mut params = json!({"cwd":self.req.cwd,"sandbox":sandbox,"approvalPolicy":policy,"model":self.req.model});
                if let Some(prefix) = self.req.stable_prefix() {
                    params["developerInstructions"] = json!(prefix);
                }
                let method = if let Some(id) = &self.req.resume {
                    params["threadId"] = json!(id);
                    params["excludeTurns"] = json!(true);
                    "thread/resume"
                } else {
                    "thread/start"
                };
                state.send(rpc("rizoma-thread", method, params))?;
            }
            "rizoma-thread" => {
                state.thread = str_of(&result["thread"], "id")
                    .ok_or("O Codex não retornou a conversa.")?
                    .into();
                self.model = str_of(result, "model").unwrap_or_default().into();
                let mut input = vec![text_input(&self.req.effective_prompt())];
                input.extend(
                    self.req
                        .images
                        .iter()
                        .map(|path| json!({"type":"localImage","path":path})),
                );
                state.send(rpc("rizoma-turn", "turn/start", json!({
                    "threadId":state.thread,"input":input,"model":self.req.model,"effort":self.req.effort_flag()
                })))?;
                return Ok(vec![Event::Started {
                    session_id: state.thread.clone(),
                }]);
            }
            "rizoma-turn" => {
                state.turn = str_of(&result["turn"], "id")
                    .ok_or("O Codex não retornou o turno.")?
                    .into();
                state.ready = true;
            }
            _ => {}
        }
        Ok(Vec::new())
    }

    fn codex_text(&mut self, id: &str, text: &str) -> Option<Event> {
        if text.is_empty() {
            return None;
        }
        let new_item = self.streamed.insert(id.to_owned());
        let separator = if new_item && self.has_text {
            "\n\n"
        } else {
            ""
        };
        self.has_text = true;
        Some(Event::Text(format!("{separator}{text}")))
    }

    fn codex_event(
        &mut self,
        state: &mut State,
        method: &str,
        frame: &Value,
    ) -> Result<Vec<Event>, String> {
        let params = &frame["params"];
        // O gancho (userPromptSubmit no Drive, por exemplo) chega com turnId nulo, antes do turno existir.
        // O filtro `belongs` abaixo jogava isso fora e a conversa ficava vazia, sem erro.
        if method == "hook/started" || method == "hook/completed" {
            let daqui = state.thread.is_empty() || params["threadId"].as_str().is_none_or(|id| id == state.thread);
            if daqui && let Some(evento) = aviso_de_gancho(params) {
                return Ok(vec![evento]);
            }
            return Ok(Vec::new());
        }
        if method == "turn/started"
            && params["threadId"].as_str() == Some(state.thread.as_str())
            && state.turn.is_empty()
            && let Some(id) = str_of(&params["turn"], "id")
        {
            state.turn = id.to_owned();
            state.ready = true;
        }
        let belongs = params["threadId"].as_str() == Some(state.thread.as_str())
            && !state.turn.is_empty()
            && params["turnId"].as_str() == Some(state.turn.as_str());
        if let Some(id) = frame.get("id") {
            // Os pedidos de um subagente (a thread do filho) também chegam à pessoa: o agente pai espera por eles.
            let da_conversa = belongs || params["threadId"].as_str().is_some_and(|t| self.children.contains_key(t));
            if da_conversa
                && self.req.effective_access() == Access::Approve
                && matches!(
                    method,
                    "item/commandExecution/requestApproval" | "item/fileChange/requestApproval"
                )
            {
                let tool = if method.contains("commandExecution") {
                    "Comando do Codex"
                } else {
                    "Alteração de arquivo do Codex"
                };
                let detail = ["command", "cwd", "reason", "grantRoot"]
                    .iter()
                    .filter_map(|name| str_of(params, name))
                    .collect::<Vec<_>>()
                    .join("\n");
                return Ok(state.ask(id.to_string(), tool.into(), detail, frame));
            }
            // O resto é recusado de forma limpa (resposta do próprio tipo do pedido), nunca com erro de protocolo:
            // para o Codex, `-32601` faria o subagente ou a ferramenta falhar sem explicação.
            state.send(json!({"id":id,"result":recusa_do_pedido(method)}))?;
            return Ok(Vec::new());
        }
        let mut events = Vec::new();
        let item = &params["item"];
        let item_id = str_of(item, "id").unwrap_or_default();
        let kind = str_of(item, "type").unwrap_or_default();
        if method == "thread/tokenUsage/updated"
            && params["threadId"].as_str() == Some(state.thread.as_str())
        {
            let usage = &params["tokenUsage"];
            if belongs && let (Some(total), Some(last)) = (usage.get("total"), usage.get("last")) {
                self.usage.get_or_insert_with(Usage::default).add(
                    total,
                    last,
                    self.baseline.as_ref(),
                );
                events.push(Event::Context {
                    model: self.model.clone(),
                    used: num_of(last, "inputTokens"),
                });
            }
            self.baseline = usage.get("total").cloned();
            return Ok(events);
        }
        // Passos de um subagente do Codex (a thread do filho): vão para o cartão dele, como no t3code.
        if let Some(parent) = params["threadId"].as_str().and_then(|t| self.children.get(t)).cloned() {
            if method == "serverRequest/resolved" {
                state.pending.remove(&params["requestId"].to_string());
                events.push(Event::Wake);
            }
            if method == "item/started"
                && let Some(detail) = child_step_detail(kind, item)
            {
                events.push(Event::SubagentStep { parent, name: kind.into(), detail: super::shorten(&detail, 200) });
            }
            return Ok(events);
        }
        if !belongs && method != "turn/completed" && method != "serverRequest/resolved" {
            return Ok(events);
        }
        match method {
            "serverRequest/resolved"
                if params["threadId"].as_str() == Some(state.thread.as_str()) =>
            {
                state.pending.remove(&params["requestId"].to_string());
                events.push(Event::Wake);
            }
            "item/agentMessage/delta" => {
                if let (Some(delta), Some(id)) = (str_of(params, "delta"), str_of(params, "itemId"))
                {
                    events.extend(self.codex_text(id, delta));
                }
            }
            "item/reasoning/summaryTextDelta" => {
                if let Some(delta) = str_of(params, "delta") {
                    events.push(Event::Thinking(delta.into()));
                }
            }
            "item/started" | "item/completed" if kind == "collabAgentToolCall" => {
                // Subagente do Codex, como o t3code (`collabAgentToolCall` com `spawnAgent`): um cartão por chamada.
                if str_of(item, "tool") == Some("spawnAgent") {
                    for child in item["receiverThreadIds"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                        self.children.insert(child.to_owned(), item_id.to_owned());
                    }
                    if method == "item/started" {
                        events.push(Event::Subagent {
                            id: item_id.into(),
                            name: "Subagente do Codex".into(),
                            model: str_of(item, "model").unwrap_or_default().into(),
                            task: super::shorten(str_of(item, "prompt").unwrap_or_default(), 300),
                        });
                    } else {
                        let status = str_of(item, "status").unwrap_or_default();
                        let summary = item["agentsStates"]
                            .as_object()
                            .into_iter()
                            .flat_map(|states| states.values())
                            .find_map(|s| str_of(s, "message"))
                            .unwrap_or_default();
                        events.push(Event::SubagentDone { id: item_id.into(), ok: status == "completed", summary: summary.into() });
                    }
                }
            }
            "item/started" if kind == "subAgentActivity" => {
                // O ciclo do filho (começou, interagiu, parou, terminou) aparece como passo no cartão dele.
                let card = str_of(item, "agentThreadId").and_then(|t| self.children.get(t)).cloned();
                if let Some(parent) = card {
                    let what = match str_of(item, "kind").unwrap_or_default() {
                        "started" => "começou",
                        "interacted" => "recebeu uma mensagem",
                        "interrupted" => "foi interrompido",
                        "completed" => "terminou",
                        other => other,
                    };
                    events.push(Event::SubagentStep { parent, name: "Subagente".into(), detail: what.into() });
                }
            }
            "item/started" => {
                let detail = match kind {
                    "commandExecution" => str_of(item, "command"),
                    "mcpToolCall" | "dynamicToolCall" => str_of(item, "tool"),
                    "fileChange" => str_of(&item["changes"][0], "path"),
                    "webSearch" => str_of(item, "query"),
                    _ => return Ok(events),
                };
                events.push(Event::Tool {
                    name: kind.into(),
                    detail: super::shorten(detail.unwrap_or_default(), 200), output: String::new(), truncated: false });
            }
            "item/completed" => {
                if kind == "agentMessage"
                    && !self.streamed.contains(item_id)
                    && let Some(text) = str_of(item, "text")
                {
                    events.extend(self.codex_text(item_id, text));
                }
                if kind == "commandExecution" || kind == "command_execution" {
                    let saida = str_of(item, "aggregatedOutput")
                        .or_else(|| str_of(item, "aggregated_output"))
                        .or_else(|| str_of(item, "output"))
                        .unwrap_or("");
                    if !saida.is_empty() {
                        events.push(Event::Tool {
                            name: kind.into(),
                            detail: super::shorten(str_of(item, "command").unwrap_or(""), 200),
                            output: saida.into(),
                            truncated: item.get("truncated").and_then(Value::as_bool).unwrap_or(false),
                        });
                    }
                }
                if kind == "plan" {
                    if let Some(text) = str_of(item, "text").filter(|t| !t.trim().is_empty()) {
                        events.push(Event::Tool { name: "proposed_plan".into(), detail: String::new(), output: text.into(), truncated: false });
                    }
                }
                if kind == "fileChange" && item["status"] == "completed" {
                    for change in item["changes"].as_array().into_iter().flatten() {
                        if let Some(path) = str_of(change, "path") {
                            events.push(Event::FileChange { path: path.into() });
                        }
                    }
                }
                if item["status"] == "failed" || item["exitCode"].as_i64().is_some_and(|c| c != 0) {
                    events.push(Event::ToolFailure);
                }
            }
            "turn/plan/updated" => events.push(Event::Todo(super::todo_items(&params["plan"]))),
            "turn/completed" if params["threadId"].as_str() == Some(state.thread.as_str()) => {
                let turn = &params["turn"];
                if !state.turn.is_empty() && str_of(turn, "id") != Some(state.turn.as_str()) {
                    return Ok(events);
                }
                if let Some(usage) = self.usage.take() {
                    events.push(usage.event());
                }
                let ok = turn["status"] == "completed";
                let summary = match str_of(turn, "status") {
                    Some("completed") => String::new(),
                    Some("interrupted") => super::CANCELLED.into(),
                    _ => str_of(&turn["error"], "message")
                        .unwrap_or("O turno do Codex falhou.")
                        .into(),
                };
                events.push(Event::Done { ok, summary });
                return Ok(state.end(events));
            }
            "error" if params["willRetry"] == true => {
                events.push(Event::Notice("Codex vai tentar se reconectar.".into()))
            }
            _ => {}
        }
        Ok(events)
    }
}

const TOKEN_KEYS: [&str; 5] = [
    "inputTokens",
    "cachedInputTokens",
    "cacheWriteInputTokens",
    "outputTokens",
    "reasoningOutputTokens",
];

/// Adaptado de CodexTurnTokenUsage.ts do T3 Code (MIT). O primeiro total pode incluir turnos anteriores.
#[derive(Default)]
struct Usage(Option<[Option<u64>; 5]>);

impl Usage {
    fn add(&mut self, total: &Value, last: &Value, baseline: Option<&Value>) {
        let incremental = baseline.filter(|previous| {
            [0, 1, 3, 4]
                .into_iter()
                .all(|i| num_of(total, TOKEN_KEYS[i]) >= num_of(previous, TOKEN_KEYS[i]))
        });
        let delta = TOKEN_KEYS.map(|key| {
            if let Some(previous) = incremental {
                total[key].as_u64()?.checked_sub(previous[key].as_u64()?)
            } else {
                last[key].as_u64()
            }
        });
        self.0 = Some(match self.0 {
            None => delta,
            Some(values) => {
                std::array::from_fn(|i| values[i].zip(delta[i]).map(|(a, b)| a.saturating_add(b)))
            }
        });
    }

    fn event(self) -> Event {
        let [input, read, write, output, reasoning] = self.0.unwrap_or_default();
        Event::Usage {
            input_tokens: input.unwrap_or_default(),
            output_tokens: output.unwrap_or_default(),
            cost_usd: None,
            details: Some(TokenDetails {
                uncached: input
                    .zip(read)
                    .and_then(|(n, r)| n.checked_sub(r)?.checked_sub(write.unwrap_or(0))),
                cache_read: read,
                cache_write: write,
                reasoning,
            }),
        }
    }
}

/// O que mostrar de um passo do filho (mesmos tipos de item que o agente principal mostra).
fn child_step_detail(kind: &str, item: &Value) -> Option<String> {
    let detail = match kind {
        "commandExecution" => str_of(item, "command"),
        "mcpToolCall" | "dynamicToolCall" => str_of(item, "tool"),
        "fileChange" => str_of(&item["changes"][0], "path"),
        "webSearch" => str_of(item, "query"),
        _ => return None,
    };
    Some(detail.unwrap_or_default().to_owned())
}

#[cfg(test)]
mod subagentes_do_codex {
    use super::*;
    use std::sync::mpsc;

    /// Subagentes do Codex (t3code: `collabAgentToolCall` + `subAgentActivity`): o cartão nasce no `spawnAgent`, os
    /// passos que chegam na thread do filho vão para ele, e o fim do item fecha o cartão.
    #[test]
    fn passos_da_thread_do_filho_vao_para_o_cartao() {
        let mut req = Request::new(Provider::Codex, std::env::current_exe().unwrap(), "teste", std::env::current_dir().unwrap());
        req.interactive = true;
        let (tx, rx) = mpsc::channel();
        let live = Live::new(Provider::Codex, tx);
        let mut driver = Driver::new(req);
        driver.line(&live, r#"{"id":"rizoma-thread","result":{"thread":{"id":"s"}}}"#);
        let _ = rx.try_recv();
        driver.line(&live, r#"{"id":"rizoma-turn","result":{"turn":{"id":"t"}}}"#);
        let collab = |method: &str, status: &str| {
            json!({"method": method, "params": {"threadId":"s","turnId":"t","item": {
                "type":"collabAgentToolCall","id":"c1","tool":"spawnAgent","status":status,"model":"gpt-6-luna",
                "prompt":"Leia os testes","receiverThreadIds":["filho"],"senderThreadId":"s",
                "agentsStates": {"filho": {"message":"Li 4 arquivos."}}
            }}}).to_string()
        };
        let mut events = driver.line(&live, &collab("item/started", "inProgress"));
        events.extend(driver.line(&live, &json!({"method":"item/started","params":{"threadId":"filho","turnId":"x","item":{"type":"commandExecution","id":"k","command":"cargo test"}}}).to_string()));
        events.extend(driver.line(&live, &json!({"method":"item/started","params":{"threadId":"s","turnId":"t","item":{"type":"subAgentActivity","id":"a","agentPath":"/filho","agentThreadId":"filho","kind":"completed"}}}).to_string()));
        events.extend(driver.line(&live, &collab("item/completed", "completed")));
        let mut list = Vec::new();
        for e in &events {
            crate::t3::subagentes::apply(&mut list, e, 0);
        }
        assert!(!events.iter().any(|e| matches!(e, Event::Tool { .. })), "o passo do filho não vira passo do principal: {events:?}");
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].model.as_str(), list[0].task.as_str()), ("gpt-6-luna", "Leia os testes"));
        assert_eq!(list[0].steps, vec!["commandExecution · cargo test", "Subagente · terminou"]);
        assert_eq!((list[0].status, list[0].summary.as_str()), (crate::t3::subagentes::Status::Done, "Li 4 arquivos."));
    }
}
