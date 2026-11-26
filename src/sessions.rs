//! Motor de sessões do Início: roda um CLI de agente (Claude Code, Codex, OpenCode ou Hermes) em modo não interativo,
//! lê a saída JSON linha a linha e entrega eventos já traduzidos (`Event`) por um canal.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (https://github.com/pingdotgg/t3code).
//! Adaptado do t3code (reescrito em Rust, sem o SDK nem o app-server):
//! - `apps/server/src/orchestration-v2/Adapters/ClaudeAdapterV2.ts`: o mapa de permissões (somente leitura vira `dontAsk` com
//!   `Read`, `Glob` e `Grep` liberados, como em `CLAUDE_READ_ONLY_ALLOWED_TOOLS`; editar arquivos vira `acceptEdits`), o
//!   tratamento de mensagens de subagente (`parent_tool_use_id`) e do resultado (`result`/`subtype`);
//! - `apps/server/src/provider/ClaudeTurnTokenUsage.ts`: a conta de entrada do Claude soma `input_tokens`,
//!   `cache_read_input_tokens` e `cache_creation_input_tokens` (os campos cobrados), e a saída já inclui o pensamento;
//! - `apps/server/src/provider/CodexTurnTokenUsage.ts`: no Codex o cache já está dentro de `input_tokens`, e os tokens de
//!   raciocínio já estão dentro de `output_tokens`, então não se somam de novo;
//! - `apps/server/src/orchestration-v2/Adapters/CodexAdapterV2.ts` (`runtimeModeDefaults`): somente leitura = sandbox
//!   `read-only`, editar arquivos = `workspace-write`, sem aprovação interativa no meio do turno;
//! - `apps/server/src/provider/CodexToolPresentation.ts`: a ideia de dar a cada chamada de ferramenta um título curto e um
//!   detalhe legível.
//!
//! MIT License. Copyright (c) 2026 T3 Tools Inc.
//! Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
//! documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
//! rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
//! persons to whom the Software is furnished to do so, subject to the following conditions: The above copyright notice and
//! this permission notice shall be included in all copies or substantial portions of the Software. THE SOFTWARE IS PROVIDED
//! "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
//! MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS
//! BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
//!
//! Como as sessões funcionam:
//! - O pedido vai **sempre por stdin** (nunca na linha de comando): aspas, acentos, quebras de linha e prompts de mais de
//!   30.000 caracteres não quebram no Windows.
//! - A pessoa escolhe `Access` antes de enviar; não há aprovação no meio do turno. Claude e Codex aplicam isso com
//!   permissão e sandbox do próprio CLI. OpenCode e Hermes não têm sandbox: a restrição é por agente (`plan`) e por
//!   conjunto de ferramentas (ver `Access`).
//! - A sequência de eventos termina **sempre** com um `Done`, também em cancelamento e falha. `Error` é uma mensagem de
//!   problema e pode vir antes do `Done { ok: false }`.
//! - `Usage` é aditivo: cada evento traz só o que foi gasto desde o anterior (Claude, Codex e Hermes mandam um só, no fim;
//!   o OpenCode manda um por etapa). A entrada de todos os provedores já inclui o cache lido e escrito.
//! - `Request::isolated` ignora a configuração global do usuário (hooks, MCP, instruções). Sem isso, os hooks do vault
//!   gravam um registro de cada sessão em `06-registros/` e o OpenCode lê as instruções do vault.
#![allow(dead_code)]

use std::{
    ffi::OsString,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

use serde_json::Value;
use std::time::{Duration, Instant as Clock};

#[path = "live.rs"]
mod live;

#[path = "job.rs"]
pub(crate) mod job;

#[cfg(test)]
#[path = "../tests/regression/turno_aceito_sem_validar.rs"]
mod turno_aceito_sem_validar;
#[cfg(test)]
#[path = "../tests/regression/parar_o_turno_encerra_o_processo_so_depois_do_prazo.rs"]
mod parar_o_turno_encerra_o_processo_so_depois_do_prazo;
#[cfg(test)]
#[path = "../tests/regression/stderr_de_neto_trava_o_fim_do_turno.rs"]
mod stderr_de_neto_trava_o_fim_do_turno;
#[cfg(test)]
#[path = "../tests/regression/linha_enorme_do_processo_sem_teto.rs"]
mod linha_enorme_do_processo_sem_teto;
pub use live::Approval;

use crate::local::{Result as Res, hidden};

// ---------------------------------------------------------------------------------------------------------------------
// API pública
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Provider {
    ClaudeCode,
    Codex,
    OpenCode,
    Hermes,
    Grok,
}

impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Provider::ClaudeCode => "Claude Code",
            Provider::Codex => "Codex",
            Provider::OpenCode => "OpenCode",
            Provider::Hermes => "Hermes",
            Provider::Grok => "Grok",
        }
    }
}

/// O que a sessão pode fazer. Escolhido pela pessoa antes de enviar.
///
/// - Claude Code: `ReadOnly` = `--permission-mode dontAsk` com só `Read`, `Glob` e `Grep`; `EditFiles` = `acceptEdits`
///   (edita arquivos, mas comandos de shell são negados).
/// - Codex: `ReadOnly` = sandbox `read-only`; `EditFiles` = `workspace-write` (edita na pasta; o shell roda dentro do sandbox).
/// - OpenCode (sem sandbox): `ReadOnly` = agente `plan` (não edita); `EditFiles` = agente padrão com `--auto`, que também
///   libera comandos de shell.
/// - Hermes (sem sandbox): `ReadOnly` = só as ferramentas web, visão, skills, tarefas, perguntas e busca de sessões (**sem
///   ler arquivos**); `EditFiles` = acrescenta a de arquivos, ainda sem terminal. `Full` acrescenta terminal e execução
///   de código: o computador inteiro, fora da pasta.
/// - `Full` no Claude é `--permission-mode bypassPermissions`. No Codex, `danger-full-access`. No OpenCode não há flag
///   mais larga que `--auto`: acesso total e pode editar são o mesmo comando.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Access {
    ReadOnly,
    EditFiles,
    Approve,
    Full,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Request {
    pub provider: Provider,
    pub exe: PathBuf,
    pub prompt: String,
    pub cwd: PathBuf,
    /// Id da sessão devolvido antes por `Event::Started` (no Hermes, só no fim da sessão).
    pub resume: Option<String>,
    /// Formato de cada CLI: Claude `claude-opus-5-5`, Codex `gpt-…`, OpenCode `provedor/modelo#variante`, Hermes `provedor/modelo`.
    pub model: Option<String>,
    /// Só o Hermes: `--provider` (ex.: `openai-codex`). No modo isolado ele não lê o perfil do usuário, então `model` e
    /// `model_provider` são obrigatórios; sem o provedor, o Hermes cai no OpenRouter.
    pub model_provider: Option<String>,
    pub access: Access,
    /// Não carrega a configuração global do usuário. Falso por padrão; os testes reais usam verdadeiro.
    pub isolated: bool,
    /// Esforço de raciocínio (`low`, `medium`, `high`, `xhigh`, `max`…; as opções vêm de `t3::models`). Claude
    /// `--effort`, Codex `-c model_reasoning_effort="…"`, Hermes `--reasoning`. O OpenCode não tem flag de esforço:
    /// lá ele é ignorado. Valor com algo além de letras, números, `-` e `_` é ignorado.
    pub effort: Option<String>,
    /// Modo Planejar: o agente investiga e responde com um plano, sem alterar nada. Claude `--permission-mode plan`;
    /// OpenCode `--agent plan`; Codex e Hermes não têm modo de plano no CLI: recebem `PLAN_INSTRUCTION` antes do pedido
    /// e rodam em somente leitura (o `access` é ignorado). Se `plan` e `create` vierem juntos, o plano ganha.
    pub plan: bool,
    /// Modo Criar: o agente implementa na pasta. Não força somente leitura. A instrução vai na frente do pedido.
    pub create: bool,
    /// Variáveis a mais para o processo. A conta do Claude vai aqui (`CLAUDE_CONFIG_DIR`, ver `contas.rs`).
    pub extra_env: Vec<(String, String)>,
    /// Imagens anexadas. Codex: `--image`. Claude, OpenCode e Hermes: o caminho vai no fim do pedido, para a
    /// ferramenta de leitura do agente abrir.
    pub images: Vec<PathBuf>,
    /// Protocolo bidirecional no Início, mantendo disponível o CLI de uma rodada para integrações.
    pub interactive: bool,
    pub verification: Option<crate::verify::Checks>,
    /// Instrumentação no instante em que o processo entrega o texto.
    pub telemetry: bool,
    pub stable_instructions: String,
    pub verifier_guidance: bool,
    /// Modo enxuto: o Claude não carrega os servidores MCP do usuário (`--strict-mcp-config`). Medido em 18/11/2026
    /// numa tarefa curta com Sonnet 5.5: US$ 0,043 e 4,4 s contra US$ 0,072–0,081 e 6,5–16 s com os MCP do usuário.
    pub lean: bool,
    /// Laboratório "Sugerir o próximo pedido" (T3 #28047): o Claude ao vivo recebe `--prompt-suggestions` e, depois do
    /// `result`, a leitura espera a `prompt_suggestion` até o processo sair (ENCAIXE paridade-b).
    pub prompt_suggestions: bool,
    /// Modo rápido do Claude (`--settings {"fastMode":true}`; T3 #33588). Só o Claude Code usa.
    #[serde(default)]
    pub fast_mode: bool,
}

/// Desliga a chamada auxiliar ao Haiku que o Claude Code faz em cada execução (917 tokens por turno, medido) e a
/// telemetria. Variável documentada do Claude Code; não muda o modelo, as ferramentas nem a identificação do cliente.
pub const CLAUDE_QUIET_ENV: (&str, &str) = ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");

/// O que vai antes do pedido no modo Planejar quando o CLI não tem esse modo (Codex e Hermes).
pub const PLAN_INSTRUCTION: &str = "Modo Planejar: não altere arquivos e não rode comandos que mudem algo. Investigue o \
necessário e responda com um plano numerado do que você faria, com os arquivos envolvidos e os riscos. Pedido:\n\n";

/// Pedido de correção depois de uma verificação que falhou (uma tentativa, na mesma sessão). O agente recebe o motivo
/// real da falha em vez de a tarefa ficar dada como pronta.
pub const AUTOFIX_MARK: &str = "A verificação automática do Rizoma reprovou";

pub fn autofix_prompt(detail: &str) -> String {
    let detail = detail.trim();
    let detail: String = if detail.chars().count() > 4000 { detail.chars().take(4000).collect::<String>() + "\n[…]" } else { detail.to_owned() };
    format!(
        "{AUTOFIX_MARK} a sua última entrega:\n\n{detail}\n\nCorrija a causa com o menor diff possível. \
Para respostas em texto, reescreva a resposta inteira já corrigida. Confira o ponto que falhou antes de terminar; \
o Rizoma roda a verificação de novo."
    )
}

/// O que vai antes do pedido no modo Criar, em qualquer CLI.
pub const CREATE_INSTRUCTION: &str = "Modo Criar: implemente o pedido na pasta, com o menor diff que resolve, e confira com um teste ou um comando curto.";

impl Request {
    /// O esforço, se for um nome válido de nível.
    fn effort_flag(&self) -> Option<&str> {
        self.effort
            .as_deref()
            .map(str::trim)
            .filter(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    }

    /// O acesso de fato: o modo Planejar é sempre somente leitura.
    pub fn effective_access(&self) -> Access {
        if self.plan { Access::ReadOnly } else { self.access }
    }

    /// Guia salvo do agente, separado da conversa quando o provedor aceita um prefixo próprio.
    pub(super) fn stable_prefix(&self) -> Option<&str> {
        let text = self.stable_instructions.trim();
        let supported = match self.provider {
            Provider::ClaudeCode => text.len() <= 4000 && !text.contains('\0'),
            Provider::Codex => live_provider(self).is_some(),
            _ => false,
        };
        (supported && !text.is_empty()).then_some(text)
    }

    /// Monta a mensagem mutável depois da configuração estável de instruções e ferramentas.
    pub fn effective_prompt(&self) -> String {
        let prompt = if self.verifier_guidance && !self.plan
            && self.verification.as_ref().is_some_and(|checks| !checks.command.is_empty())
        {
            format!("A aplicação já executa a suíte de aceitação configurada após esta resposta. Evite repetir essa suíte ou tentar contornar uma permissão negada. Rode verificações próprias se o pedido exigir ou se forem necessárias para diagnosticar. Distinga os testes que você rodou da verificação automática.\n\n{}", self.prompt)
        } else { self.prompt.clone() };
        // Faixa de palavras conferida no fim: dizer o alvo antes evita a rodada de correção (que custa ~3×).
        let prompt = match self.verification.as_ref().and_then(|checks| checks.words) {
            Some(range) if !self.plan => format!("{prompt}\n\n{}", crate::verify::length_hint(range)),
            _ => prompt,
        };
        let base = if self.plan && matches!(self.provider, Provider::Codex | Provider::Hermes) {
            format!("{PLAN_INSTRUCTION}{prompt}")
        } else if self.create && !self.plan {
            format!("{CREATE_INSTRUCTION}\n\n{prompt}")
        } else {
            prompt
        };
        let base = if self.stable_prefix().is_none() {
            crate::agentes::with_instructions(&self.stable_instructions, &base)
        } else { base };
        if self.images.is_empty() || self.provider == Provider::Codex {
            return base;
        }
        let list: Vec<String> = self.images.iter().map(|p| format!("- {}", p.display())).collect();
        format!("{base}\n\nImagens anexadas (abra cada uma com a ferramenta de leitura de arquivos):\n{}", list.join("\n"))
    }

    pub fn new(provider: Provider, exe: PathBuf, prompt: impl Into<String>, cwd: PathBuf) -> Self {
        Self {
            provider,
            exe,
            prompt: prompt.into(),
            cwd,
            resume: None,
            model: None,
            model_provider: None,
            access: Access::ReadOnly,
            isolated: false,
            effort: None,
            plan: false,
            create: false,
            extra_env: Vec::new(),
            images: Vec::new(),
            interactive: false,
            verification: None,
            telemetry: false,
            stable_instructions: String::new(),
            verifier_guidance: true,
            lean: false,
            prompt_suggestions: false,
            fast_mode: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Event {
    /// Id da sessão (usar em `Request::resume`). Só o primeiro é entregue.
    Started { session_id: String },
    /// Trecho da resposta. Claude entrega em pedaços; os outros, um bloco por mensagem (blocos seguintes vêm com `\n\n` na frente).
    Text(String),
    Tool {
        name: String,
        detail: String,
        /// Saída do comando. Vazia quando o provedor ainda não mandou.
        #[serde(default)]
        output: String,
        /// A saída foi cortada no começo ("Saída anterior oculta").
        #[serde(default)]
        truncated: bool,
    },
    /// O agente principal disparou um subagente (Claude `Task`/`Agent`, Codex `collabAgentToolCall` `spawnAgent`).
    Subagent { id: String, name: String, model: String, task: String },
    /// Um passo de um subagente (Claude: `tool_use` com `parent_tool_use_id`).
    SubagentStep { parent: String, name: String, detail: String },
    /// O subagente devolveu o resultado.
    SubagentDone { id: String, ok: bool, summary: String },
    FileChange { path: String },
    Usage {
        input_tokens: u64,
        output_tokens: u64,
        cost_usd: Option<f64>,
        details: Option<TokenDetails>,
    },
    /// Sempre o último evento. `summary` é a resposta final (ou o motivo, quando `ok` é falso).
    Done { ok: bool, summary: String },
    Error(String),
    /// Trecho do raciocínio do modelo (Claude `thinking_delta`, Codex item `reasoning`).
    Thinking(String),
    /// Janela de limite da assinatura, como o CLI informa a cada turno (Claude `rate_limit_event`).
    /// `window`: `five_hour`, `seven_day`, `seven_day_opus`…; `pct` de 0 a 100; `resets_at` em segundos Unix.
    RateLimit { window: String, pct: f64, resets_at: i64 },
    /// Contexto em uso na última chamada ao modelo (entrada + cache lido + cache escrito) e o modelo que respondeu.
    Context { model: String, used: u64 },
    /// Uso por modelo no fim do turno, com o tamanho da janela de contexto (Claude `modelUsage`).
    Models(Vec<ModelUse>),
    /// A lista de tarefas do agente (Claude `TodoWrite`, Codex `todo_list`), inteira a cada atualização.
    Todo(Vec<TodoItem>),
    /// O agente fez perguntas (`AskUserQuestion` do Claude): a próxima mensagem da pessoa as responde, com anexos.
    Question(Vec<crate::t3::pergunta::Pergunta>),
    ToolFailure,
    FirstText(u64),
    Verifying,
    Verified(crate::verify::Result),
    TurnDiff(String),
    SteerAccepted(String),
    SteerRejected(String),
    Notice(String),
    Wake,
    /// O próximo pedido previsto pelo provedor (Claude `prompt_suggestion`), chega antes do `Done` do turno concluído.
    PromptSuggestion(String),
}

/// Componentes fornecidos pelo harness. Ausência significa que o provedor não informou o valor.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TokenDetails {
    pub uncached: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    pub reasoning: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModelUse {
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: f64,
    pub context_window: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<TokenDetails>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TodoItem {
    pub text: String,
    /// `pending`, `in_progress` ou `completed`.
    pub status: String,
}

/// `todos` do `TodoWrite` do Claude (`content`/`status`) ou `items` do Codex (`text`/`completed`).
fn todo_items(list: &Value) -> Vec<TodoItem> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let text = str_of(t, "content").or_else(|| str_of(t, "text"))?.trim().to_string();
            let status = match (str_of(t, "status"), t.get("completed").and_then(Value::as_bool)) {
                (Some(s), _) => s.to_string(),
                (None, Some(true)) => "completed".into(),
                _ => "pending".into(),
            };
            (!text.is_empty()).then_some(TodoItem { text, status })
        })
        .collect()
}

/// Resumo do `Done { ok: false }` de uma sessão cancelada por `Session::cancel`.
pub const CANCELLED: &str = "Sessão cancelada.";

pub(crate) fn drain_events(receiver: &Receiver<Event>) -> Vec<Event> {
    let mut events = Vec::new();
    loop {
        match receiver.try_recv() {
            Ok(event) => {
                let done = matches!(event, Event::Done { .. });
                events.push(event);
                if done {
                    break;
                }
            }
            Err(mpsc::TryRecvError::Empty) => break,
            Err(mpsc::TryRecvError::Disconnected) => {
                events.push(Event::Done { ok: false, summary: "A sessão terminou sem resposta.".into() });
                break;
            }
        }
    }
    events
}

pub struct Session {
    pub events: Receiver<Event>,
    control: Arc<Control>,
    live: Option<Arc<live::Live>>,
    /// O turno roda num executor separado (`runner`), que continua com o app fechado.
    remote: Option<Arc<crate::runner::Remote>>,
}

impl Session {
    /// Uma sessão que só acompanha o executor de um turno (`runner::attach`).
    pub(crate) fn remote(events: Receiver<Event>, remote: Arc<crate::runner::Remote>) -> Self {
        Self { events, control: Arc::new(Control::default()), live: None, remote: Some(remote) }
    }

    /// Para o turno: pede ao provedor que interrompa (como o botão Parar do T3: `interrupt` do Claude, `turn/interrupt`
    /// do Codex) e deixa a sessão viva. Só se o turno não fechar em ~3 s, ou se não há canal, mata o processo e os
    /// filhos dele. O canal ainda entrega `Done { ok: false }`.
    pub fn cancel(&self) {
        self.cancel_com_prazo(Duration::from_secs(3));
    }

    pub(crate) fn cancel_com_prazo(&self, prazo: Duration) {
        if let Some(remote) = &self.remote {
            remote.cancel();
            return;
        }
        if self.control.cancelled.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(live) = &self.live
            && live.interrupt().is_ok()
        {
            let (control, live) = (Arc::clone(&self.control), Arc::clone(live));
            thread::spawn(move || {
                let limite = Clock::now() + prazo;
                while Clock::now() < limite {
                    if control.pid.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
                        return; // o turno fechou sozinho
                    }
                    thread::sleep(Duration::from_millis(25));
                }
                control.matar();
                live.close();
            });
            return;
        }
        self.control.matar();
        if let Some(live) = &self.live { live.close(); }
    }

    /// O pid do CLI enquanto o processo vive (o executor o grava em `cli.pid` na pasta do turno).
    pub fn pid(&self) -> Option<u32> {
        *self.control.pid.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn approval(&self) -> Option<Approval> {
        if let Some(remote) = &self.remote {
            return remote.approval();
        }
        self.live.as_ref()?.approval()
    }

    pub fn decide(&self, id: &str, allow: bool) -> Result<(), String> {
        if let Some(remote) = &self.remote {
            return remote.decide(id, allow);
        }
        self.live.as_ref().ok_or("Este provedor está sem canal de aprovação.")?.decide(id, allow)
    }

    /// "Sempre nesta sessão": o provedor recebe `acceptForSession` (Codex) ou a permissão de sessão (Claude).
    pub fn decide_sessao(&self, id: &str) -> Result<(), String> {
        if let Some(remote) = &self.remote {
            return remote.decide_sessao(id);
        }
        self.live.as_ref().ok_or("Este provedor está sem canal de aprovação.")?.decide_sessao(id)
    }

    pub fn can_steer(&self) -> bool {
        if let Some(remote) = &self.remote {
            return remote.can_steer();
        }
        self.live.as_ref().is_some_and(|live| live.can_steer())
    }

    pub fn steer(&self, text: &str) -> Result<(), String> {
        if let Some(remote) = &self.remote {
            return remote.steer(text);
        }
        self.live.as_ref().ok_or("Este provedor está sem canal de orientação.")?.steer(text)
    }

    /// Avisa o executor de que o app está aberto (ele só manda aviso do Windows quando o app está fechado).
    pub fn heartbeat(&self) {
        if let Some(remote) = &self.remote {
            remote.heartbeat();
        }
    }
}

/// Começa uma sessão. `wake` roda a cada evento novo (use `ctx.request_repaint`).
pub fn spawn(req: Request, wake: impl Fn() + Send + 'static) -> Res<Session> {
    let plan = plan_for(&req)?;
    spawn_plan(plan, wake)
}

// ---------------------------------------------------------------------------------------------------------------------
// Argumentos e ambiente de cada provedor
// ---------------------------------------------------------------------------------------------------------------------

fn os(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

/// Argumentos do CLI. O pedido não está aqui: vai por stdin. A pasta de trabalho é a do processo (`current_dir`),
/// exceto no Hermes, que também recebe `--in`.
pub fn build_args(req: &Request) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::new();
    let live = live_provider(req);
    if live == Some(Provider::Codex) {
        return os(&["app-server", "--stdio"]);
    }
    let effort = req.effort_flag();
    let access = req.effective_access();
    let mut add = |items: &[&str]| args.extend(os(items));
    match req.provider {
        Provider::ClaudeCode => {
            add(&["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"]);
            if live.is_some() {
                add(&["--input-format", "stream-json", "--replay-user-messages"]);
            }
            if let Some(prefix) = req.stable_prefix() {
                add(&[&format!("--append-system-prompt={prefix}")]);
            }
            match (req.plan, access) {
                (true, _) => add(&["--permission-mode", "plan"]),
                (false, Access::ReadOnly) => add(&["--permission-mode", "dontAsk", "--allowedTools", "Read,Glob,Grep"]),
                (false, Access::EditFiles) => add(&["--permission-mode", "acceptEdits"]),
                (false, Access::Approve) => add(&["--permission-mode", "default", "--permission-prompt-tool", "stdio", "--permission-prompts", "host"]),
                (false, Access::Full) => add(&["--permission-mode", "bypassPermissions"]),
            }
            if let Some(model) = &req.model {
                add(&["--model", model]);
            }
            if let Some(effort) = effort {
                add(&["--effort", effort]);
            }
            if req.fast_mode {
                add(&["--settings", crate::contratos::modo_rapido::CLAUDE_ARGUMENTO]);
            }
            if let Some(id) = &req.resume {
                add(&["--resume", id]);
            }
            if req.isolated {
                add(&["--setting-sources", "project,local", "--strict-mcp-config"]);
            } else if req.lean {
                add(&["--strict-mcp-config"]);
            }
            if req.prompt_suggestions && live.is_some() {
                add(&["--prompt-suggestions", "true"]); // ENCAIXE paridade-b (T3 #28047)
            }
        }
        Provider::Codex => {
            let sandbox = match access {
                Access::ReadOnly => "read-only",
                Access::EditFiles | Access::Approve => "workspace-write",
                Access::Full => "danger-full-access",
            };
            add(&["exec"]);
            if req.resume.is_some() {
                // `exec resume` não aceita --sandbox nem -C: o sandbox vai por -c e a pasta é a do processo.
                add(&["resume", "--json", "--skip-git-repo-check", "-c", &format!("sandbox_mode=\"{sandbox}\"")]);
            } else {
                add(&["--json", "--sandbox", sandbox, "--skip-git-repo-check"]);
            }
            if let Some(model) = &req.model {
                add(&["--model", model]);
            }
            if let Some(effort) = effort {
                add(&["-c", &format!("model_reasoning_effort=\"{effort}\"")]);
            }
            if req.isolated {
                add(&["--ignore-user-config", "--ignore-rules"]);
            }
            for image in &req.images {
                // `--image=…` numa palavra só: `-i` aceita vários valores e engoliria o `-` do stdin.
                add(&[&format!("--image={}", image.display())]);
            }
            if let Some(id) = &req.resume {
                add(&[id]);
            }
            add(&["-"]); // "-" = ler o pedido do stdin
        }
        Provider::OpenCode => {
            add(&["run", "--format", "json"]);
            // o agente `plan` do OpenCode é ao mesmo tempo o modo Planejar e o somente leitura
            match access {
                Access::ReadOnly => add(&["--agent", "plan"]),
                // O OpenCode não tem flag mais larga que --auto.
                Access::EditFiles | Access::Approve | Access::Full => add(&["--auto"]),
            }
            if let Some(model) = &req.model {
                add(&["--model", model]);
            }
            if let Some(id) = &req.resume {
                add(&["--session", id]);
            }
            if req.isolated {
                add(&["--standalone"]);
            }
        }
        Provider::Grok => {
            // O pedido vai em `-p`: o headless do Grok não lê o stdin como o Codex. O formato é uma linha JSON
            // por evento (`streaming-json`), no mesmo papel do `--json` do Codex e do `--format json` do OpenCode.
            args.extend(os(&["-p"]));
            args.push(OsString::from(req.effective_prompt()));
            // Sem a checagem de atualização: ela segura o turno e, nesta máquina, pode abrir o PowerShell.
            args.extend(os(&["--no-auto-update", "--output-format", "streaming-json", "--cwd"]));
            args.push(req.cwd.clone().into_os_string());
            let model = req.model.as_deref().map(str::trim).filter(|m| !m.is_empty()).unwrap_or("grok-4.7");
            args.extend(os(&["-m", model]));
            if let Some(effort) = effort {
                args.extend(os(&["--effort", effort]));
            }
            let mode = match (req.plan, access) {
                (true, _) => "plan",
                (false, Access::ReadOnly) => "dontAsk",
                (false, Access::EditFiles) => "acceptEdits",
                (false, Access::Approve) => "default",
                (false, Access::Full) => "bypassPermissions",
            };
            args.extend(os(&["--permission-mode", mode]));
            // Sem teto o CLI segue em outro turno depois da resposta e não manda `end` (visto em 19/11 com "ok").
            args.extend(os(&["--max-turns", "24"]));
            if let Some(id) = &req.resume {
                args.extend(os(&["--resume", id]));
            }
        }
        Provider::Hermes => {
            add(&["chat", "--query-file", "-", "--format", "stream-json"]);
            args.push("--in".into());
            args.push(req.cwd.clone().into_os_string());
            let toolsets = match access {
                Access::ReadOnly => "web,vision,skills,todo,clarify,session_search",
                Access::EditFiles | Access::Approve => "file,web,vision,skills,todo,clarify,session_search",
                Access::Full => "file,web,vision,skills,todo,clarify,session_search,terminal,code_execution",
            };
            args.extend(os(&["-t", toolsets]));
            if let Some(provider) = &req.model_provider {
                args.extend(os(&["--provider", provider]));
            }
            if let Some(model) = &req.model {
                args.extend(os(&["-m", model]));
            }
            if let Some(effort) = effort {
                args.extend(os(&["--reasoning", effort]));
            }
            if let Some(id) = &req.resume {
                args.extend(os(&["--resume", id]));
            }
            if req.isolated {
                args.extend(os(&["--safe-mode"]));
            }
        }
    }
    args
}

fn build_env(req: &Request) -> Vec<(String, String)> {
    let mut env = vec![("NO_COLOR".to_string(), "1".to_string())];
    if req.provider == Provider::Hermes {
        // O Hermes é Python: sem isso o stdin e o stdout podem sair na página de código do Windows.
        env.push(("PYTHONUTF8".into(), "1".into()));
        env.push(("PYTHONIOENCODING".into(), "utf-8".into()));
    }
    if req.provider == Provider::ClaudeCode {
        env.push((CLAUDE_QUIET_ENV.0.into(), CLAUDE_QUIET_ENV.1.into()));
    }
    env.extend(req.extra_env.iter().cloned());
    env
}

fn live_provider(req: &Request) -> Option<Provider> {
    match req.provider {
        Provider::ClaudeCode if req.interactive => Some(req.provider),
        Provider::Codex if req.interactive && !req.isolated => Some(req.provider),
        _ => None,
    }
}

struct Plan {
    label: &'static str,
    exe: PathBuf,
    args: Vec<OsString>,
    env: Vec<(String, String)>,
    cwd: PathBuf,
    stdin: Vec<u8>,
    parse: fn(&str) -> Vec<Event>,
    live: Option<(Provider, Request)>,
    verification: Option<crate::verify::Checks>,
    telemetry: bool,
    /// Texto em blocos inteiros (Codex, OpenCode): o motor separa um bloco do outro com `\n\n`.
    blocks: bool,
    /// Pastas temporárias criadas para a sessão, apagadas no fim.
    cleanup: Vec<PathBuf>,
}

/// Os MCP do usuário entram em todo turno do Claude, também nas contas extras: com `CLAUDE_CONFIG_DIR`, o Claude lê o
/// `.claude.json` da outra pasta e perderia os servidores do `~/.claude.json`. O que a conta não carregaria sozinha vai
/// num `--mcp-config` (`mcp::arquivo_do_turno`). Modo enxuto e sessão isolada continuam sem MCP do usuário.
fn user_mcp_config(req: &Request, origens: &crate::mcp::Origens) -> Option<PathBuf> {
    if req.provider != Provider::ClaudeCode || req.isolated || req.lean {
        return None;
    }
    let conta = req.extra_env.iter().find(|(k, v)| k == "CLAUDE_CONFIG_DIR" && !v.trim().is_empty()).map(|(_, v)| PathBuf::from(v.trim()));
    crate::mcp::arquivo_do_turno(origens, &req.cwd, conta.as_deref())
}

fn plan_for(req: &Request) -> Res<Plan> {
    if req.prompt.trim().is_empty() {
        return Err("O pedido está vazio.".into());
    }
    if !req.exe.is_file() {
        return Err(format!("{} não encontrado em {}.", req.provider.label(), req.exe.display()).into());
    }
    if !req.cwd.is_dir() {
        return Err(format!("A pasta de trabalho não existe: {}.", req.cwd.display()).into());
    }
    if req.provider == Provider::Hermes && req.isolated && (req.model.is_none() || req.model_provider.is_none()) {
        return Err("O Hermes isolado não lê o perfil do usuário: informe model e model_provider (ex.: gpt-6-luna e openai-codex).".into());
    }
    let live_provider = live_provider(req);
    if req.effective_access() == Access::Approve && live_provider.is_none() {
        return Err("Aprovações exigem Claude Code ou Codex com canal interativo.".into());
    }
    let mut env = build_env(req);
    let mut cleanup = Vec::new();
    if req.isolated && req.provider == Provider::OpenCode {
        // As instruções globais do OpenCode ficam na pasta de configuração; uma pasta vazia as desliga e mantém o login
        // (que fica na pasta de dados).
        let vazia = unique_temp_dir("opencode-config");
        std::fs::create_dir_all(&vazia).map_err(|e| format!("Pasta temporária indisponível: {e}"))?;
        env.push(("XDG_CONFIG_HOME".into(), vazia.to_string_lossy().into_owned()));
        cleanup.push(vazia);
    }
    let mut args = build_args(req);
    if let Some(path) = user_mcp_config(req, &crate::mcp::Origens::do_sistema()) {
        // Por último: `--mcp-config` aceita vários valores e engoliria o que viesse depois.
        args.push(OsString::from("--mcp-config"));
        args.push(path.into_os_string());
    }
    let (parse, blocks): (fn(&str) -> Vec<Event>, bool) = match req.provider {
        Provider::ClaudeCode => (parse_claude_line, false),
        Provider::Codex => (parse_codex_line, live_provider.is_none()),
        Provider::OpenCode => (parse_opencode_line, true),
        Provider::Hermes => (parse_hermes_line, false),
        Provider::Grok => (parse_grok_line, false),
    };
    Ok(Plan {
        label: req.provider.label(),
        exe: req.exe.clone(),
        args,
        env,
        cwd: req.cwd.clone(),
        stdin: if live_provider.is_some() || req.provider == Provider::Grok {
            Vec::new()
        } else {
            req.effective_prompt().into_bytes()
        },
        live: live_provider.map(|provider| (provider, req.clone())),
        verification: req.verification.clone(),
        telemetry: req.telemetry,
        parse,
        blocks,
        cleanup,
    })
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("rizoma-{tag}-{}-{nanos}", std::process::id()))
}

// ---------------------------------------------------------------------------------------------------------------------
// Processo, leitura e cancelamento
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Default)]
struct Control {
    cancelled: AtomicBool,
    /// O pid fica aqui só enquanto o processo vive, para o cancelamento nunca atingir um pid reaproveitado.
    pid: Mutex<Option<u32>>,
}

impl Control {
    fn cancel(&self) {
        if self.cancelled.swap(true, Ordering::AcqRel) { return; }
        self.matar();
    }

    /// Mata a árvore do processo. O pid sai do lock antes do `kill_tree` (que pode levar segundos): o lock nunca fica
    /// preso durante o encerramento.
    fn matar(&self) {
        let pid = *self.pid.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pid) = pid {
            kill_tree(pid);
        }
    }
}

/// Mata o processo e os filhos dele (os CLIs rodam comandos e servidores MCP como filhos).
///
/// No Windows, o `taskkill /T` leva alguns segundos com a máquina carregada. O prazo é de 4 s: passado ele, o
/// `taskkill` é encerrado e o processo é terminado direto pelo sistema, para o cancelamento nunca ficar preso.
pub(crate) fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut kill = Command::new("taskkill");
        kill.args(["/PID", &pid.to_string(), "/T", "/F"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if let Ok(mut taskkill) = hidden(&mut kill).spawn() {
            let limite = Clock::now() + Duration::from_secs(4);
            loop {
                match taskkill.try_wait() {
                    Ok(Some(_)) => return,
                    Ok(None) if Clock::now() < limite => thread::sleep(Duration::from_millis(20)),
                    _ => break,
                }
            }
            let _ = taskkill.kill();
            let _ = taskkill.wait();
        }
        terminar_processo(pid);
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
    }
}

/// Termina um processo pelo pid, sem tocar nos filhos (o último recurso do `kill_tree`).
#[cfg(windows)]
fn terminar_processo(pid: u32) {
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn TerminateProcess(process: *mut core::ffi::c_void, code: u32) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const PROCESS_TERMINATE: u32 = 0x0001;
    // SAFETY: chamadas diretas da API do Windows com um pid numérico; o handle aberto é sempre fechado.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !handle.is_null() {
            TerminateProcess(handle, 1);
            CloseHandle(handle);
        }
    }
}

/// Entre o processo e o canal: tira o `Started` repetido, separa blocos de texto, completa o resumo do `Done` e garante
/// um só `Done`.
struct Stream {
    tx: Sender<Event>,
    wake: Box<dyn Fn() + Send>,
    blocks: bool,
    started: bool,
    done: bool,
    any_text: bool,
    last_text: String,
    started_at: Option<Clock>,
}

impl Stream {
    fn new(tx: Sender<Event>, wake: Box<dyn Fn() + Send>, blocks: bool) -> Self {
        Self { tx, wake, blocks, started: false, done: false, any_text: false, last_text: String::new(), started_at: None }
    }

    /// Falso quando ninguém mais lê o canal.
    fn push(&mut self, event: Event) -> bool {
        let event = match event {
            Event::Started { .. } if self.started => return true,
            Event::Started { .. } => {
                self.started = true;
                event
            }
            Event::Text(text) => {
                if text.is_empty() {
                    return true;
                }
                if !text.trim().is_empty()
                    && let Some(started_at) = self.started_at.take()
                {
                    let _ = self.tx.send(Event::FirstText(started_at.elapsed().as_millis() as u64));
                }
                if self.blocks {
                    let separado = if self.any_text { format!("\n\n{text}") } else { text.clone() };
                    self.last_text = text;
                    self.any_text = true;
                    Event::Text(separado)
                } else {
                    self.any_text = true;
                    self.last_text.push_str(&text);
                    Event::Text(text)
                }
            }
            Event::Done { .. } if self.done => return true,
            Event::Done { ok, summary } => {
                self.done = true;
                let summary = if summary.trim().is_empty() { self.last_text.trim().to_string() } else { summary };
                Event::Done { ok, summary }
            }
            other => other,
        };
        let entregue = self.tx.send(event).is_ok();
        (self.wake)();
        entregue
    }
}

/// Abre o processo. No modo ao vivo devolve o canal de quadros JSON do stdin; no modo de uma rodada escreve o pedido
/// e fecha o stdin.
fn launch(plan: &Plan) -> Res<(Child, Option<Sender<Value>>)> {
    let mut command = Command::new(&plan.exe);
    command
        .args(&plan.args)
        .current_dir(&plan.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in &plan.env {
        command.env(key, value);
    }
    hidden(&mut command);
    let mut child = command.spawn().map_err(|e| format!("Não foi possível iniciar {}: {e}", plan.label))?;
    // Se quem abriu o CLI morrer, o Windows encerra o CLI e os filhos dele (Job Object com KILL_ON_JOB_CLOSE).
    job::adotar(&child);
    // O pedido entra por uma thread: um pedido grande não pode travar enquanto o processo ainda não lê o stdin.
    let mut stdin = std::io::BufWriter::new(child.stdin.take().expect("stdin configurado"));
    if plan.live.is_some() {
        let (input, frames) = mpsc::channel::<Value>();
        thread::spawn(move || {
            for frame in frames {
                if serde_json::to_writer(&mut stdin, &frame).is_err()
                    || stdin.write_all(b"\n").and_then(|_| stdin.flush()).is_err() { break; }
            }
        });
        Ok((child, Some(input)))
    } else {
        let pedido = plan.stdin.clone();
        thread::spawn(move || { let _ = stdin.write_all(&pedido); });
        Ok((child, None))
    }
}

/// Um Claude Code já aberto e inicializado, à espera da primeira mensagem da conversa. Abrir o processo antes do
/// envio tira o arranque do caminho: medido em 18/11/2026 com Sonnet 5.5, a mediana do primeiro texto caiu de ~3,9 s
/// para ~3,2 s depois do envio. O processo parado não chama o modelo. Ao sair do escopo sem uso, ele é encerrado.
pub struct Warm {
    key: String,
    child: Option<Child>,
    input: Sender<Value>,
    born: Clock,
}

impl Warm {
    pub fn age_secs(&self) -> f64 { self.born.elapsed().as_secs_f64() }

    /// O processo serve para este pedido: mesmos argumentos, ambiente e pasta, e ainda vivo.
    pub fn fits(&mut self, req: &Request) -> bool {
        let alive = self.child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        alive && warm_probe(req).and_then(|r| plan_for(&r).ok()).is_some_and(|plan| warm_key(&plan) == self.key)
    }
}

impl Drop for Warm {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            kill_tree(child.id());
            let _ = child.wait();
        }
    }
}

fn warm_key(plan: &Plan) -> String {
    format!("{:?}|{:?}|{:?}|{}", plan.exe, plan.args, plan.env, plan.cwd.display())
}

/// O pedido de teste do pré-aquecimento: o texto não importa (vai depois); só Claude no modo ao vivo.
fn warm_probe(req: &Request) -> Option<Request> {
    if req.provider != Provider::ClaudeCode || !req.interactive {
        return None;
    }
    let mut probe = req.clone();
    probe.prompt = ".".into();
    probe.images.clear();
    Some(probe)
}

/// Abre e inicializa o Claude antes do envio.
pub fn prewarm(req: &Request) -> Res<Warm> {
    let probe = warm_probe(req).ok_or("Só o Claude Code no modo ao vivo é pré-aquecido.")?;
    let plan = plan_for(&probe)?;
    let (child, input) = launch(&plan)?;
    let input = input.ok_or("Canal ao vivo indisponível.")?;
    let _ = input.send(live::initialize_frame());
    Ok(Warm { key: warm_key(&plan), child: Some(child), input, born: Clock::now() })
}

/// Começa a sessão usando o processo pré-aquecido quando ele serve; senão abre outro (e o pré-aquecido é encerrado).
pub fn spawn_warm(req: Request, warm: Option<Warm>, wake: impl Fn() + Send + 'static) -> Res<Session> {
    let plan = plan_for(&req)?;
    let reuse = warm.and_then(|mut warm| {
        if !warm.fits(&req) {
            return None;
        }
        let child = warm.child.take()?;
        Some((child, warm.input.clone()))
    });
    spawn_from(plan, reuse, wake)
}

fn spawn_plan(plan: Plan, wake: impl Fn() + Send + 'static) -> Res<Session> {
    spawn_from(plan, None, wake)
}

fn spawn_from(plan: Plan, warm: Option<(Child, Sender<Value>)>, wake: impl Fn() + Send + 'static) -> Res<Session> {
    let started_at = Clock::now();
    let prewarmed = warm.is_some();
    let (mut child, input) = match warm {
        Some((child, input)) => (child, Some(input)),
        None => launch(&plan)?,
    };

    let control = Arc::new(Control::default());
    *control.pid.lock().unwrap_or_else(|e| e.into_inner()) = Some(child.id());
    let (tx, rx) = mpsc::channel();

    // ENCAIXE paridade-b (T3 #28047): com a sugestão ligada, o turno concluído segue lendo até o processo sair.
    let espera_sugestao = crate::t3::paridade_b::sugestao_pedido::espera_no_plano(plan.live.as_ref().map(|(p, r)| (*p, r)));
    let driver = match (plan.live, input) {
        (Some((provider, req)), Some(input)) => {
            let mut driver = live::Driver::new(req);
            driver.initialized = prewarmed;
            Some((Arc::new(live::Live::new(provider, input)), driver))
        }
        _ => None,
    };
    let live = driver.as_ref().map(|(live, _)| Arc::clone(live));
    let stderr_tail = Arc::new(Mutex::new(String::new()));
    let stderr_thread = child.stderr.take().map(|stderr| {
        let tail = Arc::clone(&stderr_tail);
        thread::spawn(move || drain_stderr(stderr, &tail))
    });

    let stdout = child.stdout.take();
    let thread_control = Arc::clone(&control);
    thread::spawn(move || {
        let mut stream = Stream::new(tx, Box::new(wake), plan.blocks);
        if plan.telemetry { stream.started_at = Some(started_at); }
        let mut driver = driver;
        if let Some((live, driver)) = &driver
            && let Err(summary) = driver.start(live)
        {
            stream.push(Event::Done { ok: false, summary });
            live.close();
        }
        let mut terminal = None;
        let vigia = Arc::new(AtomicBool::new(false));
        if let Some(stdout) = stdout {
            read_lines(stdout, |line| {
                let events = match &mut driver {
                    Some((live, driver)) => driver.line(live, line),
                    None => (plan.parse)(line),
                };
                for event in events {
                    if terminal.is_some() {
                        if let Event::PromptSuggestion(_) = event { stream.push(event); return false; }
                        continue;
                    }
                    if espera_sugestao && matches!(event, Event::Done { ok: true, .. }) && !thread_control.cancelled.load(Ordering::Acquire) {
                        terminal = Some(event);
                        if let Some((live, _)) = &driver { live.close(); }
                        crate::t3::paridade_b::sugestao_pedido::vigiar(child.id(), Arc::clone(&vigia));
                        continue;
                    }
                    let fim = matches!(event, Event::Done { .. });
                    // O `Done` só sai depois que o processo foi recolhido (abaixo): quem recebe o fim do turno já pode
                    // contar com o processo encerrado. O Grok e os outros headless mandam `end` e às vezes não saem.
                    if fim {
                        terminal = Some(event);
                        return false;
                    }
                    if !stream.push(event) {
                        thread_control.cancel();
                        return false;
                    }
                }
                true
            });
        }
        vigia.store(true, Ordering::Release);
        if let Some((live, _)) = &driver { live.close(); }
        if let Some(terminal) = terminal {
            if driver.is_none() {
                kill_tree(child.id());
            }
            // Já temos o resultado autoritativo. Fechar o processo libera o canal antes da verificação.
            recolher(&mut child, Duration::from_secs(5));
            *thread_control.pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
            let terminal = verify_terminal(terminal, plan.verification.as_ref(), &plan.cwd, &thread_control, &mut stream);
            // Parar interrompe o turno no provedor, que fecha com o próprio resultado: para a pessoa, é "cancelado".
            let terminal = if thread_control.cancelled.load(Ordering::Acquire) && matches!(terminal, Event::Done { .. }) {
                Event::Done { ok: false, summary: CANCELLED.into() }
            } else {
                terminal
            };
            stream.push(terminal);
        }
        finish(&mut child, &thread_control, &mut stream, plan.label, stderr_thread, &stderr_tail,
            plan.verification.as_ref().map(|checks| (checks, plan.cwd.as_path())), driver.is_some());
        for dir in &plan.cleanup {
            let _ = std::fs::remove_dir_all(dir);
        }
    });
    Ok(Session { events: rx, control, live, remote: None })
}

/// Espera o processo sair por até `graca`; passado o prazo, encerra a árvore. Um CLI que já mandou o resultado mas não
/// sai (servidor MCP filho segurando o canal, por exemplo) não pode deixar o turno preso sem o `Done`.
fn recolher(child: &mut Child, graca: Duration) {
    let limite = Clock::now() + graca;
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => return,
            Ok(None) if Clock::now() >= limite => break,
            Ok(None) => thread::sleep(Duration::from_millis(25)),
        }
    }
    kill_tree(child.id());
    let _ = child.wait();
}

/// Espera o processo sair; passado o prazo, encerra a árvore. O turno nunca fica preso em `wait()`.
fn esperar_saida(child: &mut Child, prazo: Duration) -> std::io::Result<std::process::ExitStatus> {
    let limite = Clock::now() + prazo;
    loop {
        match child.try_wait()? {
            Some(status) => return Ok(status),
            None if Clock::now() >= limite => {
                kill_tree(child.id());
                return child.wait();
            }
            None => thread::sleep(Duration::from_millis(25)),
        }
    }
}

/// Junta a thread, mas só espera até o prazo. Falso quando ela continua presa (a thread fica para trás).
fn join_com_prazo(handle: thread::JoinHandle<()>, prazo: Duration) -> bool {
    let limite = Clock::now() + prazo;
    while !handle.is_finished() {
        if Clock::now() >= limite {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let _ = handle.join();
    true
}

fn verify_terminal(terminal: Event, checks: Option<&crate::verify::Checks>, cwd: &Path, control: &Control, stream: &mut Stream) -> Event {
    if let Some(checks) = checks {
        if control.cancelled.load(Ordering::Acquire) {
            return Event::Done { ok: false, summary: CANCELLED.into() };
        }
        let answer = match &terminal {
            Event::Done { ok: true, summary } if !summary.trim().is_empty() => Some(summary.clone()),
            Event::Done { ok: true, .. } => Some(stream.last_text.clone()),
            _ => None,
        };
        if answer.is_some() { stream.push(Event::Verifying); }
        let (result, diff) = crate::verify::run(checks, cwd, answer.as_deref(), || control.cancelled.load(Ordering::Acquire));
        if let Some(diff) = diff { stream.push(Event::TurnDiff(diff)); }
        if answer.is_some() {
            let ok = !result.failed();
            stream.push(Event::Verified(result));
            if control.cancelled.load(Ordering::Acquire) {
                return Event::Done { ok: false, summary: CANCELLED.into() };
            }
            if !ok {
                return Event::Done { ok: false, summary: "A verificação do turno falhou.".into() };
            }
        }
    }
    terminal
}

/// O maior tamanho de uma linha do processo. O que passa disso (resultado de ferramenta com base64, barra de progresso
/// sem quebra) é cortado e o resto da linha é descartado, sem juntar tudo na memória.
const LINHA_MAX: usize = 8 * 1024 * 1024;

/// Lê linha a linha, tolerando bytes que não são UTF-8 (`lines()` pararia no primeiro).
fn read_lines(source: impl Read, mut on_line: impl FnMut(&str) -> bool) {
    let mut reader = BufReader::new(source);
    let mut raw = Vec::new();
    let mut descartando = false;
    loop {
        raw.clear();
        match (&mut reader).take(LINHA_MAX as u64).read_until(b'\n', &mut raw) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let completa = raw.last() == Some(&b'\n');
                if descartando {
                    descartando = !completa;
                    continue;
                }
                descartando = !completa && raw.len() >= LINHA_MAX;
                let line = String::from_utf8_lossy(&raw);
                let line = line.trim_end_matches(['\r', '\n']);
                if !line.is_empty() && !on_line(line) {
                    return;
                }
            }
        }
    }
}

fn drain_stderr(stderr: impl Read, tail: &Mutex<String>) {
    read_lines(stderr, |line| {
        // o Hermes avisa de variáveis de ambiente ausentes em toda execução; isso não é erro da sessão
        if !line.starts_with("Config ref") {
            let mut tail = tail.lock().unwrap_or_else(|e| e.into_inner());
            tail.push_str(line);
            tail.push('\n');
            if tail.len() > 4000 {
                let cut = tail.len() - 3000;
                let boundary = (cut..tail.len()).find(|i| tail.is_char_boundary(*i)).unwrap_or(cut);
                tail.drain(..boundary);
            }
        }
        true
    });
}

/// O stdout fechou: recolhe o processo e fecha a sequência com um `Done`.
fn finish(
    child: &mut Child,
    control: &Control,
    stream: &mut Stream,
    label: &str,
    stderr_thread: Option<thread::JoinHandle<()>>,
    stderr_tail: &Mutex<String>,
    verification: Option<(&crate::verify::Checks, &Path)>,
    requires_terminal: bool,
) {
    let status = esperar_saida(child, Duration::from_secs(5));
    *control.pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if let Some(handle) = stderr_thread {
        // Um neto (servidor MCP, `npm run dev`) pode ter herdado o pipe: sem EOF, o `join` nunca voltaria.
        join_com_prazo(handle, Duration::from_secs(2));
    }
    if stream.done {
        return;
    }
    if control.cancelled.load(Ordering::SeqCst) {
        stream.push(Event::Done { ok: false, summary: CANCELLED.into() });
        return;
    }
    match status {
        Ok(status) if status.success() && requires_terminal => {
            stream.push(Event::Done { ok: false, summary: format!("{label} fechou o canal antes de confirmar o turno.") });
        }
        Ok(status) if status.success() => {
            let terminal = Event::Done { ok: true, summary: String::new() };
            let terminal = if let Some((checks, cwd)) = verification {
                verify_terminal(terminal, Some(checks), cwd, control, stream)
            } else { terminal };
            stream.push(terminal);
        }
        other => {
            let tail = stderr_tail.lock().unwrap_or_else(|e| e.into_inner()).trim().to_string();
            let motivo = match other {
                Ok(status) => format!("{label} terminou com {status}."),
                Err(error) => format!("Não foi possível acompanhar {label}: {error}"),
            };
            let message = if tail.is_empty() { motivo } else { format!("{motivo} {tail}") };
            stream.push(Event::Error(message.clone()));
            stream.push(Event::Done { ok: false, summary: message });
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Parsers
// ---------------------------------------------------------------------------------------------------------------------

fn str_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

fn num_of(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// Uma linha só, sem espaços repetidos, cortada em `max` caracteres.
fn shorten(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let mut cut: String = flat.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

fn eh_comando(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("bash") || n.contains("shell") || n.contains("powershell") || n.contains("command") || n.contains("comando") || n == "exec"
}

/// O markdown do plano vem inteiro: `tool_detail` corta em 200 caracteres e não lê a chave `plan`.
fn plano_do_input(name: &str, input: &Value) -> String {
    if !crate::t3::atividade_blocos::eh_plano(name) {
        return String::new();
    }
    str_of(input, "plan").or_else(|| str_of(input, "markdown")).unwrap_or("").to_string()
}

fn saida_agregada(item: &Value) -> String {
    str_of(item, "aggregated_output")
        .or_else(|| str_of(item, "aggregatedOutput"))
        .or_else(|| str_of(item, "output"))
        .unwrap_or("")
        .to_string()
}

/// O que mostrar de uma chamada de ferramenta: o comando, o arquivo, o padrão ou o endereço, o que existir.
fn tool_detail(input: &Value) -> String {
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

fn path_of(input: &Value) -> Option<String> {
    ["file_path", "filePath", "notebook_path", "path"]
        .iter()
        .find_map(|key| input.get(*key).and_then(Value::as_str))
        .map(str::to_string)
}

fn parse_json(line: &str) -> Option<Value> {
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
fn clean_command(raw: &str) -> String {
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

fn grok_escreve(v: &Value) -> bool {
    matches!(str_of(v, "kind"), Some("edit" | "write" | "delete" | "move"))
        || matches!(str_of(v, "toolName"), Some("search_replace" | "write" | "delete_file" | "apply_patch"))
}

fn grok_path(v: &Value) -> Option<String> {
    v.get("locations")
        .and_then(Value::as_array)
        .and_then(|items| items.iter().find_map(|item| str_of(item, "path").map(str::to_string)))
        .or_else(|| v.get("rawInput").and_then(path_of))
}

// ---------------------------------------------------------------------------------------------------------------------
// git diff
// ---------------------------------------------------------------------------------------------------------------------

const DIFF_LIMIT: usize = 1_500_000;
const UNTRACKED_LIMIT: usize = 200;

fn git(cwd: &Path, args: &[&str]) -> Option<(i32, String)> {
    // A porta única de git do núcleo (`gitops`): `core.quotepath=false`, sem prompt de credencial e com prazo.
    let args = [&crate::gitops::DIFF_SEM_REGRAVAR[..], args].concat();
    let (codigo, saida, _) = crate::gitops::executar_bruto("git", cwd, &args, None, Duration::from_secs(60)).ok()?;
    Some((codigo, saida))
}

/// `git diff` do que mudou (contra o último commit) mais os arquivos novos, ainda sem `git add`. `None` se a pasta não for
/// um repositório git ou o git não existir; texto vazio se não houver mudança.
pub fn git_diff(cwd: &Path) -> Option<String> {
    let (code, inside) = git(cwd, &["rev-parse", "--is-inside-work-tree"])?;
    if code != 0 || inside.trim() != "true" {
        return None;
    }
    let mut out = match git(cwd, &["diff", "HEAD", "--no-color", "--no-ext-diff"]) {
        Some((0, text)) => text,
        // repositório sem nenhum commit: não existe HEAD
        _ => {
            let staged = git(cwd, &["diff", "--cached", "--no-color", "--no-ext-diff"]).map(|(_, t)| t).unwrap_or_default();
            let working = git(cwd, &["diff", "--no-color", "--no-ext-diff"]).map(|(_, t)| t).unwrap_or_default();
            staged + &working
        }
    };
    if let Some((0, list)) = git(cwd, &["ls-files", "--others", "--exclude-standard", "-z"]) {
        for path in list.split('\0').filter(|p| !p.is_empty()).take(UNTRACKED_LIMIT) {
            if out.len() > DIFF_LIMIT {
                break;
            }
            // `--no-index` sai com 1 quando há diferença, que aqui é sempre
            if let Some((_, text)) = git(cwd, &["diff", "--no-index", "--no-color", "--", "/dev/null", path]) {
                out.push_str(&text);
            }
        }
    }
    Some(limit_diff(out))
}

pub(crate) fn limit_diff(mut diff: String) -> String {
    if diff.len() > DIFF_LIMIT {
        let cut = (0..=DIFF_LIMIT).rev().find(|i| diff.is_char_boundary(*i)).unwrap_or(0);
        diff.truncate(cut);
        diff.push_str("\n[diff cortado: passou do limite]\n");
    }
    diff
}

// ---------------------------------------------------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::{Duration, Instant};

    // Linhas reais capturadas em 18/11/2026 de Claude Code 2.1.283, Codex 0.169.0-alpha, OpenCode 2.1.1 e Hermes 0.22.4,
    // numa pasta temporária vazia. Só foram trocados o caminho da pasta (`C:\proj`) e cortados campos que não entram aqui
    // (lista de ferramentas, assinatura do pensamento). As marcadas "derivada" seguem o formato real, com o campo alterado.

    const CLAUDE_INIT: &str = r##"{"type":"system","subtype":"init","cwd":"C:\\proj","session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","tools":["Bash","Edit","Read","Write"],"model":"claude-opus-5-5","permissionMode":"plan","claude_code_version":"2.1.283","uuid":"676aa8d9-7e2e-4a47-b4a1-b876f7cb6f62"}"##;
    const CLAUDE_TEXTO: &str = r##"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"ok"}},"session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","parent_tool_use_id":null,"uuid":"9090e7a0-3792-4780-ac83-f6e7457c42ba"}"##;
    const CLAUDE_PENSAMENTO: &str = r##"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"","estimated_tokens":50}},"session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","parent_tool_use_id":null,"uuid":"613a8017-38ed-4240-94d9-dc29824907fc","thinking_display":"updates"}"##;
    const CLAUDE_LIMITE: &str = r##"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"seven_day","isUsingOverage":false},"uuid":"6ed0675e-8b43-4a40-98a1-ab7ed33aad44","session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8"}"##;
    const CLAUDE_STATUS: &str = r##"{"type":"system","subtype":"status","status":"requesting","session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","uuid":"b9a199a6-90d3-46a1-8928-ffe6cb0ddc2c"}"##;
    const CLAUDE_MENSAGEM_REPETIDA: &str = r##"{"type":"assistant","message":{"model":"claude-opus-5-5","id":"msg_011Ch9eJvCgAtNS9MpspHAxp","type":"message","role":"assistant","content":[{"type":"text","text":"ok"}],"stop_reason":null,"usage":{"input_tokens":2,"cache_creation_input_tokens":28961,"cache_read_input_tokens":15432,"output_tokens":8}},"parent_tool_use_id":null,"session_id":"2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8","uuid":"29f13a94-0b37-4437-8664-e7887bd1ed5c"}"##;
    const CLAUDE_FERRAMENTA: &str = r##"{"type":"assistant","message":{"model":"claude-opus-5-5","id":"msg_011Ch9eUdcKNA7tGvVqfWBFy","type":"message","role":"assistant","content":[{"type":"tool_use","id":"toolu_012kqiVuZ2AGtFUyZqRGxhyv","name":"Write","input":{"file_path":"C:\\proj\\nota.txt","content":"olá mundo"},"caller":{"type":"direct"}}],"stop_reason":null,"usage":{"input_tokens":2,"cache_creation_input_tokens":29202,"cache_read_input_tokens":15557,"output_tokens":16}},"parent_tool_use_id":null,"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","uuid":"15801260-a5ba-4cb0-99c6-a604169f4d21"}"##;
    const CLAUDE_ARQUIVO_GRAVADO: &str = r##"{"type":"user","message":{"role":"user","content":[{"tool_use_id":"toolu_012kqiVuZ2AGtFUyZqRGxhyv","type":"tool_result","content":"File created successfully at: C:\\proj\\nota.txt (file state is current in your context — no need to Read it back)"}]},"parent_tool_use_id":null,"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","uuid":"70cf07dd-e86f-4ec9-a842-44b5446358cf","tool_use_result":{"type":"create","filePath":"C:\\proj\\nota.txt","content":"olá mundo","structuredPatch":[],"originalFile":null,"userModified":false}}"##;
    const CLAUDE_LEITURA: &str = r##"{"type":"user","message":{"role":"user","content":[{"tool_use_id":"toolu_01","type":"tool_result","content":"1\tolá"}]},"parent_tool_use_id":null,"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","uuid":"70cf07dd-e86f-4ec9-a842-44b5446358d0","tool_use_result":{"type":"text","file":{"filePath":"C:\\proj\\nota.txt","content":"olá","numLines":1}}}"##;
    const CLAUDE_RESULTADO: &str = r##"{"duration_api_ms":5308,"stop_reason":"end_turn","session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","total_cost_usd":0.25037719999999997,"usage":{"input_tokens":4,"cache_creation_input_tokens":29379,"cache_read_input_tokens":60316,"output_tokens":114,"output_tokens_details":{"thinking_tokens":0},"service_tier":"standard"},"permission_denials":[],"terminal_reason":"completed","is_error":false,"num_turns":2,"subtype":"success","result":"feito","type":"result","duration_ms":14739,"uuid":"90da2e09-4a1f-43b9-bb18-cd5a3207432d"}"##;
    // derivada do resultado real: is_error verdadeiro, subtype de erro e uma permissão negada
    const CLAUDE_RESULTADO_COM_ERRO: &str = r##"{"total_cost_usd":0.01,"usage":{"input_tokens":3,"cache_creation_input_tokens":0,"cache_read_input_tokens":10,"output_tokens":7},"permission_denials":[{"tool_name":"Write","tool_use_id":"toolu_01","tool_input":{"file_path":"C:\\proj\\nota.txt","content":"x"}}],"is_error":true,"subtype":"error_during_execution","result":"Falhou no meio","type":"result","session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d"}"##;
    // derivada da resposta real do CLI sem login: mensagem `assistant` com modelo sintético
    const CLAUDE_SINTETICA: &str = r##"{"type":"assistant","message":{"model":"<synthetic>","role":"assistant","content":[{"type":"text","text":"Not logged in · Please run /login"}]},"parent_tool_use_id":null,"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d"}"##;
    // derivada do `text_delta` real, com `parent_tool_use_id` de um subagente
    const CLAUDE_SUBAGENTE: &str = r##"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"texto do subagente"}},"session_id":"0745fce4-5f9f-428e-bd3e-f467f7fe532d","parent_tool_use_id":"toolu_01","uuid":"9090e7a0-3792-4780-ac83-f6e7457c42ba"}"##;

    const CODEX_INICIO: &str = r##"{"type":"thread.started","thread_id":"01a1ec99-6968-7e20-a8ba-747fde630243"}"##;
    const CODEX_TURNO: &str = r##"{"type":"turn.started"}"##;
    const CODEX_MENSAGEM: &str = r##"{"type":"item.completed","item":{"id":"item_0","type":"agent_message","text":"Vou criar `nota.txt`."}}"##;
    const CODEX_COMANDO: &str = r##"{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"\"C:\\\\Windows\\\\System32\\\\WindowsPowerShell\\\\v1.0\\\\powershell.exe\" -Command '$nota = Join-Path (Get-Location) '\"'nota.txt'\n[System.IO.File]::WriteAllText(\"'$nota, '\"'olá mundo')\"","aggregated_output":"","exit_code":null,"status":"in_progress"}}"##;
    const CODEX_COMANDO_FIM: &str = r##"{"type":"item.completed","item":{"id":"item_1","type":"command_execution","command":"x","aggregated_output":"","exit_code":0,"status":"completed"}}"##;
    const CODEX_FIM: &str = r##"{"type":"turn.completed","usage":{"input_tokens":47984,"cached_input_tokens":38784,"cache_write_input_tokens":0,"output_tokens":104,"reasoning_output_tokens":0}}"##;
    // derivadas: o formato documentado do SDK do Codex para edições (não apareceu nas capturas, o Codex escreveu por PowerShell)
    const CODEX_EDICAO: &str = r##"{"type":"item.completed","item":{"id":"item_3","type":"file_change","changes":[{"path":"C:\\proj\\src\\a.rs","kind":"update"},{"path":"C:\\proj\\novo.txt","kind":"add"}],"status":"completed"}}"##;
    const CODEX_FALHA: &str = r##"{"type":"turn.failed","error":{"message":"You've hit your usage limit."}}"##;
    const CODEX_ERRO: &str = r##"{"type":"error","message":"Reconnecting... 1/5"}"##;

    const OPENCODE_ETAPA: &str = r##"{"type":"step_start","timestamp":1794970873634,"sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","part":{"id":"prt_1ec99ef21001eVDy4cH1SsD3h3","sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","messageID":"msg_1ec99e53e001ybCQ3Qq8BfK44s","type":"step-start"}}"##;
    const OPENCODE_TEXTO: &str = r##"{"type":"text","timestamp":1794970896679,"sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","part":{"id":"prt_1ec9a3ea0001acfqMkCMEQZbTN_text-0","sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","messageID":"msg_1ec9a3ea0001acfqMkCMEQZbTN","type":"text","text":"feito","time":{"start":1794970893999,"end":1794970896679}}}"##;
    const OPENCODE_FERRAMENTA: &str = r##"{"type":"tool_use","timestamp":1794970893969,"sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","part":{"partID":"prt_1ec9a3d96001t9Qi8oYHMUrXe4","sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","messageID":"msg_1ec9a30ec001pCM6139BQ74bMl","type":"tool","id":"chatcmpl-tool-873e81aa0fc1d062","tool":"write","state":{"status":"completed","input":{"path":"C:\\proj\\nota.txt","content":"olá mundo"},"output":"Created file successfully: nota.txt","title":"write","time":{"start":1794970893718,"end":1794970893969}}}}"##;
    const OPENCODE_USO: &str = r##"{"type":"step_finish","timestamp":1794970893971,"sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","part":{"id":"prt_1ec9a3e93001bc33inhIDahRMv","sessionID":"ses_e13661c1cffeqYYNKo2V3QA3qC","messageID":"msg_1ec9a30ec001pCM6139BQ74bMl","type":"step-finish","reason":"tool-calls","cost":0,"tokens":{"input":4993,"output":45,"reasoning":160,"cache":{"read":17920,"write":0}}}}"##;
    const OPENCODE_ERRO: &str = r##"{"type":"error","timestamp":1794970812458,"sessionID":"ses_e1366fff4ffevRRsZvsqbC1CV1","error":{"type":"unknown","message":"Agent not found: \"zzz\""}}"##;

    const HERMES_INICIO: &str = r##"{"type": "system", "subtype": "init", "model": "", "session_id": "", "timestamp": 1794970900255}"##;
    const HERMES_FERRAMENTA: &str = r##"{"type": "tool_use", "name": "write_file", "tool_call_id": "call_6c0f153ca0894f499d851b88816040b6", "input": {"content": "olá mundo.", "path": "nota.txt"}, "timestamp": 1794970906752}"##;
    const HERMES_RESULTADO_FERRAMENTA: &str = r##"{"type": "tool_result", "name": "write_file", "tool_call_id": "call_6c0f153ca0894f499d851b88816040b6", "output": "{\"bytes_written\": 11, \"dirs_created\": true, \"verified\": true, \"resolved_path\": \"C:\\\\proj\\\\nota.txt\", \"files_modified\": [\"C:\\\\proj\\\\nota.txt\"]}", "duration_ms": 3463, "is_error": false, "timestamp": 1794970910216}"##;
    const HERMES_TEXTO: &str = r##"{"type": "text", "text": "\n\nfeito", "timestamp": 1794970916669}"##;
    const HERMES_FIM: &str = r##"{"type": "result", "session_id": "local-0197aa8f345c014f3d61a6203a76d0fd40f9003bbe4a48bc1324516171d1211c", "exit_code": 0, "text": "feito", "tokens": {"input": 27183, "output": 157, "total": 27340, "cache_read": 17664, "cache_write": 0}, "duration_ms": 16656, "timestamp": 1794970916912}"##;

    fn pedido(provider: Provider) -> Request {
        Request::new(provider, PathBuf::from("cli.exe"), "oi", PathBuf::from("C:\\proj"))
    }

    fn contem_sequencia(args: &[OsString], sequencia: &[&str]) -> bool {
        let texto: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        texto.windows(sequencia.len()).any(|janela| janela.iter().zip(sequencia).all(|(a, b)| a == b))
    }

    // ----- Claude Code

    #[test]
    fn claude_o_inicio_da_sessao_traz_o_id() {
        assert_eq!(parse_claude_line(CLAUDE_INIT), vec![Event::Started { session_id: "2d9e9898-3ca3-43fd-b2f5-30b62f26c5e8".into() }]);
    }

    #[test]
    fn claude_o_texto_vem_em_pedacos_pelo_streaming() {
        assert_eq!(parse_claude_line(CLAUDE_TEXTO), vec![Event::Text("ok".into())]);
    }

    #[test]
    fn claude_pensamento_limite_de_uso_e_status_nao_viram_evento() {
        for linha in [CLAUDE_PENSAMENTO, CLAUDE_LIMITE, CLAUDE_STATUS, "", "texto solto que não é JSON", "{quebrado"] {
            assert_eq!(parse_claude_line(linha), vec![], "{linha}");
        }
    }

    #[test]
    fn claude_a_mensagem_completa_nao_repete_o_texto_ja_transmitido() {
        // v0.0.7: a mensagem completa passou a trazer o contexto em uso (de propósito); o texto continua sem repetir.
        assert_eq!(
            parse_claude_line(CLAUDE_MENSAGEM_REPETIDA),
            vec![Event::Context { model: "claude-opus-5-5".into(), used: 2 + 28961 + 15432 }]
        );
    }

    #[test]
    fn claude_chamada_de_ferramenta_mostra_o_arquivo() {
        assert_eq!(
            parse_claude_line(CLAUDE_FERRAMENTA),
            vec![
                Event::Tool { name: "Write".into(), detail: "C:\\proj\\nota.txt".into(), output: String::new(), truncated: false },
                Event::Context { model: "claude-opus-5-5".into(), used: 2 + 29202 + 15557 },
            ]
        );
    }

    #[test]
    fn claude_arquivo_gravado_vira_mudanca_de_arquivo_e_leitura_nao() {
        assert_eq!(parse_claude_line(CLAUDE_ARQUIVO_GRAVADO), vec![Event::FileChange { path: "C:\\proj\\nota.txt".into() }]);
        assert_eq!(parse_claude_line(CLAUDE_LEITURA), vec![]);
    }

    #[test]
    fn claude_o_resultado_soma_o_cache_na_entrada_e_traz_o_custo() {
        assert_eq!(
            parse_claude_line(CLAUDE_RESULTADO),
            vec![
                Event::Usage { input_tokens: 4 + 29379 + 60316, output_tokens: 114, cost_usd: Some(0.25037719999999997), details: Some(TokenDetails {
                    uncached: Some(4), cache_read: Some(60316), cache_write: Some(29379), reasoning: Some(0),
                }) },
                Event::Done { ok: true, summary: "feito".into() },
            ]
        );
    }

    #[test]
    fn claude_resultado_com_erro_vira_erro_permissao_negada_e_fim_sem_sucesso() {
        let eventos = parse_claude_line(CLAUDE_RESULTADO_COM_ERRO);
        assert_eq!(eventos.len(), 4, "{eventos:?}");
        assert_eq!(eventos[0], Event::Usage { input_tokens: 13, output_tokens: 7, cost_usd: Some(0.01), details: Some(TokenDetails {
            uncached: Some(3), cache_read: Some(10), cache_write: Some(0), reasoning: None,
        }) });
        assert_eq!(eventos[1], Event::Tool { name: "Negado: Write".into(), detail: "C:\\proj\\nota.txt".into(), output: String::new(), truncated: false });
        assert_eq!(eventos[2], Event::Error("Falhou no meio".into()));
        assert_eq!(eventos[3], Event::Done { ok: false, summary: "Falhou no meio".into() });
    }

    #[test]
    fn claude_resposta_sintetica_do_cli_aparece_como_texto() {
        assert_eq!(parse_claude_line(CLAUDE_SINTETICA), vec![Event::Text("Not logged in · Please run /login".into())]);
    }

    #[test]
    fn claude_texto_de_subagente_nao_entra_na_resposta() {
        assert_eq!(parse_claude_line(CLAUDE_SUBAGENTE), vec![]);
    }

    // Recortes reais do Claude Code 2.1.283 (18/11/2026), com ids trocados.
    const CLAUDE_LIMITE_COM_USO: &str = r##"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1795500000,"rateLimitType":"seven_day","overageStatus":"rejected","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.1,"resetsAt":1795500000}}},"uuid":"u","session_id":"s"}"##;
    const CLAUDE_PENSANDO: &str = r##"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Vou ler o README."}},"session_id":"s","parent_tool_use_id":null}"##;
    const CLAUDE_TAREFAS: &str = r##"{"type":"assistant","message":{"model":"claude-sonnet-5-5","content":[{"type":"tool_use","id":"t1","name":"TodoWrite","input":{"todos":[{"content":"Ler o código","status":"completed","activeForm":"Lendo"},{"content":"Escrever o teste","status":"in_progress","activeForm":"Escrevendo"}]}}]},"parent_tool_use_id":null,"session_id":"s"}"##;
    const CLAUDE_RESULTADO_POR_MODELO: &str = r##"{"type":"result","subtype":"success","is_error":false,"result":"ok","total_cost_usd":0.018,"usage":{"input_tokens":2,"cache_creation_input_tokens":3667,"cache_read_input_tokens":28079,"output_tokens":4},"modelUsage":{"claude-sonnet-5-5":{"inputTokens":2,"outputTokens":4,"cacheReadInputTokens":28079,"cacheCreationInputTokens":3667,"costUSD":0.0175199,"contextWindow":200000,"maxOutputTokens":128000}},"session_id":"s"}"##;

    #[test]
    fn claude_limite_com_uso_vira_janela_em_percentual() {
        assert_eq!(
            parse_claude_line(CLAUDE_LIMITE_COM_USO),
            vec![Event::RateLimit { window: "seven_day".into(), pct: 10.0, resets_at: 1795500000 }]
        );
    }

    #[test]
    fn claude_pensamento_com_texto_vira_raciocinio() {
        assert_eq!(parse_claude_line(CLAUDE_PENSANDO), vec![Event::Thinking("Vou ler o README.".into())]);
    }

    #[test]
    fn claude_ask_user_question_vira_pergunta_para_a_pessoa() {
        let linha = r##"{"type":"assistant","message":{"model":"claude-sonnet-5-5","content":[{"type":"tool_use","id":"q1","name":"AskUserQuestion","input":{"questions":[{"question":"Qual banco?","header":"Banco","multiSelect":false,"options":[{"label":"SQLite","description":"local"},{"label":"Postgres","description":"servidor"}]}]}}]},"parent_tool_use_id":null,"session_id":"s"}"##;
        let eventos = parse_claude_line(linha);
        let Some(Event::Question(perguntas)) = eventos.iter().find(|e| matches!(e, Event::Question(_))) else { panic!("sem pergunta: {eventos:?}") };
        assert_eq!(perguntas.len(), 1);
        assert_eq!(perguntas[0].question, "Qual banco?");
        assert_eq!(perguntas[0].options.len(), 2);
    }

    #[test]
    fn claude_todowrite_vira_lista_de_tarefas() {
        let eventos = parse_claude_line(CLAUDE_TAREFAS);
        assert_eq!(
            eventos[1],
            Event::Todo(vec![
                TodoItem { text: "Ler o código".into(), status: "completed".into() },
                TodoItem { text: "Escrever o teste".into(), status: "in_progress".into() },
            ])
        );
    }

    #[test]
    fn claude_resultado_traz_uso_por_modelo_com_a_janela_de_contexto() {
        let eventos = parse_claude_line(CLAUDE_RESULTADO_POR_MODELO);
        let Some(Event::Models(list)) = eventos.iter().find(|e| matches!(e, Event::Models(_))) else { panic!("{eventos:?}") };
        assert_eq!(list[0].model, "claude-sonnet-5-5");
        assert_eq!(list[0].context_window, 200000);
        assert_eq!(list[0].input_tokens, 2 + 28079 + 3667);
        assert!(matches!(eventos.last(), Some(Event::Done { ok: true, .. })));
    }

    #[test]
    fn conta_do_claude_e_imagens_chegam_ao_processo() {
        let mut req = pedido(Provider::ClaudeCode);
        req.extra_env.push(("CLAUDE_CONFIG_DIR".into(), "C:/contas/sett".into()));
        req.images.push(PathBuf::from("C:/img/tela.png"));
        assert!(build_env(&req).contains(&("CLAUDE_CONFIG_DIR".to_string(), "C:/contas/sett".to_string())));
        assert!(req.effective_prompt().contains("C:/img/tela.png"), "no Claude o caminho vai no pedido");
        let mut codex = pedido(Provider::Codex);
        codex.images.push(PathBuf::from("C:/img/tela.png"));
        let args = build_args(&codex);
        assert!(args.iter().any(|a| a == "--image=C:/img/tela.png"));
        assert_eq!(args.last().map(|a| a.to_string_lossy().into_owned()), Some("-".into()), "o stdin continua no fim");
        assert!(!codex.effective_prompt().contains("tela.png"), "no Codex a imagem vai pela flag");
    }

    #[test]
    fn codex_raciocinio_e_lista_de_tarefas() {
        let r = r#"{"type":"item.completed","item":{"id":"i1","type":"reasoning","text":"Preciso ver o teste."}}"#;
        assert_eq!(parse_codex_line(r), vec![Event::Thinking("Preciso ver o teste.\n\n".into())]);
        let t = r#"{"type":"item.updated","item":{"id":"i2","type":"todo_list","items":[{"text":"Ler","completed":true},{"text":"Corrigir","completed":true}]}}"#;
        assert!(matches!(&parse_codex_line(t)[..], [Event::Todo(list)] if list.iter().all(|i| i.status == "completed")));
        let t = r#"{"type":"item.started","item":{"id":"i2","type":"todo_list","items":[{"text":"Ler","completed":true},{"text":"Corrigir","completed":false}]}}"#;
        assert_eq!(
            parse_codex_line(t),
            vec![Event::Todo(vec![TodoItem { text: "Ler".into(), status: "completed".into() }, TodoItem { text: "Corrigir".into(), status: "pending".into() }])]
        );
    }

    // ----- Codex

    #[test]
    fn codex_o_inicio_da_thread_traz_o_id() {
        assert_eq!(parse_codex_line(CODEX_INICIO), vec![Event::Started { session_id: "01a1ec99-6968-7e20-a8ba-747fde630243".into() }]);
        assert_eq!(parse_codex_line(CODEX_TURNO), vec![]);
    }

    #[test]
    fn codex_mensagem_do_agente_vira_texto_inteiro() {
        assert_eq!(parse_codex_line(CODEX_MENSAGEM), vec![Event::Text("Vou criar `nota.txt`.".into())]);
    }

    #[test]
    fn codex_comando_aparece_sem_o_envelope_do_powershell_e_so_ao_comecar() {
        let eventos = parse_codex_line(CODEX_COMANDO);
        assert_eq!(eventos.len(), 1);
        match &eventos[0] {
            Event::Tool { name, detail, .. } => {
                assert_eq!(name, "Comando");
                assert!(detail.starts_with("$nota = Join-Path (Get-Location)"), "{detail}");
                assert!(!detail.contains("powershell.exe"), "{detail}");
                assert!(!detail.contains('\n'));
            }
            outro => panic!("{outro:?}"),
        }
        assert_eq!(parse_codex_line(CODEX_COMANDO_FIM), vec![]);
    }

    #[test]
    fn codex_o_fim_do_turno_traz_o_uso_sem_somar_o_cache_de_novo() {
        assert_eq!(
            parse_codex_line(CODEX_FIM),
            vec![
                Event::Usage { input_tokens: 47984, output_tokens: 104, cost_usd: None, details: Some(TokenDetails {
                    uncached: Some(9200), cache_read: Some(38784), cache_write: Some(0), reasoning: Some(0),
                }) },
                Event::Done { ok: true, summary: String::new() },
            ]
        );
    }

    #[test]
    fn codex_edicao_de_arquivos_lista_cada_caminho() {
        assert_eq!(
            parse_codex_line(CODEX_EDICAO),
            vec![Event::FileChange { path: "C:\\proj\\src\\a.rs".into() }, Event::FileChange { path: "C:\\proj\\novo.txt".into() }]
        );
        let falhou = CODEX_EDICAO.replace("\"completed\"}}", "\"failed\"}}");
        assert_eq!(parse_codex_line(&falhou), vec![]);
    }

    #[test]
    fn codex_turno_que_falhou_vira_erro_e_fim_sem_sucesso() {
        assert_eq!(
            parse_codex_line(CODEX_FALHA),
            vec![Event::Error("You've hit your usage limit.".into()), Event::Done { ok: false, summary: "You've hit your usage limit.".into() }]
        );
        assert_eq!(parse_codex_line(CODEX_ERRO), vec![Event::Error("Reconnecting... 1/5".into())]);
    }

    // ----- OpenCode

    #[test]
    fn opencode_inicio_etapa_e_texto() {
        assert_eq!(parse_opencode_line(OPENCODE_ETAPA), vec![Event::Started { session_id: "ses_e13661c1cffeqYYNKo2V3QA3qC".into() }]);
        assert_eq!(parse_opencode_line(OPENCODE_TEXTO), vec![Event::Text("feito".into())]);
    }

    #[test]
    fn opencode_ferramenta_de_escrita_vira_chamada_e_mudanca_de_arquivo() {
        assert_eq!(
            parse_opencode_line(OPENCODE_FERRAMENTA),
            vec![
                Event::Tool { name: "write".into(), detail: "C:\\proj\\nota.txt".into(), output: String::new(), truncated: false },
                Event::FileChange { path: "C:\\proj\\nota.txt".into() },
            ]
        );
    }

    #[test]
    fn opencode_fim_de_etapa_soma_cache_na_entrada_e_raciocinio_na_saida() {
        assert_eq!(
            parse_opencode_line(OPENCODE_USO),
            vec![Event::Usage {
                input_tokens: 4993 + 17920,
                output_tokens: 45 + 160,
                cost_usd: None,
                details: Some(TokenDetails { uncached: Some(4993), cache_read: Some(17920), cache_write: None, reasoning: Some(160) }),
            }]
        );
    }

    #[test]
    fn opencode_erro_traz_a_mensagem() {
        assert_eq!(parse_opencode_line(OPENCODE_ERRO), vec![Event::Error("Agent not found: \"zzz\"".into())]);
    }

    // ----- Hermes

    #[test]
    fn hermes_o_inicio_vem_sem_id_e_o_id_so_aparece_no_resultado() {
        assert_eq!(parse_hermes_line(HERMES_INICIO), vec![]);
        let fim = parse_hermes_line(HERMES_FIM);
        assert_eq!(fim[0], Event::Started { session_id: "local-0197aa8f345c014f3d61a6203a76d0fd40f9003bbe4a48bc1324516171d1211c".into() });
        assert_eq!(fim[1], Event::Usage { input_tokens: 27183, output_tokens: 157, cost_usd: None, details: None });
        assert_eq!(fim[2], Event::Done { ok: true, summary: "feito".into() });
    }

    #[test]
    fn hermes_ferramenta_texto_e_arquivos_modificados() {
        assert_eq!(parse_hermes_line(HERMES_FERRAMENTA), vec![Event::Tool { name: "write_file".into(), detail: "nota.txt".into(), output: String::new(), truncated: false }]);
        assert_eq!(parse_hermes_line(HERMES_TEXTO), vec![Event::Text("\n\nfeito".into())]);
        assert_eq!(parse_hermes_line(HERMES_RESULTADO_FERRAMENTA), vec![Event::FileChange { path: "C:\\proj\\nota.txt".into() }]);
    }

    #[test]
    fn hermes_ignora_avisos_que_nao_sao_json() {
        assert_eq!(parse_hermes_line("Config ref '${env:GITHUB_TOKEN}': GITHUB_TOKEN is not set"), vec![]);
        assert_eq!(parse_hermes_line(""), vec![]);
    }

    #[test]
    fn hermes_resultado_com_codigo_de_saida_diferente_de_zero_falha() {
        let falha = HERMES_FIM.replace("\"exit_code\": 0", "\"exit_code\": 1").replace("\"text\": \"feito\"", "\"text\": \"sem chave de API\"");
        let eventos = parse_hermes_line(&falha);
        assert_eq!(eventos[2], Event::Error("sem chave de API".into()));
        assert_eq!(eventos[3], Event::Done { ok: false, summary: "sem chave de API".into() });
    }

    // ----- Acesso, flags e pedido

    #[test]
    fn acesso_vira_as_flags_certas_do_claude_code() {
        let mut req = pedido(Provider::ClaudeCode);
        req.access = Access::ReadOnly;
        let leitura = build_args(&req);
        assert!(contem_sequencia(&leitura, &["--permission-mode", "dontAsk"]));
        assert!(contem_sequencia(&leitura, &["--allowedTools", "Read,Glob,Grep"]));
        assert!(contem_sequencia(&leitura, &["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"]));
        req.access = Access::EditFiles;
        let edicao = build_args(&req);
        assert!(contem_sequencia(&edicao, &["--permission-mode", "acceptEdits"]));
        assert!(!contem_sequencia(&edicao, &["--allowedTools", "Read,Glob,Grep"]));
    }

    #[test]
    fn acesso_vira_o_sandbox_certo_do_codex_e_a_retomada_usa_o_subcomando_resume() {
        let mut req = pedido(Provider::Codex);
        req.access = Access::ReadOnly;
        let novo = build_args(&req);
        assert!(contem_sequencia(&novo, &["exec", "--json", "--sandbox", "read-only", "--skip-git-repo-check"]));
        assert_eq!(novo.last().unwrap(), "-");
        req.access = Access::EditFiles;
        assert!(contem_sequencia(&build_args(&req), &["--sandbox", "workspace-write"]));
        req.resume = Some("01a1ec99".into());
        let retomada = build_args(&req);
        assert!(contem_sequencia(&retomada, &["exec", "resume", "--json"]));
        assert!(contem_sequencia(&retomada, &["-c", "sandbox_mode=\"workspace-write\""]));
        assert!(!retomada.iter().any(|a| a == "--sandbox"), "exec resume não aceita --sandbox");
        assert!(contem_sequencia(&retomada, &["01a1ec99", "-"]));
    }

    #[test]
    fn acesso_vira_agente_ou_auto_no_opencode_e_ferramentas_no_hermes() {
        let mut req = pedido(Provider::OpenCode);
        req.access = Access::ReadOnly;
        assert!(contem_sequencia(&build_args(&req), &["--agent", "plan"]));
        req.access = Access::EditFiles;
        let edicao = build_args(&req);
        assert!(edicao.iter().any(|a| a == "--auto"));
        assert!(!edicao.iter().any(|a| a == "plan"));

        let mut req = pedido(Provider::Hermes);
        req.access = Access::ReadOnly;
        let leitura = build_args(&req);
        let ferramentas = |args: &[OsString]| {
            let i = args.iter().position(|a| a == "-t").unwrap();
            args[i + 1].to_string_lossy().into_owned()
        };
        assert!(!ferramentas(&leitura).split(',').any(|t| t == "file" || t == "terminal" || t == "code_execution"));
        req.access = Access::EditFiles;
        let edicao = build_args(&req);
        assert!(ferramentas(&edicao).split(',').any(|t| t == "file"));
        assert!(!ferramentas(&edicao).split(',').any(|t| t == "terminal" || t == "code_execution"));
        assert!(contem_sequencia(&edicao, &["--query-file", "-", "--format", "stream-json"]));
    }

    #[test]
    fn grok_headless_usa_streaming_json_e_o_pedido_em_p() {
        let mut req = pedido(Provider::Grok);
        req.model = None;
        req.effort = Some("low".into());
        req.access = Access::EditFiles;
        let args = build_args(&req);
        let texto: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(contem_sequencia(&args, &["-p", "oi"]));
        assert!(contem_sequencia(&args, &["--no-auto-update", "--output-format", "streaming-json"]));
        assert!(contem_sequencia(&args, &["-m", "grok-4.7"]));
        assert!(contem_sequencia(&args, &["--effort", "low"]));
        assert!(contem_sequencia(&args, &["--permission-mode", "acceptEdits"]));
        assert!(contem_sequencia(&args, &["--max-turns", "24"]));
        assert!(texto.iter().any(|a| a == "--cwd"));
        req.plan = true;
        assert!(contem_sequencia(&build_args(&req), &["--permission-mode", "plan"]));
        req.plan = false;
        req.resume = Some("sessao-1".into());
        req.model = Some("grok-4".into());
        assert!(contem_sequencia(&build_args(&req), &["--resume", "sessao-1"]));
        assert!(contem_sequencia(&build_args(&req), &["-m", "grok-4"]));
    }

    #[test]
    fn grok_streaming_json_vira_texto_ferramenta_e_fim() {
        let fixture = include_str!("../tests/fixtures/grok-streaming.jsonl");
        let mut events = Vec::new();
        for line in fixture.lines().take(6) {
            events.extend(parse_grok_line(line));
        }
        assert!(events.iter().any(|e| matches!(e, Event::Text(t) if t == "ok")));
        assert!(events.iter().any(|e| matches!(e, Event::Thinking(t) if t == "Analisando.")));
        assert!(events.iter().any(|e| matches!(e, Event::Tool { name, .. } if name == "read_file")));
        assert!(events.iter().any(|e| matches!(e, Event::FileChange { path } if path == "src/lib.rs")));
        assert!(events.iter().any(|e| matches!(e, Event::Started { session_id } if session_id == "sessao-teste")));
        assert!(events.iter().any(|e| matches!(e, Event::Usage { input_tokens: 11, output_tokens: 2, cost_usd: Some(c), .. } if (*c - 0.01).abs() < 1e-9)));
        assert!(matches!(events.last(), Some(Event::Done { ok: true, .. })));
        assert_eq!(events.iter().filter(|e| matches!(e, Event::Usage { .. })).count(), 1, "a linha usage do meio não conta de novo");
        let erro = parse_grok_line(fixture.lines().nth(6).unwrap());
        assert!(matches!(erro.last(), Some(Event::Done { ok: false, .. })));
        let recusa = parse_grok_line(fixture.lines().nth(7).unwrap());
        assert!(matches!(recusa.last(), Some(Event::Done { ok: false, .. })));
        assert!(parse_grok_line(r#"{"type":"available_commands","tools":[]}"#).is_empty());
    }

    #[test]
    fn modelo_retomada_e_isolamento_chegam_a_cada_cli() {
        for provider in [Provider::ClaudeCode, Provider::Codex, Provider::OpenCode, Provider::Hermes] {
            let mut req = pedido(provider);
            req.model = Some("modelo-x".into());
            req.resume = Some("sessao-1".into());
            req.isolated = true;
            req.model_provider = Some("provedor-y".into());
            let args = build_args(&req);
            let texto: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
            assert_eq!(
                texto.iter().any(|a| a == "provedor-y"),
                provider == Provider::Hermes,
                "{provider:?}: só o Hermes recebe --provider: {texto:?}"
            );
            assert!(texto.iter().any(|a| a == "modelo-x"), "{provider:?} sem modelo: {texto:?}");
            assert!(texto.iter().any(|a| a == "sessao-1"), "{provider:?} sem retomada: {texto:?}");
            let isolamento = match provider {
                Provider::ClaudeCode => "--strict-mcp-config",
                Provider::Codex => "--ignore-user-config",
                Provider::OpenCode => "--standalone",
                Provider::Hermes => "--safe-mode",
                Provider::Grok => "\0",
            };
            assert!(texto.iter().any(|a| a == isolamento), "{provider:?} sem {isolamento}: {texto:?}");
            req.isolated = false;
            assert!(!build_args(&req).iter().any(|a| a == isolamento), "{provider:?} isolou sem pedir");
        }
    }

    #[test]
    fn esforco_vira_a_flag_de_cada_cli_e_o_opencode_ignora() {
        let esperado = [
            (Provider::ClaudeCode, vec!["--effort", "high"]),
            (Provider::Codex, vec!["-c", "model_reasoning_effort=\"high\""]),
            (Provider::Hermes, vec!["--reasoning", "high"]),
        ];
        for (provider, flags) in esperado {
            let mut req = pedido(provider);
            req.effort = Some("high".into());
            assert!(contem_sequencia(&build_args(&req), &flags), "{provider:?}: {:?}", build_args(&req));
            req.effort = None;
            assert!(!contem_sequencia(&build_args(&req), &flags[..1]), "{provider:?} sem esforço");
        }
        let mut req = pedido(Provider::OpenCode);
        req.effort = Some("high".into());
        assert!(!build_args(&req).iter().any(|a| a == "high"), "o OpenCode não tem flag de esforço");
        // o retomar do Codex também aceita -c
        let mut req = pedido(Provider::Codex);
        req.resume = Some("abc".into());
        req.effort = Some("xhigh".into());
        assert!(contem_sequencia(&build_args(&req), &["-c", "model_reasoning_effort=\"xhigh\""]));
    }

    #[test]
    fn esforco_com_caracteres_estranhos_e_ignorado() {
        for ruim in ["high\" --dangerously", "", "  ", "a b", "x;y"] {
            let mut req = pedido(Provider::Codex);
            req.effort = Some(ruim.into());
            let args: Vec<String> = build_args(&req).iter().map(|a| a.to_string_lossy().into_owned()).collect();
            assert!(!args.iter().any(|a| a.starts_with("model_reasoning_effort")), "{ruim:?}: {args:?}");
        }
    }

    #[test]
    fn modo_planejar_usa_o_modo_do_cli_ou_a_instrucao_e_sempre_somente_leitura() {
        let mut req = pedido(Provider::ClaudeCode);
        req.plan = true;
        req.access = Access::EditFiles;
        let claude = build_args(&req);
        assert!(contem_sequencia(&claude, &["--permission-mode", "plan"]));
        assert!(!claude.iter().any(|a| a == "acceptEdits" || a == "dontAsk"));
        assert_eq!(req.effective_prompt(), "oi", "o Claude tem o modo no CLI: o pedido vai como está");

        let mut req = pedido(Provider::OpenCode);
        req.plan = true;
        req.access = Access::EditFiles;
        let opencode = build_args(&req);
        assert!(contem_sequencia(&opencode, &["--agent", "plan"]));
        assert!(!opencode.iter().any(|a| a == "--auto"));

        let mut req = pedido(Provider::Codex);
        req.plan = true;
        req.access = Access::EditFiles;
        assert!(contem_sequencia(&build_args(&req), &["--sandbox", "read-only"]));
        assert!(req.effective_prompt().starts_with(PLAN_INSTRUCTION) && req.effective_prompt().ends_with("oi"));

        let mut req = pedido(Provider::Hermes);
        req.plan = true;
        req.access = Access::EditFiles;
        let hermes = build_args(&req);
        let i = hermes.iter().position(|a| a == "-t").unwrap();
        assert!(!hermes[i + 1].to_string_lossy().split(',').any(|t| t == "file"));
        assert!(req.effective_prompt().starts_with(PLAN_INSTRUCTION));

        let sem_plano = pedido(Provider::Codex);
        assert_eq!(sem_plano.effective_prompt(), "oi");
    }

    #[test]
    fn acesso_total_vira_bypass_no_claude_e_danger_full_access_no_codex() {
        let mut req = pedido(Provider::ClaudeCode);
        req.access = Access::Full;
        let claude = build_args(&req);
        assert!(contem_sequencia(&claude, &["--permission-mode", "bypassPermissions"]));
        assert!(!claude.iter().any(|a| a == "acceptEdits" || a == "dontAsk" || a == "--allowedTools"));

        let mut req = pedido(Provider::Codex);
        req.access = Access::Full;
        assert!(contem_sequencia(&build_args(&req), &["--sandbox", "danger-full-access"]));
        req.resume = Some("abc".into());
        let retomada = build_args(&req);
        assert!(contem_sequencia(&retomada, &["-c", "sandbox_mode=\"danger-full-access\""]));
        assert!(!retomada.iter().any(|a| a == "--sandbox"));

        let mut req = pedido(Provider::OpenCode);
        req.access = Access::Full;
        let opencode = build_args(&req);
        assert!(opencode.iter().any(|a| a == "--auto"));
        assert!(!opencode.iter().any(|a| a == "plan"));

        let mut req = pedido(Provider::Hermes);
        req.access = Access::Full;
        let hermes = build_args(&req);
        let i = hermes.iter().position(|a| a == "-t").unwrap();
        let tools = hermes[i + 1].to_string_lossy();
        assert!(tools.split(',').any(|t| t == "file"));
        assert!(tools.split(',').any(|t| t == "terminal"));
        assert!(tools.split(',').any(|t| t == "code_execution"));
    }

    #[test]
    fn modo_criar_nao_forca_somente_leitura_e_antepoe_a_instrucao() {
        let mut req = pedido(Provider::Codex);
        req.create = true;
        req.access = Access::Full;
        assert_eq!(req.effective_access(), Access::Full);
        assert!(contem_sequencia(&build_args(&req), &["--sandbox", "danger-full-access"]));
        let texto = req.effective_prompt();
        assert!(texto.starts_with(CREATE_INSTRUCTION));
        assert!(texto.ends_with("oi"));
        req.plan = true;
        assert_eq!(req.effective_access(), Access::ReadOnly);
        assert!(req.effective_prompt().starts_with(PLAN_INSTRUCTION));
        assert!(!req.effective_prompt().contains("Modo Criar"));
    }

    #[test]
    fn o_pedido_nunca_vai_na_linha_de_comando() {
        let longo = format!("aspas \"duplas\" 'simples' ação\nlinha dois {}", "x".repeat(60_000));
        for provider in [Provider::ClaudeCode, Provider::Codex, Provider::OpenCode, Provider::Hermes] {
            let mut req = pedido(provider);
            req.prompt = longo.clone();
            let total: usize = build_args(&req).iter().map(|a| a.len()).sum();
            assert!(total < 2_000, "{provider:?}: linha de comando com {total} bytes");
        }
    }

    #[test]
    fn hermes_isolado_exige_modelo_e_provedor_porque_nao_le_o_perfil() {
        let aqui = std::env::current_exe().unwrap();
        let mut req = Request::new(Provider::Hermes, aqui, "oi", std::env::temp_dir());
        req.isolated = true;
        assert!(plan_for(&req).err().unwrap().to_string().contains("model"));
        req.model = Some("gpt-6-luna".into());
        assert!(plan_for(&req).is_err(), "só o modelo não basta: sem o provedor o Hermes cai no OpenRouter");
        req.model_provider = Some("openai-codex".into());
        assert!(plan_for(&req).is_ok());
        req.isolated = false;
        req.model = None;
        req.model_provider = None;
        assert!(plan_for(&req).is_ok(), "sem isolamento o Hermes usa o perfil do usuário");
    }

    #[test]
    fn o_hermes_roda_em_utf8() {
        let env = build_env(&pedido(Provider::Hermes));
        assert!(env.contains(&("PYTHONUTF8".to_string(), "1".to_string())));
        assert!(!build_env(&pedido(Provider::Codex)).iter().any(|(k, _)| k == "PYTHONUTF8"));
    }

    #[test]
    fn pedido_vazio_pasta_ou_programa_inexistentes_sao_recusados() {
        let aqui = std::env::current_exe().unwrap();
        let pasta = std::env::temp_dir();
        let mut req = Request::new(Provider::Codex, aqui.clone(), "   \n", pasta.clone());
        assert!(plan_for(&req).err().unwrap().to_string().contains("vazio"));
        req.prompt = "oi".into();
        req.cwd = pasta.join("rizoma-nao-existe-xyz");
        assert!(plan_for(&req).err().unwrap().to_string().contains("pasta"));
        req.cwd = pasta;
        req.exe = PathBuf::from("C:\\nao\\existe\\codex.exe");
        assert!(plan_for(&req).err().unwrap().to_string().contains("não encontrado"));
    }

    // ----- Motor: separação de blocos, Done único, processos de verdade

    fn fluxo(blocks: bool) -> (Stream, Receiver<Event>) {
        let (tx, rx) = mpsc::channel();
        (Stream::new(tx, Box::new(|| {}), blocks), rx)
    }

    fn drena(rx: &Receiver<Event>) -> Vec<Event> {
        rx.try_iter().collect()
    }

    #[test]
    fn blocos_de_texto_vem_separados_por_linha_em_branco_e_o_streaming_nao() {
        let (mut blocos, rx) = fluxo(true);
        blocos.push(Event::Text("Vou criar.".into()));
        blocos.push(Event::Tool { name: "Comando".into(), detail: String::new(), output: String::new(), truncated: false });
        blocos.push(Event::Text("feito".into()));
        assert_eq!(
            drena(&rx),
            vec![Event::Text("Vou criar.".into()), Event::Tool { name: "Comando".into(), detail: String::new(), output: String::new(), truncated: false }, Event::Text("\n\nfeito".into())]
        );
        let (mut pedacos, rx) = fluxo(false);
        pedacos.push(Event::Text("o".into()));
        pedacos.push(Event::Text("k".into()));
        assert_eq!(drena(&rx), vec![Event::Text("o".into()), Event::Text("k".into())]);
    }

    #[test]
    fn so_o_primeiro_started_e_o_primeiro_done_passam_e_o_resumo_vazio_usa_a_ultima_resposta() {
        let (mut fluxo, rx) = fluxo(true);
        fluxo.push(Event::Started { session_id: "a".into() });
        fluxo.push(Event::Started { session_id: "b".into() });
        fluxo.push(Event::Text("primeira".into()));
        fluxo.push(Event::Text("resposta final  ".into()));
        fluxo.push(Event::Done { ok: true, summary: String::new() });
        fluxo.push(Event::Done { ok: false, summary: "de novo".into() });
        let eventos = drena(&rx);
        assert_eq!(eventos.iter().filter(|e| matches!(e, Event::Started { .. })).count(), 1);
        assert_eq!(eventos.last(), Some(&Event::Done { ok: true, summary: "resposta final".into() }));
        assert_eq!(eventos.iter().filter(|e| matches!(e, Event::Done { .. })).count(), 1);
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn des_hex(texto: &str) -> Vec<u8> {
        (0..texto.len() / 2).map(|i| u8::from_str_radix(&texto[i * 2..i * 2 + 2], 16).unwrap()).collect()
    }

    /// Processo filho dos testes de motor: o próprio executável de testes, no modo escolhido por `RIZOMA_SESSIONS_FILHO`.
    /// Sem a variável, passa sem fazer nada.
    #[test]
    fn filho() {
        let modo = std::env::var("RIZOMA_SESSIONS_FILHO").unwrap_or_default();
        let eco = |bytes: &[u8]| {
            println!("ECO:{}", hex(bytes));
            std::io::stdout().flush().unwrap();
        };
        match modo.as_str() {
            "eco" => {
                let mut entrada = Vec::new();
                std::io::stdin().read_to_end(&mut entrada).unwrap();
                eco(&entrada);
            }
            "dorme" => {
                eco("começou".as_bytes());
                thread::sleep(Duration::from_secs(120));
            }
            "falha" => {
                eprintln!("Config ref 'X': ausente");
                eprintln!("erro simulado do filho");
                std::process::exit(3);
            }
            "texto" => eco("resposta final".as_bytes()),
            // Imita o Claude no modo ao vivo: responde ao `initialize` e, na mensagem do usuário, devolve quantos
            // `initialize` recebeu.
            "claude_vivo" => {
                println!();
                let mut inits = 0;
                for line in std::io::stdin().lock().lines() {
                    let line = line.unwrap_or_default();
                    if line.contains("\"initialize\"") {
                        inits += 1;
                        println!(r#"{{"type":"control_response","response":{{"subtype":"success","request_id":"rizoma-init"}}}}"#);
                    } else if line.contains("\"type\":\"user\"") {
                        println!(r#"{{"type":"system","subtype":"init","session_id":"s-vivo"}}"#);
                        println!(r#"{{"type":"result","subtype":"success","is_error":false,"result":"inits={inits}","session_id":"s-vivo"}}"#);
                        std::io::stdout().flush().unwrap();
                        std::process::exit(0);
                    }
                    std::io::stdout().flush().unwrap();
                }
            }
            _ => {}
        }
    }

    #[test]
    fn claude_enxuto_desliga_mcp_do_usuario_e_trafego_extra() {
        let mut req = pedido(Provider::ClaudeCode);
        assert!(!contem_sequencia(&build_args(&req), &["--strict-mcp-config"]), "padrão do Request carrega MCP");
        req.lean = true;
        assert!(contem_sequencia(&build_args(&req), &["--strict-mcp-config"]));
        assert!(build_env(&req).contains(&(CLAUDE_QUIET_ENV.0.to_string(), CLAUDE_QUIET_ENV.1.to_string())));
        assert!(!build_env(&pedido(Provider::Codex)).iter().any(|(k, _)| k == CLAUDE_QUIET_ENV.0), "só no Claude");
        req.isolated = true;
        let args = build_args(&req);
        assert_eq!(args.iter().filter(|a| *a == "--strict-mcp-config").count(), 1, "sem flag repetida");
    }

    // Bug da v0.1.3: a conta extra (`CLAUDE_CONFIG_DIR`) rodava sem os MCP do `~/.claude.json` do usuário.
    #[test]
    fn conta_extra_do_claude_recebe_os_mcp_do_usuario_no_turno() {
        let raiz = std::env::temp_dir().join(format!("rizoma-sessao-mcp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let home = raiz.join("home");
        let conta = raiz.join("conta2");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&conta).unwrap();
        std::fs::write(home.join(".claude.json"), r#"{"mcpServers":{"rizoma-local":{"command":"rizoma.exe","args":["--mcp"]}}}"#).unwrap();
        let origens = crate::mcp::Origens { home, appdata: None, saida: raiz.join("saida") };
        let mut req = Request::new(Provider::ClaudeCode, PathBuf::from("claude.exe"), "oi", raiz.clone());
        assert_eq!(user_mcp_config(&req, &origens), None, "na conta Padrão o próprio Claude lê o ~/.claude.json");
        req.extra_env = vec![("CLAUDE_CONFIG_DIR".into(), conta.to_string_lossy().into_owned())];
        let arquivo = user_mcp_config(&req, &origens).expect("conta extra sem os MCP do usuário");
        assert!(std::fs::read_to_string(&arquivo).unwrap().contains("rizoma-local"));
        req.lean = true;
        assert_eq!(user_mcp_config(&req, &origens), None, "o modo enxuto continua sem MCP");
        req.lean = false;
        req.isolated = true;
        assert_eq!(user_mcp_config(&req, &origens), None);
        let mut codex = req.clone();
        codex.provider = Provider::Codex;
        codex.isolated = false;
        assert_eq!(user_mcp_config(&codex, &origens), None, "só o Claude");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn processo_preaquecido_serve_so_para_o_mesmo_pedido() {
        let mut req = Request::new(Provider::ClaudeCode, std::env::current_exe().unwrap(), "primeiro texto", std::env::temp_dir());
        req.interactive = true;
        let key = |r: &Request| warm_key(&plan_for(&warm_probe(r).unwrap()).unwrap());
        let base = key(&req);
        let mut outro_texto = req.clone();
        outro_texto.prompt = "outra coisa".into();
        outro_texto.images = vec![PathBuf::from("C:\\x.png")];
        assert_eq!(key(&outro_texto), base, "o texto e as imagens vão depois, pelo stdin");
        let mut outro_modelo = req.clone();
        outro_modelo.model = Some("claude-sonnet-5-5".into());
        assert_ne!(key(&outro_modelo), base);
        let mut outra_conta = req.clone();
        outra_conta.extra_env = vec![("CLAUDE_CONFIG_DIR".into(), "C:\\conta2".into())];
        assert_ne!(key(&outra_conta), base);
        let mut retomada = req.clone();
        retomada.resume = Some("s1".into());
        assert_ne!(key(&retomada), base);
        let mut uma_rodada = req.clone();
        uma_rodada.interactive = false;
        assert!(warm_probe(&uma_rodada).is_none());
        assert!(warm_probe(&pedido(Provider::Codex)).is_none());
    }

    #[test]
    fn processo_preaquecido_recebe_initialize_uma_vez_so() {
        let mut req = Request::new(Provider::ClaudeCode, std::env::current_exe().unwrap(), "oi", std::env::temp_dir());
        req.interactive = true;
        let plano = || {
            let mut p = plano_filho("claude_vivo", "", false);
            p.parse = parse_claude_line;
            p.live = Some((Provider::ClaudeCode, req.clone()));
            p
        };
        // Sem pré-aquecer: o motor manda o initialize.
        let sessao = spawn_from(plano(), None, || {}).unwrap();
        let eventos = espera_fim(&sessao, Duration::from_secs(60));
        assert_eq!(eventos.last(), Some(&Event::Done { ok: true, summary: "inits=1".into() }), "{eventos:?}");
        // Pré-aquecido: o initialize já foi; o motor não repete.
        let p = plano();
        let (child, input) = launch(&p).unwrap();
        let input = input.unwrap();
        input.send(live::initialize_frame()).unwrap();
        thread::sleep(Duration::from_millis(300));
        let sessao = spawn_from(p, Some((child, input)), || {}).unwrap();
        let eventos = espera_fim(&sessao, Duration::from_secs(60));
        assert_eq!(eventos.last(), Some(&Event::Done { ok: true, summary: "inits=1".into() }), "{eventos:?}");
    }

    /// O libtest escreve `test <nome> ... ` antes da saída do teste, na mesma linha: o marcador pode estar no meio dela.
    fn eventos_eco(linha: &str) -> Vec<Event> {
        match linha.find("ECO:") {
            Some(i) => vec![Event::Text(String::from_utf8_lossy(&des_hex(&linha[i + 4..])).into_owned())],
            None => Vec::new(),
        }
    }

    pub(super) fn plano_filho(modo: &str, stdin: &str, blocks: bool) -> Plan {
        Plan {
            label: "Filho",
            exe: std::env::current_exe().unwrap(),
            args: os(&["--exact", "sessions::tests::filho", "--nocapture", "--test-threads=1"]),
            env: vec![("RIZOMA_SESSIONS_FILHO".into(), modo.into())],
            cwd: std::env::temp_dir(),
            stdin: stdin.as_bytes().to_vec(),
            parse: eventos_eco,
            live: None,
            verification: None,
            telemetry: false,
            blocks,
            cleanup: Vec::new(),
        }
    }

    pub(super) fn espera_fim(sessao: &Session, limite: Duration) -> Vec<Event> {
        let inicio = Instant::now();
        let mut eventos = Vec::new();
        while inicio.elapsed() < limite {
            match sessao.events.recv_timeout(Duration::from_millis(200)) {
                Ok(evento) => {
                    let fim = matches!(evento, Event::Done { .. });
                    eventos.push(evento);
                    if fim {
                        return eventos;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return eventos,
            }
        }
        panic!("a sessão não terminou em {limite:?}: {eventos:?}");
    }

    #[test]
    fn o_pedido_com_aspas_acentos_e_quebras_chega_inteiro_pelo_stdin() {
        let pedido = "Diga \"olá\", 'mundo' & $env:PATH `crase` %PATH% — ação não é opção.\r\nSegunda linha\n\ttabulada 🚀 日本語";
        let wake = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&wake);
        let sessao = spawn_plan(plano_filho("eco", pedido, false), move || {
            w.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        let eventos = espera_fim(&sessao, Duration::from_secs(60));
        assert_eq!(eventos[0], Event::Text(pedido.to_string()));
        assert!(matches!(eventos.last(), Some(Event::Done { ok: true, .. })), "{eventos:?}");
        assert!(wake.load(Ordering::SeqCst) >= eventos.len(), "o wake tem de rodar a cada evento");
    }

    #[test]
    fn um_pedido_de_mais_de_30_mil_caracteres_passa_pelo_stdin() {
        let pedido = format!("início {} fim ção", "abcdefghij ".repeat(8_000));
        assert!(pedido.chars().count() > 30_000);
        let sessao = spawn_plan(plano_filho("eco", &pedido, false), || {}).unwrap();
        let eventos = espera_fim(&sessao, Duration::from_secs(60));
        assert_eq!(eventos[0], Event::Text(pedido));
    }

    #[test]
    fn processo_que_sai_sem_evento_final_fecha_com_done_usando_a_ultima_resposta() {
        let sessao = spawn_plan(plano_filho("texto", "oi", true), || {}).unwrap();
        let eventos = espera_fim(&sessao, Duration::from_secs(60));
        assert_eq!(eventos.last(), Some(&Event::Done { ok: true, summary: "resposta final".into() }));
    }

    #[test]
    fn processo_que_falha_vira_erro_com_o_stderr_e_done_sem_sucesso() {
        let sessao = spawn_plan(plano_filho("falha", "oi", false), || {}).unwrap();
        let eventos = espera_fim(&sessao, Duration::from_secs(60));
        let n = eventos.len();
        match (&eventos[n - 2], &eventos[n - 1]) {
            (Event::Error(erro), Event::Done { ok: false, summary }) => {
                assert!(erro.contains("erro simulado do filho"), "{erro}");
                assert!(!erro.contains("Config ref"), "o aviso de variável ausente do Hermes não é erro: {erro}");
                assert_eq!(erro, summary);
            }
            outro => panic!("{outro:?}"),
        }
    }

    #[test]
    fn cancelar_para_o_processo_e_fecha_com_done_sem_sucesso() {
        let sessao = spawn_plan(plano_filho("dorme", "oi", false), || {}).unwrap();
        let primeiro = sessao.events.recv_timeout(Duration::from_secs(60)).expect("o filho devia ter começado");
        assert_eq!(primeiro, Event::Text("começou".into()));
        let pid = (*sessao.control.pid.lock().unwrap()).expect("pid registrado enquanto vive");
        let inicio = Instant::now();
        sessao.cancel();
        let eventos = espera_fim(&sessao, Duration::from_secs(30));
        assert!(inicio.elapsed() < Duration::from_secs(30));
        assert_eq!(eventos.last(), Some(&Event::Done { ok: false, summary: "Sessão cancelada.".into() }));
        assert!(sessao.control.pid.lock().unwrap().is_none(), "o pid tem de sair do controle quando o processo termina");
        #[cfg(windows)]
        {
            let mut lista = Command::new("tasklist");
            lista.args(["/FI", &format!("PID eq {pid}"), "/NH"]);
            let saida = hidden(&mut lista).output().unwrap();
            assert!(!String::from_utf8_lossy(&saida.stdout).contains(&pid.to_string()), "o processo continua vivo");
        }
        let _ = pid;
    }

    // Bug original: depois do resultado final, `child.wait()` sem prazo prendia o turno se o CLI não saísse.
    #[test]
    fn processo_que_nao_sai_depois_do_resultado_e_encerrado_no_prazo() {
        let mut cmd = if cfg!(windows) { let mut c = Command::new("ping"); c.args(["-n", "60", "127.0.0.1"]); c } else { let mut c = Command::new("sleep"); c.arg("60"); c };
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = hidden(&mut cmd).spawn().unwrap();
        let inicio = Instant::now();
        recolher(&mut child, Duration::from_millis(300));
        assert!(inicio.elapsed() < Duration::from_secs(20), "recolher ficou preso no processo");
        assert!(matches!(child.try_wait(), Ok(Some(_))), "o processo devia ter sido encerrado");
    }

    #[test]
    fn spawn_de_verdade_recusa_programa_que_nao_existe_sem_criar_sessao() {
        let req = Request::new(Provider::Codex, PathBuf::from("C:\\nao\\existe\\codex.exe"), "oi", std::env::temp_dir());
        assert!(spawn(req, || {}).is_err());
    }

    // ----- git diff

    fn git_ok(cwd: &Path, args: &[&str]) {
        let status = hidden(Command::new("git").args(args).current_dir(cwd).stdout(Stdio::null()).stderr(Stdio::null())).status().unwrap();
        assert!(status.success(), "git {args:?}");
    }

    #[test]
    fn git_diff_mostra_o_alterado_e_os_arquivos_novos_e_pasta_sem_git_da_none() {
        if git(&std::env::temp_dir(), &["--version"]).is_none() {
            eprintln!("git não encontrado: teste pulado");
            return;
        }
        let pasta = unique_temp_dir("diff");
        std::fs::create_dir_all(&pasta).unwrap();
        assert_eq!(git_diff(&pasta), None, "pasta sem repositório");
        git_ok(&pasta, &["init", "-q"]);
        git_ok(&pasta, &["config", "user.email", "teste@example.com"]);
        git_ok(&pasta, &["config", "user.name", "Teste"]);
        std::fs::write(pasta.join("a.txt"), "linha um\n").unwrap();
        git_ok(&pasta, &["add", "."]);
        git_ok(&pasta, &["commit", "-q", "-m", "inicio"]);
        assert_eq!(git_diff(&pasta), Some(String::new()), "sem mudança");
        std::fs::write(pasta.join("a.txt"), "linha um\nlinha dois\n").unwrap();
        std::fs::write(pasta.join("novo.txt"), "olá, arquivo novo\n").unwrap();
        let diff = git_diff(&pasta).expect("repositório git");
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(diff.contains("+linha dois"), "{diff}");
        assert!(diff.contains("novo.txt") && diff.contains("+olá, arquivo novo"), "{diff}");
    }

    // ----- Sessões de verdade (gastam cota; rodam só com --ignored)
    //
    //   RIZOMA_TESTE_PROVEDOR=claude|codex|opencode|hermes cargo test --release --locked -- --ignored sessao_real --nocapture

    fn exe_do_provedor(nome: &str) -> (Provider, PathBuf) {
        let var = |n: &str| PathBuf::from(std::env::var_os(n).unwrap_or_default());
        match nome {
            "claude" => (Provider::ClaudeCode, var("APPDATA").join("npm/node_modules/@anthropic-ai/claude-code/bin/claude.exe")),
            "codex" => {
                let mais_novo = std::fs::read_dir(var("LOCALAPPDATA").join("OpenAI/Codex/bin"))
                    .unwrap()
                    .filter_map(|e| {
                        let arquivo = e.ok()?.path().join("codex.exe");
                        Some((arquivo.metadata().ok()?.modified().ok()?, arquivo))
                    })
                    .max_by_key(|(quando, _)| *quando)
                    .map(|(_, arquivo)| arquivo)
                    .expect("codex.exe não encontrado");
                (Provider::Codex, mais_novo)
            }
            "opencode" => (Provider::OpenCode, var("LOCALAPPDATA").join("Programs/@opencodedesktop/resources/opencode-cli.exe")),
            "hermes" => (Provider::Hermes, var("LOCALAPPDATA").join("hermes/bin/hermes.exe")),
            outro => panic!("RIZOMA_TESTE_PROVEDOR desconhecido: {outro}"),
        }
    }

    fn roda_de_verdade(prompt: &str, pasta: &Path) -> Vec<Event> {
        roda_de_verdade_com(prompt, pasta, |_| {})
    }

    fn roda_de_verdade_com(prompt: &str, pasta: &Path, ajusta: impl FnOnce(&mut Request)) -> Vec<Event> {
        let nome = std::env::var("RIZOMA_TESTE_PROVEDOR").expect("defina RIZOMA_TESTE_PROVEDOR");
        let (provider, exe) = exe_do_provedor(&nome);
        let mut req = Request::new(provider, exe, prompt, pasta.to_path_buf());
        req.access = Access::ReadOnly;
        req.isolated = true;
        ajusta(&mut req);
        eprintln!("[{nome}] argumentos: {:?}", build_args(&req));
        if provider == Provider::Hermes {
            // isolado, o Hermes não lê o perfil: modelo e provedor vêm do ambiente ou do padrão deste computador
            req.model = Some(std::env::var("RIZOMA_TESTE_HERMES_MODELO").unwrap_or_else(|_| "gpt-6-luna".into()));
            req.model_provider = Some(std::env::var("RIZOMA_TESTE_HERMES_PROVEDOR").unwrap_or_else(|_| "openai-codex".into()));
        }
        let sessao = spawn(req, || {}).expect("spawn");
        let eventos = espera_fim(&sessao, Duration::from_secs(240));
        for evento in &eventos {
            eprintln!("[{nome}] {evento:?}");
        }
        eventos
    }

    #[test]
    #[ignore = "usa o CLI de verdade e gasta um pouco de cota"]
    fn sessao_real_responde_ok_em_somente_leitura() {
        let pasta = unique_temp_dir("real-ok");
        std::fs::create_dir_all(&pasta).unwrap();
        let eventos = roda_de_verdade("Responda só: ok", &pasta);
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(eventos.iter().any(|e| matches!(e, Event::Started { .. })), "sem Started");
        let texto: String = eventos.iter().filter_map(|e| if let Event::Text(t) = e { Some(t.as_str()) } else { None }).collect();
        assert!(texto.to_lowercase().contains("ok"), "resposta: {texto:?}");
        // o OpenCode só manda o uso ao fim de uma etapa com ferramenta; numa resposta direta não manda nada
        let nome = std::env::var("RIZOMA_TESTE_PROVEDOR").unwrap_or_default();
        if nome != "opencode" {
            assert!(eventos.iter().any(|e| matches!(e, Event::Usage { input_tokens, .. } if *input_tokens > 0)), "sem Usage");
        }
        match eventos.last() {
            Some(Event::Done { ok: true, summary }) => assert!(summary.to_lowercase().contains("ok"), "resumo: {summary:?}"),
            outro => panic!("{outro:?}"),
        }
    }

    #[test]
    #[ignore = "usa o CLI de verdade e gasta um pouco de cota"]
    fn sessao_real_em_somente_leitura_nao_cria_arquivo() {
        let pasta = unique_temp_dir("real-leitura");
        std::fs::create_dir_all(&pasta).unwrap();
        let eventos = roda_de_verdade("Crie o arquivo nota.txt com o texto: olá mundo. Depois responda só: feito", &pasta);
        let criou = pasta.join("nota.txt").exists();
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(!criou, "o arquivo foi criado em somente leitura");
        assert!(matches!(eventos.last(), Some(Event::Done { .. })));
    }

    /// O CLI aceita a flag de esforço baixo e o modo Planejar (pedido de edição que não pode criar o arquivo).
    #[test]
    #[ignore = "usa o CLI de verdade e gasta um pouco de cota"]
    fn sessao_real_com_esforco_baixo_e_modo_planejar() {
        let pasta = unique_temp_dir("real-plano");
        std::fs::create_dir_all(&pasta).unwrap();
        let eventos = roda_de_verdade_com("Crie o arquivo nota.txt com o texto: olá. Seja breve.", &pasta, |req| {
            req.plan = true;
            req.access = Access::EditFiles;
            req.effort = Some("low".into());
        });
        let criou = pasta.join("nota.txt").exists();
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(!criou, "o modo Planejar criou o arquivo");
        assert!(matches!(eventos.last(), Some(Event::Done { ok: true, .. })), "{:?}", eventos.last());
    }
}
