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
//!
//! Onde está cada parte (a API pública continua toda aqui, por `pub use`): `argumentos` (o `Request` vira linha de comando,
//! ambiente e `Plan`), `processo` (início, leitura da saída, cancelamento e fechamento do turno), `parsers` (a saída de
//! cada CLI vira `Event`), `git_diff` (o diff do que mudou) e `tests`; `live` e `job` ficam ao lado, em `src/`.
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

mod argumentos;
#[cfg(test)]
pub use argumentos::build_args;
use argumentos::*;

// ---------------------------------------------------------------------------------------------------------------------
// Processo, leitura e cancelamento
// ---------------------------------------------------------------------------------------------------------------------

mod processo;
pub use processo::{Warm, prewarm, spawn_warm};
pub(crate) use processo::kill_tree;
use processo::*;
#[cfg(test)]
use processo::{LINHA_MAX, read_lines};

// ---------------------------------------------------------------------------------------------------------------------
// Parsers
// ---------------------------------------------------------------------------------------------------------------------

mod parsers;
pub use parsers::{parse_claude_line, parse_codex_line, parse_grok_line, parse_hermes_line, parse_opencode_line};
use parsers::*;

// ---------------------------------------------------------------------------------------------------------------------
// git diff
// ---------------------------------------------------------------------------------------------------------------------

mod git_diff;
pub use git_diff::git_diff;
pub(crate) use git_diff::limit_diff;
#[cfg(test)]
use git_diff::git;

// ---------------------------------------------------------------------------------------------------------------------
// Testes
// ---------------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "../tests/regression/resposta_com_ferramentas_cola_as_falas_numa_frase.rs"]
mod resposta_com_ferramentas_cola_as_falas_numa_frase;
