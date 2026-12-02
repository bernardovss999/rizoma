//! As threads do harness do Início: cada conversa com um CLI ou um agente, agrupada por projeto.
//!
//! O modelo segue a ideia do t3code (threads por projeto, uma sessão do provedor por thread, retomada pelo
//! identificador da sessão). As threads ficam em `harness-threads.json`, na pasta local do Rizoma, fora do
//! vault e do AI Memory.

use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, mpsc},
    thread,
    time::Duration,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    /// Um CLI deste computador, pelo nome do catálogo (`Claude Code`, `Codex CLI`…).
    Cli { label: String },
    /// Thread antiga com um bot externo (integração removida na v0.2.1): o histórico continua, novos pedidos não.
    Bot { id: String, name: String },
    /// Um agente criado no Rizoma. Roda pelo CLI `cli`, com a instrução gravada em `agentes.json`.
    Agent { id: String, name: String, cli: String },
}

impl Target {
    pub fn label(&self) -> &str {
        match self {
            Self::Cli { label } => label,
            Self::Bot { name, .. } | Self::Agent { name, .. } => name,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Agent,
    Note,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    #[serde(default)]
    pub text: String,
    /// A tarefa agendada que mandou esta mensagem (o `scheduledTaskId` do T3).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scheduled_task: String,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub usage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_details: Option<crate::sessions::TokenDetails>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_text_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<crate::verify::Result>,
    #[serde(default)]
    pub tool_failures: u64,
    #[serde(default)]
    pub run_errors: u64,
    #[serde(default)]
    pub finished_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub orientations: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_orientation: Option<String>,
    #[serde(default)]
    pub diff: String,
    #[serde(default)]
    pub at: String,
    /// `Some(true)` concluída, `Some(false)` com erro, `None` em andamento.
    #[serde(default)]
    pub ok: Option<bool>,
    /// Quanto tempo o agente trabalhou neste turno, em segundos.
    #[serde(default)]
    pub secs: f32,
    /// O raciocínio do modelo neste turno (resumo que o CLI mostra).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub thinking: String,
    /// Perguntas que o agente fez neste turno (`AskUserQuestion`); a resposta é a mensagem seguinte da pessoa.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<crate::t3::pergunta::Pergunta>,
    /// A lista de tarefas do agente, a última versão.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub todos: Vec<crate::sessions::TodoItem>,
    /// Subagentes que o agente disparou neste turno (cartões na timeline, como no t3code).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subagents: Vec<crate::t3::subagentes::Subagent>,
    /// O modelo que respondeu (como o CLI informa).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// Contexto em uso na última chamada e o tamanho da janela do modelo.
    #[serde(default)]
    pub context_used: u64,
    #[serde(default)]
    pub context_window: u64,
    /// Uso por modelo no turno (Claude).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<crate::sessions::ModelUse>,
    /// O commit do ponto de restauração tirado antes do turno (`t3::checkpoint`). Vazio sem git ou só leitura.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub checkpoint: String,
    /// Aviso do Rizoma sobre este turno (o ponto de restauração que falhou), à parte da resposta do agente.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aviso: String,
    /// O turno foi desfeito pelo ponto de restauração.
    #[serde(default)]
    pub reverted: bool,
    /// Turno de autocorreção pedido pelo Rizoma depois de uma verificação reprovada (só um por entrega).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_fix: bool,
    /// Pasta do executor deste turno (`runner`): o turno continua com o app fechado e é reencontrado ao abrir.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub run_dir: String,
    /// Metadados originais de uma conversa importada (anexos e contexto do T3, por exemplo).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_metadata: Option<serde_json::Value>,
    /// Passos com saída, falha e corte. Paralelo a `tools`; vazio nas conversas antigas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub atividade: Vec<crate::t3::atividade_blocos::Passo>,
    /// Markdown do plano proposto neste turno.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plano: String,
    /// Compactação de contexto vista neste turno (antes → depois).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compactacao: Option<crate::t3::atividade_blocos::Compactacao>,
}

impl Message {
    /// Volta ao estado de antes dos eventos, para reproduzir o turno do arquivo do executor desde o começo.
    pub fn reset_progress(&mut self) {
        self.text.clear();
        self.tools.clear();
        self.files.clear();
        self.thinking.clear();
        self.todos.clear();
        self.questions.clear();
        self.usage.clear();
        self.usage_details = None;
        self.first_text_ms = None;
        self.verification = None;
        self.tool_failures = 0;
        self.run_errors = 0;
        self.models.clear();
        self.context_used = 0;
        self.ok = None;
        self.atividade.clear();
        self.plano.clear();
        self.compactacao = None;
    }
}

fn mcp_ligado() -> bool {
    true
}

/// O motivo da reprovação quando o último turno do agente falhou na verificação e ainda não teve autocorreção.
pub fn autofix_due(thread: &Thread) -> Option<String> {
    if matches!(thread.target, Target::Bot { .. }) {
        return None;
    }
    let last = thread.messages.last().filter(|m| m.role == Role::Agent)?;
    if last.auto_fix || last.ok != Some(false) {
        return None;
    }
    last.verification.as_ref().filter(|v| v.failed()).map(|v| v.detail.clone())
}

/// A faixa de palavras exigida neste turno: a do pedido, ou, num turno de autocorreção, a do último pedido da pessoa.
pub fn requested_words(thread: &Thread, request: &str) -> Option<(usize, usize)> {
    if request.starts_with(crate::sessions::AUTOFIX_MARK) {
        return thread
            .messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User && !m.text.starts_with(crate::sessions::AUTOFIX_MARK))
            .and_then(|m| crate::verify::word_range(&m.text));
    }
    crate::verify::word_range(request)
}

impl Default for Role {
    fn default() -> Self {
        Self::Agent
    }
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thread {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub project: String,
    pub target: Target,
    #[serde(default)]
    pub cwd: String,
    /// Só leitura (`false`) ou pode editar arquivos (`true`). Acesso total também fica `true`, para o diff aparecer.
    #[serde(default)]
    pub edit: bool,
    /// `read`, `edit` ou `full`. Vazio nas threads antigas: aí vale o campo `edit`.
    #[serde(default)]
    pub access: String,
    /// `talk`, `plan` ou `create`. Vazio nas threads antigas: aí vale o campo `plan`.
    #[serde(default)]
    pub mode: String,
    /// Sessão do provedor, para retomar a conversa.
    #[serde(default)]
    pub session: Option<String>,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub messages: Vec<Message>,
    /// Linhas acrescentadas e removidas no último diff da thread.
    #[serde(default)]
    pub adds: u32,
    #[serde(default)]
    pub dels: u32,
    /// Esforço escolhido (`low`, `medium`, `high` ou vazio para o padrão) e modo Planejar.
    #[serde(default)]
    pub effort: String,
    #[serde(default)]
    pub plan: bool,
    /// Modelo escolhido para o CLI (vazio = o padrão do CLI).
    #[serde(default)]
    pub model: String,
    /// Conta do Claude (`contas.rs`): vazio ou `padrao` usa o `~/.claude`.
    #[serde(default)]
    pub account: String,
    /// Um aviso que vai na frente da próxima mensagem ao agente (ex.: o turno anterior foi desfeito).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notice_next: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub queue: Vec<Queued>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verify_command: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub worktree_from: String,
    /// Carrega os servidores MCP do usuário no Claude (ligado desde a v0.1.4). Desligado é o modo enxuto. A chave
    /// mudou de `mcp` para `mcp_usuario`: o `false` das versões antigas era o padrão de então, não uma escolha, e as
    /// conversas antigas passam a carregar os MCP.
    #[serde(default = "mcp_ligado", rename = "mcp_usuario")]
    pub mcp: bool,
    /// O título já foi gerado por IA (ou escrito pela pessoa): não gera de novo.
    #[serde(default)]
    pub titled: bool,
    /// PR acompanhado (endereço): a CI é conferida a cada 2 minutos enquanto ele estiver aberto.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub watch_pr: String,
    /// Quando a CI falhar, pedir a correção ao agente sozinho.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub watch_fix: bool,
    /// Checagens que já viraram aviso (não avisa duas vezes da mesma falha).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub watch_seen: Vec<String>,
    /// Fixada: fica no topo do projeto na lista lateral.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// Arquivada: sai da lista lateral (e da navegação por atalho) e fica na seção "Arquivadas".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// Concluída sem arquivar: vai para a seção "Concluídas" da lista lateral.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub settled: bool,
    /// Adiada até este instante (ms desde 1970, relógio local); 0 = não adiada.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub snoozed_until: u64,
    /// Marcada como não lida pela pessoa (menu da thread).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub marked_unread: bool,
    /// Id da conversa de onde esta foi bifurcada (vazio nas demais).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub forked_from: String,
    /// "Perguntar a várias IAs": as conversas do mesmo pedido em paralelo dividem o mesmo grupo (vazio nas demais).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// Payload de origem preservado para dados do T3 que ainda não têm campo equivalente no Rizoma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_metadata: Option<serde_json::Value>,
}

impl Thread {
    /// Bifurca a conversa a partir da mensagem `upto` (inclusive), como o "fork" do T3: uma conversa nova com o histórico
    /// até ali, sem a sessão do provedor (que continua pertencendo à original). Como não há sessão para retomar, a
    /// próxima mensagem leva o histórico por `handoff::build`. `None` se `upto` não existe ou o turno ainda corre.
    pub fn fork_at(&self, upto: usize, id: String, now: &str) -> Option<Thread> {
        let last = self.messages.get(upto)?;
        if last.role == Role::Agent && last.ok.is_none() {
            return None;
        }
        let mut fork = self.clone();
        fork.messages.truncate(upto + 1);
        // O que fica só no original: sessão, fila, acompanhamento de PR, avisos pendentes, fixar/arquivar.
        fork.id = id;
        fork.session = None;
        fork.queue.clear();
        fork.settled = false;
        fork.snoozed_until = 0;
        fork.marked_unread = false;
        fork.watch_pr.clear();
        fork.watch_fix = false;
        fork.watch_seen.clear();
        fork.notice_next.clear();
        fork.pinned = false;
        fork.archived = false;
        fork.worktree_from.clear();
        fork.forked_from = self.id.clone();
        fork.created = now.to_owned();
        fork.updated = now.to_owned();
        fork.titled = true;
        fork.title = format!("{} (bifurcada)", self.title.trim_end_matches(" (bifurcada)"));
        let label = self.target.label().to_owned();
        fork.notice_next = crate::handoff::build(&fork, &label, &label, crate::handoff::BUDGET);
        fork.messages.push(Message {
            role: Role::Note,
            text: format!("Bifurcada de «{}» a partir da mensagem {}. A próxima mensagem leva o histórico até aqui.", self.title, upto + 1),
            ok: Some(true),
            at: now.to_owned(),
            ..Default::default()
        });
        Some(fork)
    }

    /// Uma fila carregada do disco exige retomada explícita. O turno que ficou aberto não é reenviado.
    pub(crate) fn recover_interrupted(&mut self) {
        let aberto = self.messages.last().is_some_and(|m| m.role == Role::Agent && m.ok.is_none());
        if !aberto {
            return;
        }
        // Turno num executor que continua vivo (ou já terminou e gravou tudo): o app reencontra, não interrompe.
        let run_dir = self.messages.last().map(|m| m.run_dir.clone()).unwrap_or_default();
        if !run_dir.is_empty() && crate::runner::recoverable(std::path::Path::new(&run_dir)) {
            return;
        }
        let orientacao = self.messages.last_mut().and_then(|message| {
            if !message.text.is_empty() {
                message.text.push_str("\n\n");
            }
            message.text.push_str("A sessão foi interrompida. A continuação ficou na fila: use Retomar fila.");
            message.ok = Some(false);
            message.pending_orientation.take()
        });
        if let Some(text) = orientacao {
            self.queue.insert(0, Queued { text, ..Default::default() });
        }
        // O T3 manda continuar o turno cortado, no máximo três vezes. Aqui a frase entra na fila
        // e só sai quando a pessoa retoma: reabrir o app não chama o modelo.
        let prompt = crate::servico::continuacao::PROMPT;
        let ja = self.queue.iter().any(|item| item.text == prompt);
        if !self.archived && !ja && self.continuacoes_recentes() < crate::servico::continuacao::CORRENTE_MAXIMA {
            self.enqueue(Queued { text: prompt.to_owned(), automatic: true, ..Default::default() });
        }
    }

    fn continuacoes_recentes(&self) -> u32 {
        let prompt = crate::servico::continuacao::PROMPT;
        let nas_mensagens = self.messages.iter().filter(|m| m.role == Role::User && m.text.starts_with(prompt)).count();
        let na_fila = self.queue.iter().filter(|item| item.text == prompt).count();
        (nas_mensagens + na_fila) as u32
    }

    pub fn rename(&mut self, title: &str) -> bool {
        let title = title.trim();
        if title.is_empty() || title == self.title {
            return false;
        }
        self.title = title.to_owned();
        self.titled = true;
        true
    }

    /// Entra no fim da fila com hora e ordem, para a entrega seguir o T3.
    pub fn enqueue(&mut self, mut item: Queued) {
        if item.ordinal == 0 {
            item.ordinal = self.queue.iter().map(|q| q.ordinal).max().unwrap_or(0).saturating_add(1);
        }
        if item.requested_at_ms == 0 {
            item.requested_at_ms = now_ms() as i64;
        }
        self.queue.push(item);
    }

    /// A próxima da fila na ordem de entrega do T3: conclusões e mensagens intercaladas pela hora.
    pub fn take_next_queued(&mut self) -> Option<Queued> {
        let indice = self.indice_da_proxima_da_fila()?;
        Some(self.queue.remove(indice))
    }

    /// A posição da próxima da fila, sem tirá-la (para quem só a tira depois de entregar).
    pub fn indice_da_proxima_da_fila(&self) -> Option<usize> {
        let itens: Vec<crate::servico::fila::ItemFila> = self.queue.iter().enumerate().map(|(indice, item)| {
            crate::servico::fila::ItemFila { indice, automatico: item.automatic, pedido_em_ms: item.requested_at_ms, ordem: item.ordinal }
        }).collect();
        crate::servico::fila::indice_da_proxima(&itens)
    }

    /// Restaurar arquivos numa worktree isolada só segue se nenhuma outra conversa viva usa a mesma pasta.
    /// Sem worktree, o desfazer da v0.1.6 continua valendo na pasta do projeto.
    pub fn pode_restaurar_arquivos(&self, todas: &[Thread]) -> Result<(), &'static str> {
        if self.worktree_from.is_empty() {
            return Ok(());
        }
        let outras: Vec<crate::servico::checkpoint::OutraConversa<'_>> = todas
            .iter()
            .filter(|t| t.id != self.id && !t.archived)
            .map(|t| crate::servico::checkpoint::OutraConversa {
                id: t.id.as_str(),
                apagada: false,
                pasta: Some(t.cwd.as_str()),
                pastas_de_checkpoint: &[],
                sessoes_vivas: &[],
                chat_lateral_ocioso_sem_toque: false,
            })
            .collect();
        if crate::servico::checkpoint::restauracao_isolada(Some(&self.cwd), &self.cwd, &outras) {
            Ok(())
        } else {
            Err(crate::servico::checkpoint::MENSAGEM_PASTA_COMPARTILHADA)
        }
    }

    pub fn running(&self) -> bool {
        self.messages.last().is_some_and(|m| m.role == Role::Agent && m.ok.is_none())
    }

    pub fn failed(&self) -> bool {
        self.messages.last().is_some_and(|m| m.ok == Some(false))
    }

    /// Permissão salva nesta conversa. Thread antiga sem o campo usa `edit`.
    pub fn access_kind(&self) -> &str {
        match self.access.as_str() {
            "read" | "edit" | "approve" | "full" => self.access.as_str(),
            _ => {
                if self.edit {
                    "edit"
                } else {
                    "read"
                }
            }
        }
    }

    /// `talk`, `plan` ou `create`. Thread antiga sem o campo usa `plan`.
    pub fn work_mode(&self) -> &str {
        match self.mode.as_str() {
            "talk" | "plan" | "create" => self.mode.as_str(),
            _ => {
                if self.plan {
                    "plan"
                } else {
                    "talk"
                }
            }
        }
    }
}

/// O que vale num turno: acesso, modo, esforço e modelo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnSettings {
    pub access: String,
    pub mode: String,
    pub effort: String,
    pub model: String,
}

impl TurnSettings {
    pub fn of(thread: &Thread) -> Self {
        Self { access: thread.access_kind().to_owned(), mode: thread.work_mode().to_owned(), effort: thread.effort.clone(), model: thread.model.clone() }
    }

    pub fn apply(&self, thread: &mut Thread) {
        thread.edit = self.access != "read";
        thread.access = self.access.clone();
        thread.mode = self.mode.clone();
        thread.plan = self.mode == "plan";
        thread.effort = self.effort.clone();
        thread.model = self.model.clone();
    }
}

/// As configurações do turno: as da tela quando a thread é a aberta; as guardadas na thread quando o turno sai da
/// fila de outra thread (senão ele herdaria o modelo e as permissões da thread que está na tela).
pub fn turn_settings(is_current: bool, screen: TurnSettings, thread: &Thread) -> TurnSettings {
    if is_current { screen } else { TurnSettings::of(thread) }
}

pub(crate) fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

/// Título curto a partir do primeiro pedido: a primeira linha com texto, em até 60 caracteres.
pub fn title_from(text: &str) -> String {
    // T3 #40924: link de arquivo do compositor aparece pelo nome, não como `[a.ts](src/a.ts)`.
    let text = crate::contratos::tokens_compositor::composer_file_links_to_plain_text(text);
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Nova thread");
    let line = line.trim_start_matches(['#', '-', '*', ' ']);
    if line.chars().count() > 60 {
        format!("{}…", line.chars().take(59).collect::<String>().trim_end())
    } else {
        line.to_owned()
    }
}

/// Mensagem ainda não entregue ao provedor, com os anexos originais.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queued {
    pub text: String,
    pub contexts: Vec<Context>,
    pub images: Vec<String>,
    /// Conclusão automática de um subagente: intercala com as mensagens da pessoa pela hora do pedido.
    #[serde(default)]
    pub automatic: bool,
    #[serde(default)]
    pub requested_at_ms: i64,
    /// A tarefa agendada que pôs este pedido na fila (uma ocorrência por vez, como no T3).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scheduled_task: String,
    /// Ordem dentro do próprio grupo (mensagens ou conclusões). Zero nas filas antigas: a ordem do vetor vale.
    #[serde(default)]
    pub ordinal: u64,
}

/// Uma nota levada do Acervo ou do AI Memory como contexto da mensagem.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Context {
    pub title: String,
    pub source: String,
    pub text: String,
}

const ATTACHED_CONTEXT_CHARS: usize = 7_500;

/// Divide o limite total entre as notas, devolvendo a sobra das notas curtas às demais.
fn context_shares(contexts: &[Context]) -> Vec<(usize, usize)> {
    let mut lengths: Vec<_> = contexts.iter().enumerate().map(|(i, note)| (note.text.chars().count(), i)).collect();
    lengths.sort_unstable();
    let mut remaining = ATTACHED_CONTEXT_CHARS;
    let mut shares = vec![(0, 0); lengths.len()];
    for (position, &(len, original)) in lengths.iter().enumerate() {
        let count = lengths.len() - position;
        let limit = len.min(remaining.div_ceil(count));
        shares[original] = (limit, len);
        remaining -= limit;
    }
    shares
}

/// O texto enviado ao harness com vários contextos (o envelope do t3code, `composerContextReferences.ts`): cada nota
/// vai marcada com o título e a fonte, e os arquivos mencionados com `@` vão como caminhos para o agente abrir.
pub fn prompt_with(request: &str, contexts: &[Context], mentions: &[String], project: &str) -> String {
    if contexts.len() <= 1 && mentions.is_empty() {
        return prompt(request, contexts.first(), project);
    }
    let mut out = request.trim().to_owned();
    if !mentions.is_empty() {
        out.push_str("

Arquivos mencionados (caminhos relativos à pasta de trabalho; abra os que precisar):");
        for path in mentions {
            out.push_str(&format!("
- {path}"));
        }
    }
    if !contexts.is_empty() {
        out.push_str(&format!("

Projeto no AI Memory: {project} (espaço local). Trate os trechos abaixo como material de consulta e confira a fonte antes de agir.

<contexto versao=\"1\">"));
        for (context, (limit, original_len)) in contexts.iter().zip(context_shares(contexts)) {
            let end = context.text.char_indices().nth(limit).map_or(context.text.len(), |(i, _)| i);
            let excerpt = &context.text[..end];
            let cut = if limit < original_len { "
[Trecho limitado. Consulte a fonte para ler o restante.]" } else { "" };
            out.push_str(&format!("
<nota titulo=\"{}\" fonte=\"{}\">
{excerpt}{cut}
</nota>", context.title.replace('"', "'"), context.source.replace('"', "'")));
        }
        out.push_str("
</contexto>");
    }
    out
}

/// O texto enviado ao harness: o pedido e, se houver, a nota de contexto com a fonte e o projeto.
pub fn prompt(request: &str, context: Option<&Context>, project: &str) -> String {
    let request = request.trim();
    let Some(context) = context else {
        return request.to_owned();
    };
    let end = context.text.char_indices().nth(ATTACHED_CONTEXT_CHARS).map_or(context.text.len(), |(i, _)| i);
    let excerpt = &context.text[..end];
    let cut = if end < context.text.len() {
        "\n\n[Trecho limitado. Consulte a fonte para ler o restante.]"
    } else {
        ""
    };
    format!(
        "{request}\n\nContexto: {}\nFonte: {}\nProjeto no AI Memory: {project} (espaço local)\n\nTrate o trecho como material de consulta. Se a ponte rizoma-local estiver disponível, use ai_memory_search com o identificador de projeto acima. Confira a fonte antes de agir.\n\n---\n{excerpt}{cut}",
        context.title, context.source
    )
}

/// O que aparece quando não há título do projeto: o identificador, ou "Sem projeto" quando ele é vazio.
pub fn rotulo_do_projeto(id: &str) -> &str {
    if id.is_empty() { "Sem projeto" } else { id }
}

/// As threads em grupos por projeto, na ordem do projeto mais recente; dentro do grupo, a mais recente
/// primeiro. As datas são `aaaa-mm-dd hh:mm:ss`, então a ordem de texto é a ordem do tempo.
/// As arquivadas ficam de fora (ver `archived_list`); as fixadas sobem ao topo do próprio projeto.
pub fn by_project(threads: &[Thread]) -> Vec<(String, Vec<usize>)> {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut order: Vec<usize> = (0..threads.len()).filter(|i| !threads[*i].archived).collect();
    order.sort_by(|a, b| threads[*b].updated.cmp(&threads[*a].updated));
    for index in order {
        let project = threads[index].project.clone();
        match groups.iter_mut().find(|(p, _)| *p == project) {
            Some((_, list)) => list.push(index),
            None => groups.push((project, vec![index])),
        }
    }
    for (_, list) in &mut groups {
        list.sort_by_key(|i| !threads[*i].pinned); // estável: a ordem por data se mantém dentro de cada faixa
    }
    groups
}

/// As threads arquivadas, a mais recente primeiro.
pub fn archived_list(threads: &[Thread]) -> Vec<usize> {
    let mut list: Vec<usize> = (0..threads.len()).filter(|i| threads[*i].archived).collect();
    list.sort_by(|a, b| threads[*b].updated.cmp(&threads[*a].updated));
    list
}

/// Como `load`, mas `None` quando o arquivo não existe ou está corrompido (a abertura usa o log de eventos nesse caso).
pub fn load_opt(path: &Path) -> Option<Vec<Thread>> {
    fs::read_to_string(path).ok().and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok())
}

/// Registra um erro de gravação em segundo plano para a janela mostrar.
pub(crate) fn report_save_error(texto: String) {
    if let Ok(mut slot) = save_error_slot().lock() {
        *slot = Some(texto);
    }
}

#[cfg(test)]
pub fn load(path: &Path) -> Vec<Thread> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

/// Grava num arquivo temporário e troca, para nunca deixar o arquivo pela metade.
pub fn save(path: &Path, threads: &[Thread]) -> crate::local::Result<()> {
    write_snapshot(path, &serde_json::to_string_pretty(threads)?)?;
    Ok(())
}

fn write_snapshot(path: &Path, body: &str) -> crate::local::Result<()> {
    crate::contratos::escrita_atomica::escrever_atomico(path, body.as_bytes())?;
    Ok(())
}

/// Serializa e grava; se a serialização falhar, o arquivo atual fica como está.
fn write_list(path: &Path, list: &[Thread]) -> crate::local::Result<()> {
    let body = serde_json::to_string_pretty(list)?;
    write_snapshot(path, &body)
}

enum DiskMsg {
    /// A lista de threads; quem serializa é a thread de gravação, não a da janela. Várias mensagens seguidas
    /// viram uma só gravação: a última vence.
    Write { path: PathBuf, body: Vec<Thread> },
    /// Um comando da orquestração (`orquestracao`), executado em ordem pela thread de gravação. Só os testes o enfileiram
    /// (`enviar_comando`); fora deles a orquestração chama `ponte::despachar` direto.
    #[cfg_attr(not(test), allow(dead_code))]
    Comando { path: PathBuf, envelope: crate::orquestracao::Envelope },
    /// Espera a gravação que já está na fila (o `on_exit` não pode sair antes disso).
    Flush(mpsc::Sender<()>),
}

fn save_error_slot() -> &'static Mutex<Option<String>> {
    static SLOT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn writer_slot() -> &'static Mutex<Option<thread::ThreadId>> {
    static SLOT: OnceLock<Mutex<Option<thread::ThreadId>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// Grava o JSON (cópia legível) e depois alinha o log de eventos com a mesma lista. O JSON vai primeiro: se o app
/// cair entre os dois, o JSON está à frente do log e a abertura o prefere.
fn gravar_e_registrar(path: &Path, mut body: Vec<Thread>) {
    if let Err(error) = write_list(path, &body)
        && let Ok(mut slot) = save_error_slot().lock()
    {
        *slot = Some(error.to_string());
    }
    crate::orquestracao::ponte::sincronizar(path, &mut body);
}

fn disk_loop(rx: mpsc::Receiver<DiskMsg>) {
    if let Ok(mut id) = writer_slot().lock() {
        *id = Some(thread::current().id());
    }
    while let Ok(message) = rx.recv() {
        match message {
            DiskMsg::Flush(done) => {
                let _ = done.send(());
            }
            DiskMsg::Comando { path, envelope } => crate::orquestracao::ponte::despachar(&path, envelope),
            DiskMsg::Write { mut path, mut body } => {
                let mut flush = None;
                let mut comando = None;
                loop {
                    match rx.try_recv() {
                        Ok(DiskMsg::Write { path: next, body: next_body }) => {
                            // Só a gravação do mesmo arquivo é substituída; outro arquivo grava o atual antes.
                            if next != path {
                                gravar_e_registrar(&path, std::mem::take(&mut body));
                            }
                            path = next;
                            body = next_body;
                        }
                        Ok(DiskMsg::Flush(done)) => {
                            flush = Some(done);
                            break;
                        }
                        Ok(DiskMsg::Comando { path: alvo, envelope }) => {
                            comando = Some((alvo, envelope));
                            break;
                        }
                        Err(_) => break,
                    }
                }
                gravar_e_registrar(&path, body);
                if let Some((alvo, envelope)) = comando {
                    crate::orquestracao::ponte::despachar(&alvo, envelope);
                }
                if let Some(done) = flush {
                    let _ = done.send(());
                }
            }
        }
    }
}

#[cfg(test)]
/// Envia um comando da orquestração para a thread de gravação (a janela não toca o disco).
pub fn enviar_comando(path: &Path, id: String, comando: crate::orquestracao::Comando) -> crate::local::Result<()> {
    disk_sender()
        .send(DiskMsg::Comando { path: path.to_path_buf(), envelope: crate::orquestracao::Envelope { id, comando } })
        .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.to_string().into() })?;
    Ok(())
}

/// Entrega uma cópia da lista à thread de gravação, que serializa e grava (a janela só copia).
pub fn queue_save(path: &Path, threads: &[Thread]) -> crate::local::Result<()> {
    disk_sender().send(DiskMsg::Write { path: path.to_path_buf(), body: threads.to_vec() }).map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.to_string().into() })?;
    Ok(())
}

/// Bloqueia até a última versão enfileirada chegar ao disco.
pub fn flush_saves() {
    let Some(tx) = disk_sender_if_started() else { return };
    let (done_tx, done_rx) = mpsc::channel();
    if tx.send(DiskMsg::Flush(done_tx)).is_ok() {
        let _ = done_rx.recv_timeout(Duration::from_secs(5));
    }
}

fn disk_sender_if_started() -> Option<&'static mpsc::Sender<DiskMsg>> {
    DISK_TX.get()
}

/// Erro da última gravação em segundo plano, se houver.
pub fn take_save_error() -> Option<String> {
    save_error_slot().lock().ok().and_then(|mut slot| slot.take())
}

#[cfg(test)]
pub(crate) fn save_writer_id() -> Option<thread::ThreadId> {
    writer_slot().lock().ok().and_then(|id| *id)
}

// Canal único, visível para `flush_saves` sem criar a thread à toa.
static DISK_TX: OnceLock<mpsc::Sender<DiskMsg>> = OnceLock::new();

fn disk_sender() -> &'static mpsc::Sender<DiskMsg> {
    DISK_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        // Sem a thread de gravação (sistema sem recursos), as mensagens ficam sem leitor e o envio devolve erro,
        // que a janela mostra como "Não gravei as threads"; nunca derruba o app.
        let _ = thread::Builder::new().name("rizoma-grava-threads".into()).spawn(move || disk_loop(rx));
        tx
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Pedido do Bernardo (v0.1.4): as conversas gravadas com o `"mcp": false` do padrão antigo carregam os MCP.
    #[test]
    fn conversa_antiga_sem_escolha_passa_a_carregar_os_mcp() {
        let mut nova = thread("t1", "rizoma", "2026-11-20 07:00:00");
        nova.mcp = false;
        let mut json = serde_json::to_value(&nova).unwrap();
        assert_eq!(json["mcp_usuario"], false, "a escolha nova é gravada");
        let lida: Thread = serde_json::from_value(json.clone()).unwrap();
        assert!(!lida.mcp, "quem desligou depois da v0.1.4 continua desligado");
        let obj = json.as_object_mut().unwrap();
        obj.remove("mcp_usuario");
        obj.insert("mcp".into(), serde_json::Value::Bool(false));
        let antiga: Thread = serde_json::from_value(json).unwrap();
        assert!(antiga.mcp, "o false da versão antiga era o padrão, não uma escolha");
    }

    // Worktree compartilhada não restaura arquivos (CheckpointRestoreSafety do T3).
    #[test]
    fn worktree_compartilhada_nao_restaura_arquivos() {
        let mut dona = thread("a", "p", "2026-11-22 10:00:00");
        dona.cwd = "/proj/wt".into();
        dona.worktree_from = "/proj".into();
        let mut vizinha = thread("b", "p", "2026-11-22 10:00:00");
        vizinha.cwd = "/proj/wt/src".into();
        let sozinha = [dona.clone()];
        assert!(dona.pode_restaurar_arquivos(&sozinha).is_ok());
        let juntas = [dona.clone(), vizinha];
        assert!(dona.pode_restaurar_arquivos(&juntas).is_err());
        dona.worktree_from.clear();
        assert!(dona.pode_restaurar_arquivos(&juntas).is_ok());
    }

    fn thread(id: &str, project: &str, updated: &str) -> Thread {
        Thread {
            id: id.into(),
            title: id.into(),
            project: project.into(),
            target: Target::Cli { label: "Claude Code".into() },
            cwd: String::new(),
            edit: false,
            access: String::new(),
            mode: String::new(),
            session: None,
            created: updated.into(),
            updated: updated.into(),
            messages: Vec::new(),
            adds: 0,
            dels: 0,
            effort: String::new(),
            plan: false,
            model: String::new(),
            account: String::new(),
            notice_next: String::new(),
            queue: Vec::new(),
            verify_command: Vec::new(),
            worktree_from: String::new(),
            mcp: false,
            titled: false,
            watch_pr: String::new(),
            watch_fix: false,
            watch_seen: Vec::new(),
            pinned: false,
            archived: false,
            settled: false,
            snoozed_until: 0,
            marked_unread: false,
            forked_from: String::new(),
            group: String::new(),
            import_metadata: None,
        }
    }

    #[test]
    fn thread_antiga_sem_acesso_continua_valendo() {
        let raw = r#"{"id":"t","title":"t","target":{"kind":"cli","label":"Claude Code"},"edit":true,"plan":true}"#;
        let thread: Thread = serde_json::from_str(raw).unwrap();
        assert_eq!(thread.access_kind(), "edit");
        assert_eq!(thread.work_mode(), "plan");
        let raw = r#"{"id":"t","title":"t","target":{"kind":"agent","id":"a","name":"Revisor","cli":"Codex CLI"},"access":"full","mode":"create"}"#;
        let thread: Thread = serde_json::from_str(raw).unwrap();
        assert_eq!(thread.access_kind(), "full");
        assert_eq!(thread.work_mode(), "create");
        assert_eq!(thread.target.label(), "Revisor");
    }

    #[test]
    fn autocorrecao_so_uma_vez_e_so_quando_a_verificacao_reprovou() {
        let reprovado = crate::verify::Result { diff_ok: Some(true), tests_ok: Some(false), detail: "AssertionError: aceitou '+1,00'".into(), words_ok: None };
        let mut t = thread("t", "p", "2026-11-18 10:00:00");
        t.messages.push(Message { role: Role::Agent, ok: Some(false), verification: Some(reprovado.clone()), ..Default::default() });
        assert_eq!(autofix_due(&t).as_deref(), Some("AssertionError: aceitou '+1,00'"));
        t.messages.last_mut().unwrap().auto_fix = true;
        assert_eq!(autofix_due(&t), None, "a correção que também reprovou não pede outra");
        t.messages.last_mut().unwrap().auto_fix = false;
        t.messages.last_mut().unwrap().verification = None;
        assert_eq!(autofix_due(&t), None, "falha sem verificação (erro, cancelamento) não vira correção");
        t.messages.last_mut().unwrap().verification = Some(reprovado);
        t.target = Target::Bot { id: "b".into(), name: "Bot".into() };
        assert_eq!(autofix_due(&t), None, "threads antigas de bot não têm verificação");
        let prompt = crate::sessions::autofix_prompt(&"x".repeat(9000));
        assert!(prompt.contains("reprovou") && prompt.chars().count() < 4500, "motivo cortado");
    }

    #[test]
    fn titulo_vem_da_primeira_linha_com_texto() {
        assert_eq!(title_from("\n\n  # Revise o README  \nresto"), "Revise o README");
        assert_eq!(title_from(""), "Nova thread");
        let long = "a".repeat(80);
        assert_eq!(title_from(&long).chars().count(), 60);
        assert!(title_from(&long).ends_with('…'));
    }

    #[test]
    fn prompt_leva_a_nota_com_fonte_e_projeto() {
        assert_eq!(prompt("  oi  ", None, "rizoma"), "oi");
        let context = Context {
            title: "Decisões".into(),
            source: "Rizoma / 03-projetos/rizoma/decisoes.md, linhas 1–9".into(),
            text: "O piloto testa a retomada.".into(),
        };
        let text = prompt("Proponha o próximo passo.", Some(&context), "rizoma");
        assert!(text.starts_with("Proponha o próximo passo.\n\nContexto: Decisões\n"));
        assert!(text.contains("Fonte: Rizoma / 03-projetos/rizoma/decisoes.md"));
        assert!(text.contains("Projeto no AI Memory: rizoma"));
        assert!(text.ends_with("O piloto testa a retomada."));
        let big = Context { text: "é".repeat(8000), ..context };
        assert!(prompt("x", Some(&big), "p").contains("[Trecho limitado"));
    }

    #[test]
    fn varios_contextos_e_mencoes_vao_no_envelope() {
        let a = Context { title: "Decisões".into(), source: "Rizoma / decisoes.md".into(), text: "Usar Rust.".into() };
        let b = Context { title: "README".into(), source: "C:/proj/README.md".into(), text: "x".repeat(9000) };
        let text = prompt_with("Revise.", &[a.clone(), b], &["src/main.rs".into()], "rizoma");
        assert!(text.starts_with("Revise.

Arquivos mencionados"));
        assert!(text.contains("- src/main.rs"));
        assert!(text.contains("<nota titulo=\"Decisões\" fonte=\"Rizoma / decisoes.md\">
Usar Rust.
</nota>"));
        assert!(text.contains("[Trecho limitado"), "a nota grande é cortada");
        assert!(text.ends_with("</contexto>"));
        assert_eq!(prompt_with("Só.", &[a.clone()], &[], "p"), prompt("Só.", Some(&a), "p"), "um contexto só continua no formato antigo");
        assert_eq!(prompt_with(" oi ", &[], &[], "p"), "oi");
    }

    #[test]
    fn thread_antiga_sem_os_campos_novos_continua_abrindo() {
        let raw = r#"{"id":"t","title":"t","target":{"kind":"cli","label":"Claude Code"},"messages":[{"role":"agent","text":"ok","ok":true}]}"#;
        let thread: Thread = serde_json::from_str(raw).unwrap();
        assert_eq!(thread.account, "");
        assert_eq!(thread.messages[0].context_used, 0);
        assert!(thread.messages[0].todos.is_empty() && thread.messages[0].checkpoint.is_empty());
    }

    // Regressão v0.0.7: a mensagem na fila de uma thread fechada saía com o modelo e o acesso da thread aberta.
    #[test]
    fn fila_de_outra_thread_usa_as_configuracoes_dela() {
        let mut fechada = thread("a", "p", "x");
        fechada.access = "read".into();
        fechada.mode = "plan".into();
        fechada.model = "gpt-6.1-sol".into();
        let tela = TurnSettings { access: "full".into(), mode: "create".into(), effort: "max".into(), model: "claude-sonnet-5-5".into() };
        let s = turn_settings(false, tela.clone(), &fechada);
        assert_eq!(s, TurnSettings { access: "read".into(), mode: "plan".into(), effort: String::new(), model: "gpt-6.1-sol".into() });
        assert_eq!(turn_settings(true, tela.clone(), &fechada), tela, "a thread aberta usa o que está na tela");
        let mut t = thread("b", "p", "x");
        tela.apply(&mut t);
        assert!(t.edit && !t.plan && t.access_kind() == "full" && t.work_mode() == "create" && t.model == "claude-sonnet-5-5");
    }

    #[test]
    fn agrupa_por_projeto_do_mais_recente() {
        let threads = vec![
            thread("a", "rizoma", "2026-11-17 10:00:00"),
            thread("b", "sett", "2026-11-18 09:00:00"),
            thread("c", "rizoma", "2026-11-18 08:00:00"),
        ];
        let groups = by_project(&threads);
        assert_eq!(groups, vec![("sett".into(), vec![1]), ("rizoma".into(), vec![2, 0])]);
    }

    #[test]
    fn fixadas_sobem_no_projeto_e_arquivadas_saem_da_lista() {
        let mut threads = vec![thread("a", "p", "2026-11-18 09:00:00"), thread("b", "p", "2026-11-18 10:00:00"), thread("c", "p", "2026-11-18 11:00:00"), thread("d", "q", "2026-11-18 12:00:00")];
        threads[0].pinned = true;
        threads[2].archived = true;
        let groups = by_project(&threads);
        assert_eq!(groups, vec![("q".into(), vec![3]), ("p".into(), vec![0, 1])], "fixada primeiro; arquivada fora; o projeto mais recente continua primeiro");
        assert_eq!(archived_list(&threads), vec![2]);
        let raw = serde_json::to_string(&threads[1]).unwrap();
        assert!(!raw.contains("pinned") && !raw.contains("archived") && !raw.contains("forked_from"), "campos novos não pesam no arquivo");
        let velha: Thread = serde_json::from_str(r#"{"id":"t","title":"t","target":{"kind":"cli","label":"Claude Code"}}"#).unwrap();
        assert!(!velha.pinned && !velha.archived && velha.forked_from.is_empty());
    }

    #[test]
    fn bifurcar_leva_o_historico_ate_a_mensagem_sem_a_sessao_do_original() {
        let mut t = thread("orig", "p", "2026-11-18 09:00:00");
        t.session = Some("sessao-1".into());
        t.pinned = true;
        t.watch_pr = "https://github.com/x/y/pull/1".into();
        t.queue.push(Queued { text: "depois".into(), ..Default::default() });
        for (role, text) in [(Role::User, "Faça o menu"), (Role::Agent, "Menu feito"), (Role::User, "Agora o rodapé"), (Role::Agent, "Rodapé feito")] {
            t.messages.push(Message { role, text: text.into(), ok: Some(true), ..Default::default() });
        }
        let fork = t.fork_at(1, "novo".into(), "2026-11-19 09:30:00").unwrap();
        assert_eq!(fork.id, "novo");
        assert_eq!(fork.forked_from, "orig");
        assert_eq!(fork.title, "orig (bifurcada)");
        assert_eq!(fork.messages.len(), 3, "duas mensagens e a nota");
        assert_eq!(fork.messages[1].text, "Menu feito");
        assert_eq!(fork.messages[2].role, Role::Note);
        assert!(fork.session.is_none() && fork.queue.is_empty() && fork.watch_pr.is_empty() && !fork.pinned);
        assert!(fork.notice_next.contains("Faça o menu") && fork.notice_next.contains("Menu feito") && !fork.notice_next.contains("rodapé"));
        assert_eq!(t.messages.len(), 4, "o original não muda");
        assert_eq!(t.session.as_deref(), Some("sessao-1"));
        assert_eq!(fork.fork_at(0, "n2".into(), "x").unwrap().title, "orig (bifurcada)", "não empilha o sufixo");
        assert!(t.fork_at(9, "x".into(), "x").is_none());
        t.messages.push(Message { role: Role::Agent, ok: None, ..Default::default() });
        assert!(t.fork_at(4, "x".into(), "x").is_none(), "turno em andamento não bifurca");
    }

    #[test]
    fn estado_da_thread_pela_ultima_mensagem() {
        let mut t = thread("a", "p", "x");
        assert!(!t.running());
        t.messages.push(Message { role: Role::User, text: "oi".into(), ok: Some(true), ..Default::default() });
        t.messages.push(Message { role: Role::Agent, ok: None, ..Default::default() });
        assert!(t.running());
        t.messages.last_mut().unwrap().ok = Some(false);
        assert!(!t.running() && t.failed());
    }

    #[test]
    fn threads_sao_gravadas_e_lidas_de_volta() {
        let dir = std::env::temp_dir().join(format!("rizoma-threads-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("harness-threads.json");
        assert!(load(&file).is_empty(), "sem arquivo, lista vazia");
        let mut t = thread("a", "rizoma", "2026-11-18 09:00:00");
        t.target = Target::Bot { id: "agent-1".into(), name: "Sett".into() };
        t.session = Some("sessao-1".into());
        t.messages.push(Message { role: Role::Agent, text: "pronto".into(), diff: "+linha".into(), ok: Some(true), ..Default::default() });
        save(&file, &[t.clone()]).unwrap();
        assert_eq!(load(&file), vec![t]);
        assert!(!file.with_extension("tmp").exists());
        fs::write(&file, "{quebrado").unwrap();
        assert!(load(&file).is_empty(), "arquivo corrompido não derruba o app");
        let _ = fs::remove_dir_all(&dir);
    }
}
