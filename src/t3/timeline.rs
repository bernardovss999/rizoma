//! Linha do tempo de um turno, como no t3code: os passos do agente (comandos, leituras, edições, comentários) ficam
//! num "grupo de trabalho" recolhível ("Trabalhou por 42s · 6 passos") e a resposta final fica à mostra. Também:
//! tempos ("42s", "1m 05s", "5min"), estado de cada thread na barra lateral, ordem das threads por projeto e o título
//! curto de cada ferramenta ("Rodou git", "Leu main.rs").
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem:
//! - `apps/web/src/components/chat/MessagesTimeline.logic.ts` (o turno recolhido em "Worked for {duration}" / "You
//!   stopped after {duration}", `workEntryDisplayLabel`, `liveWorkEntryLabel`: "Running {program}" / "Ran {program}");
//! - `packages/shared/src/orchestrationTimingCopy.ts` e `orchestrationTiming.test.ts` (`formatDuration`);
//! - `apps/web/src/components/chat/AgentElapsed.tsx` (`formatElapsedSeconds`);
//! - `apps/web/src/timestampFormat.ts` (`formatRelativeElapsed`, `msUntilRelativeTimeChange`);
//! - `apps/web/src/components/Sidebar.logic.ts` (`resolveSidebarThreadStatus`, `resolveThreadStatusPill`,
//!   `hasUnseenCompletion`, `resolveSidebarRowStatus`, `resolveSidebarFolderDot`, `resolveAdjacentThreadId`,
//!   `sortLogicalProjectsForSidebar`);
//! - `packages/client-runtime/src/work-log/commandLabel.ts` e `presentation.ts` (`commandProgramName`,
//!   `toolGroupAction`), `apps/web/src/components/ThreadCommandSubtitle.tsx`.
//! Os textos foram traduzidos para o português; a classificação das ferramentas foi refeita para os nomes que Claude
//! Code, Codex, OpenCode e Hermes mandam no `sessions.rs`.

use crate::sessions::{CANCELLED, Event};

// ---------------------------------------------------------------------------------------------------------------------
// Tempos
// ---------------------------------------------------------------------------------------------------------------------

/// `formatDuration` do t3code: `850ms`, `4.2s`, `59s`, `12m 16s`, `1h`, `1h 1m 0s`.
pub fn duration_label(ms: u64) -> String {
    if ms < 1_000 {
        return format!("{}ms", ms.max(1));
    }
    if ms < 10_000 {
        let tenths = (ms as f64 / 100.0).round() / 10.0;
        let text = format!("{tenths:.1}");
        return format!("{}s", text.strip_suffix(".0").unwrap_or(&text));
    }
    let total = (ms as f64 / 1_000.0).round() as u64;
    // a unidade é escolhida depois de arredondar: 59,5 s nunca vira "60s"
    if total < 60 {
        return format!("{total}s");
    }
    let (hours, minutes, seconds) = (total / 3_600, (total % 3_600) / 60, total % 60);
    if hours == 0 {
        format!("{minutes}m {seconds}s")
    } else if minutes > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else if seconds > 0 {
        format!("{hours}h {seconds}s")
    } else {
        format!("{hours}h")
    }
}

/// Cronômetro de quem está trabalhando (`formatElapsedSeconds` do t3code): `42s`, `1m 05s`, `1h 02m`.
pub fn elapsed_label(seconds: u64) -> String {
    let minutes = seconds / 60;
    if minutes == 0 {
        return format!("{seconds}s");
    }
    let hours = minutes / 60;
    if hours == 0 {
        format!("{minutes}m {:02}s", seconds % 60)
    } else {
        format!("{hours}h {:02}m", minutes % 60)
    }
}

const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 3_600_000;
const DAY_MS: u64 = 86_400_000;

/// Tempo relativo curto da barra lateral: `agora`, `5min`, `2h`, `3d`. Datas no futuro contam como `agora`.
pub fn relative_time(now_ms: u64, then_ms: u64) -> String {
    let elapsed = now_ms.saturating_sub(then_ms);
    if elapsed < MINUTE_MS {
        "agora".into()
    } else if elapsed < HOUR_MS {
        format!("{}min", elapsed / MINUTE_MS)
    } else if elapsed < DAY_MS {
        format!("{}h", elapsed / HOUR_MS)
    } else {
        format!("{}d", elapsed / DAY_MS)
    }
}

/// Daqui a quanto o rótulo de `relative_time` muda (para agendar o próximo repaint). No máximo um dia.
pub fn relative_refresh_ms(now_ms: u64, then_ms: u64) -> u64 {
    let elapsed = now_ms.saturating_sub(then_ms);
    let unit = if elapsed < HOUR_MS {
        MINUTE_MS
    } else if elapsed < DAY_MS {
        HOUR_MS
    } else {
        DAY_MS
    };
    let next = then_ms + (elapsed / unit + 1) * unit;
    (next - now_ms.max(then_ms)).min(DAY_MS)
}

fn passos(n: usize) -> String {
    if n == 1 { "1 passo".into() } else { format!("{n} passos") }
}

// ---------------------------------------------------------------------------------------------------------------------
// Título de cada ferramenta
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Command,
    Read,
    Edit,
    Search,
    Web,
    Delegate,
    Plan,
    Denied,
    /// Comentário do agente entre um passo e outro.
    Note,
    Other,
}

fn base_name(path: &str) -> &str {
    let trimmed = path.trim().trim_end_matches(['/', '\\']);
    trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed)
}

/// Primeira palavra do comando, respeitando aspas: (palavra sem aspas, resto, veio entre aspas).
fn next_token(text: &str) -> Option<(&str, &str, bool)> {
    let text = text.trim_start();
    let first = text.chars().next()?;
    if first == '"' || first == '\'' {
        return Some(match text[1..].find(first) {
            Some(i) => (&text[1..i + 1], &text[i + 2..], true),
            None => (&text[1..], "", true),
        });
    }
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    Some((&text[..end], &text[end..], false))
}

/// O programa que um comando roda (`commandProgramName` do t3code, simplificado): pula `cd`, atribuições de
/// variável e o operador `&` do PowerShell; tira pasta e `.exe`. `None` quando é uma expressão (`[IO.File]::…`).
pub fn command_program(command: &str) -> Option<String> {
    const PULAR: [&str; 7] = ["cd", "set-location", "push-location", "pop-location", "pushd", "popd", "sl"];
    for segment in command.split(['\n', ';', '|']).flat_map(|s| s.split("&&")).map(str::trim).filter(|s| !s.is_empty()) {
        let mut rest = segment;
        // `$x = Programa args` (PowerShell) ou `FOO=1 programa` (sh)
        if rest.starts_with('$') {
            match rest.split_once('=') {
                Some((nome, valor)) if !nome.trim().contains(' ') => rest = valor.trim(),
                _ => continue,
            }
        }
        let first = loop {
            let (token, after, quoted) = next_token(rest)?;
            rest = after;
            // `&` do PowerShell e `VAR=valor` antes do programa
            if !quoted && (token == "&" || (token.contains('=') && !token.starts_with(['-', '$']))) {
                continue;
            }
            break token;
        };
        if first.is_empty() || first.starts_with(['[', '(', '$', '{', '@']) {
            return None;
        }
        let name = base_name(first);
        let lower = name.to_lowercase();
        if PULAR.contains(&lower.as_str()) {
            continue;
        }
        for ext in [".exe", ".cmd", ".bat", ".ps1"] {
            if lower.ends_with(ext) {
                return Some(lower[..lower.len() - ext.len()].to_string());
            }
        }
        // cmdlets do PowerShell guardam a grafia (Get-Content)
        return Some(if name.contains('-') { name.to_string() } else { lower });
    }
    None
}

fn short(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let mut cut: String = flat.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

fn host(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or(rest).to_string()
}

/// Tipo e título curto de uma chamada de ferramenta. `active` = ainda rodando (gerúndio).
pub fn step_title(name: &str, detail: &str, active: bool) -> (StepKind, String) {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    let alvo = base_name(detail);
    let verbo = |agora: &str, feito: &str| if active { agora.to_string() } else { feito.to_string() };
    if let Some(tool) = name.strip_prefix("Negado: ") {
        return (StepKind::Denied, format!("Negado: {tool}"));
    }
    // Passos do próprio Rizoma: o texto é o título (antes das buscas por palavra, que o confundiriam).
    if n == "gancho" || n == "aviso" {
        let q = short(detail, 90);
        let rotulo = if n == "gancho" { "Gancho" } else { "Aviso" };
        return (StepKind::Other, if q.is_empty() { format!("{rotulo} do agente") } else { format!("{rotulo}: {q}") });
    }
    if has(&["tool_search"]) {
        return (StepKind::Other, verbo("Procurando ferramentas", "Procurou ferramentas"));
    }
    if (has(&["web"]) && has(&["search"])) || n == "busca na web" {
        let q = short(detail, 60);
        let v = verbo("Pesquisando na web", "Pesquisou na web");
        return (StepKind::Web, if q.is_empty() { v } else { format!("{v}: {q}") });
    }
    if has(&["fetch", "browser", "navigate"]) {
        let v = verbo("Abrindo", "Abriu");
        return (StepKind::Web, if detail.trim().is_empty() { format!("{v} página") } else { format!("{v} {}", host(detail)) });
    }
    if has(&["bash", "powershell", "shell", "comando", "command", "terminal", "exec"]) {
        return (
            StepKind::Command,
            match command_program(detail) {
                Some(p) => format!("{} {p}", verbo("Rodando", "Rodou")),
                None => verbo("Rodando comando", "Rodou comando"),
            },
        );
    }
    if has(&["todo"]) {
        return (StepKind::Plan, verbo("Atualizando as tarefas", "Atualizou as tarefas"));
    }
    if has(&["write", "create"]) {
        return (StepKind::Edit, format!("{} {alvo}", verbo("Criando", "Criou")).trim_end().to_string());
    }
    if has(&["edit", "patch", "replace"]) {
        return (StepKind::Edit, format!("{} {alvo}", verbo("Editando", "Editou")).trim_end().to_string());
    }
    if has(&["read", "view"]) || n == "cat" {
        return (StepKind::Read, format!("{} {alvo}", verbo("Lendo", "Leu")).trim_end().to_string());
    }
    if has(&["grep", "glob", "search", "find", "list", "ls"]) {
        let q = short(detail, 60);
        let v = verbo("Buscando", "Buscou");
        return (StepKind::Search, if q.is_empty() { v } else { format!("{v} {q}") });
    }
    if has(&["task", "agent", "delegat"]) {
        return (StepKind::Delegate, verbo("Delegando a um subagente", "Delegou a um subagente"));
    }
    // ferramenta de MCP (`servidor/ferramenta`) ou desconhecida: o próprio nome
    let label = name.rsplit('/').next().unwrap_or(name).replace('_', " ");
    let mut chars = label.chars();
    let title = match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Ferramenta".into(),
    };
    (StepKind::Other, title)
}

// ---------------------------------------------------------------------------------------------------------------------
// Turno
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub kind: StepKind,
    pub title: String,
    /// Comando, caminho ou texto completo (o comentário inteiro, no caso de `Note`).
    pub detail: String,
    pub at_ms: u64,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkGroup {
    pub steps: Vec<Step>,
    pub started_ms: u64,
    pub ended_ms: u64,
}

impl WorkGroup {
    /// Passos que contam no rótulo (comentários do agente não contam).
    pub fn step_count(&self) -> usize {
        self.steps.iter().filter(|s| s.kind != StepKind::Note).count()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Running,
    Done { ok: bool, summary: String },
    Cancelled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub session_id: Option<String>,
    /// O trabalho antes da resposta final, recolhível. `None` quando o agente só respondeu.
    pub work: Option<WorkGroup>,
    /// A resposta: o texto depois do último passo.
    pub answer: String,
    pub files: Vec<String>,
    pub errors: Vec<String>,
    pub usage: Usage,
    pub outcome: Outcome,
    pub sent_ms: u64,
    pub last_ms: u64,
}

impl Turn {
    pub fn live(&self) -> bool {
        self.outcome == Outcome::Running
    }

    /// Duração do turno: até agora, se ainda roda; até o último evento, se terminou.
    pub fn elapsed_ms(&self, now_ms: u64) -> u64 {
        let end = if self.live() { now_ms } else { self.last_ms };
        end.saturating_sub(self.sent_ms)
    }

    /// O rótulo do grupo recolhido: "Trabalhando há 12s · 3 passos", "Trabalhou por 42s · 6 passos",
    /// "Você parou depois de 9s", "Falhou depois de 3s · 1 passo".
    pub fn work_label(&self, now_ms: u64) -> Option<String> {
        let work = self.work.as_ref()?;
        let n = passos(work.step_count());
        let ms = self.elapsed_ms(now_ms);
        Some(match &self.outcome {
            Outcome::Running => format!("Trabalhando há {} · {n}", elapsed_label(ms / 1000)),
            Outcome::Cancelled => format!("Você parou depois de {}", duration_label(ms)),
            Outcome::Done { ok: false, .. } => format!("Falhou depois de {} · {n}", duration_label(ms)),
            Outcome::Done { ok: true, .. } => format!("Trabalhou por {} · {n}", duration_label(ms)),
        })
    }

    /// O passo em andamento (o último, enquanto o turno roda e ainda não chegou texto depois dele).
    pub fn live_step(&self) -> Option<&Step> {
        if !self.live() || !self.answer.is_empty() {
            return None;
        }
        self.work.as_ref()?.steps.last().filter(|s| s.kind != StepKind::Note)
    }
}

/// Monta o turno a partir dos eventos de `sessions` com a hora em que chegaram (ms). `sent_ms` = quando o pedido
/// saiu. O texto até o último passo vira comentário dentro do grupo de trabalho; o que vem depois é a resposta.
pub fn build_turn(sent_ms: u64, events: &[(u64, Event)]) -> Turn {
    let mut steps: Vec<Step> = Vec::new();
    let mut pending_text = String::new();
    let mut pending_at = sent_ms;
    let mut files: Vec<String> = Vec::new();
    let mut turn = Turn {
        session_id: None,
        work: None,
        answer: String::new(),
        files: Vec::new(),
        errors: Vec::new(),
        usage: Usage::default(),
        outcome: Outcome::Running,
        sent_ms,
        last_ms: sent_ms,
    };
    let flush_note = |steps: &mut Vec<Step>, text: &mut String, at: u64| {
        let note = text.trim();
        if !note.is_empty() {
            steps.push(Step { kind: StepKind::Note, title: short(note, 80), detail: note.to_string(), at_ms: at, files: Vec::new() });
        }
        text.clear();
    };
    for (at, event) in events {
        turn.last_ms = turn.last_ms.max(*at);
        match event {
            Event::Started { session_id } => {
                turn.session_id.get_or_insert_with(|| session_id.clone());
            }
            // Raciocínio, limites, contexto e plano não viram passo: a tela mostra cada um no seu bloco.
            Event::Thinking(_) | Event::RateLimit { .. } | Event::Context { .. } | Event::Models(_) | Event::Todo(_) | Event::Question(_) | Event::Wake | Event::PromptSuggestion(_) | Event::FirstText(_) | Event::ToolFailure
            | Event::Verifying | Event::Verified(_) | Event::TurnDiff(_) | Event::SteerAccepted(_) | Event::SteerRejected(_) | Event::Notice(_) => {}
            // Subagentes têm cartão próprio (`subagentes.rs`); os passos deles não entram no grupo do agente principal.
            Event::Subagent { .. } | Event::SubagentStep { .. } | Event::SubagentDone { .. } => {}
            Event::Text(text) => {
                if pending_text.is_empty() {
                    pending_at = *at;
                }
                pending_text.push_str(text);
            }
            Event::Tool { name, detail, .. } => {
                flush_note(&mut steps, &mut pending_text, pending_at);
                let (kind, title) = step_title(name, detail, false);
                steps.push(Step { kind, title, detail: detail.clone(), at_ms: *at, files: Vec::new() });
            }
            Event::FileChange { path } => {
                if !files.contains(path) {
                    files.push(path.clone());
                }
                // o arquivo é do passo anterior quando ele é uma edição; senão vira um passo próprio
                let anterior = steps.last_mut().filter(|s| pending_text.trim().is_empty() && matches!(s.kind, StepKind::Edit | StepKind::Command | StepKind::Other));
                match anterior {
                    Some(step) => {
                        if !step.files.contains(path) {
                            step.files.push(path.clone());
                        }
                    }
                    None => {
                        flush_note(&mut steps, &mut pending_text, pending_at);
                        steps.push(Step {
                            kind: StepKind::Edit,
                            title: format!("Alterou {}", base_name(path)),
                            detail: path.clone(),
                            at_ms: *at,
                            files: vec![path.clone()],
                        });
                    }
                }
            }
            Event::Usage { input_tokens, output_tokens, cost_usd, .. } => {
                turn.usage.input_tokens += input_tokens;
                turn.usage.output_tokens += output_tokens;
                if let Some(c) = cost_usd {
                    turn.usage.cost_usd = Some(turn.usage.cost_usd.unwrap_or(0.0) + c);
                }
            }
            Event::Error(message) => turn.errors.push(message.clone()),
            Event::Done { ok, summary } => {
                turn.outcome = if !ok && summary == CANCELLED {
                    Outcome::Cancelled
                } else {
                    Outcome::Done { ok: *ok, summary: summary.clone() }
                };
            }
        }
    }
    turn.answer = pending_text.trim_start_matches(['\n', '\r']).to_string();
    if !steps.is_empty() {
        let started_ms = steps.first().map(|s| s.at_ms).unwrap_or(sent_ms);
        let ended_ms = steps.last().map(|s| s.at_ms).unwrap_or(started_ms);
        turn.work = Some(WorkGroup { steps, started_ms, ended_ms });
    }
    turn.files = files;
    turn
}

// ---------------------------------------------------------------------------------------------------------------------
// Threads na barra lateral
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThreadStatus {
    Working,
    /// Pede algo à pessoa (aprovação, resposta).
    NeedsAttention,
    /// Terminou e a pessoa ainda não viu.
    Done,
    /// Falhou e a pessoa ainda não viu.
    Error,
    /// Parou no limite de uso do provedor.
    Limited,
    Idle,
}

impl ThreadStatus {
    pub fn label(self) -> &'static str {
        match self {
            ThreadStatus::Working => "Trabalhando",
            ThreadStatus::NeedsAttention => "Precisa de você",
            ThreadStatus::Done => "Concluída",
            ThreadStatus::Error => "Falhou",
            ThreadStatus::Limited => "Limite de uso",
            ThreadStatus::Idle => "",
        }
    }

    /// Pisca enquanto trabalha (o `pulse` do t3code).
    pub fn pulses(self) -> bool {
        self == ThreadStatus::Working
    }
}

#[derive(Clone, Debug, Default)]
pub struct StatusInput {
    pub running: bool,
    pub needs_input: bool,
    /// Resultado do último turno (`None` se nunca rodou).
    pub last_ok: Option<bool>,
    pub last_error: Option<String>,
    pub completed_ms: Option<u64>,
    pub visited_ms: Option<u64>,
}

/// Mensagens de erro de limite de uso ou de crédito dos provedores.
pub fn is_usage_limit(message: &str) -> bool {
    let m = message.to_lowercase();
    ["usage limit", "rate limit", "limite de uso", "credits exhausted", "credits", "quota", "hit your limit", "billing"]
        .iter()
        .any(|k| m.contains(k))
}

/// `hasUnseenCompletion` do t3code: terminou depois da última visita. Sem visita registrada, não conta.
pub fn has_unseen_completion(input: &StatusInput) -> bool {
    match (input.completed_ms, input.visited_ms) {
        (Some(done), Some(seen)) => done > seen,
        _ => false,
    }
}

/// `resolveSidebarRowStatus` do t3code: pedido pendente, trabalhando, limite, falha não vista, conclusão não vista.
pub fn thread_status(input: &StatusInput) -> ThreadStatus {
    if input.needs_input {
        return ThreadStatus::NeedsAttention;
    }
    if input.running {
        return ThreadStatus::Working;
    }
    match input.last_ok {
        Some(false) => {
            if input.last_error.as_deref().is_some_and(is_usage_limit) {
                ThreadStatus::Limited
            } else if input.visited_ms.is_none() || has_unseen_completion(input) {
                // uma falha que a pessoa já abriu volta ao normal
                ThreadStatus::Error
            } else {
                ThreadStatus::Idle
            }
        }
        Some(true) if has_unseen_completion(input) => ThreadStatus::Done,
        _ => ThreadStatus::Idle,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderDot {
    Attention,
    Failed,
    Unread,
    Working,
}

/// O ponto numa pasta de projeto fechada: o estado mais urgente entre as threads escondidas.
pub fn folder_dot(statuses: &[ThreadStatus]) -> Option<FolderDot> {
    let has = |s: ThreadStatus| statuses.contains(&s);
    if has(ThreadStatus::NeedsAttention) || has(ThreadStatus::Limited) {
        Some(FolderDot::Attention)
    } else if has(ThreadStatus::Error) {
        Some(FolderDot::Failed)
    } else if has(ThreadStatus::Done) {
        Some(FolderDot::Unread)
    } else if has(ThreadStatus::Working) {
        Some(FolderDot::Working)
    } else {
        None
    }
}

/// Thread anterior ou seguinte (`resolveAdjacentThreadId`): sem thread aberta, a seguinte é a primeira e a anterior a
/// última; nas pontas não dá a volta.
pub fn adjacent<T: PartialEq + Clone>(ids: &[T], current: Option<&T>, forward: bool) -> Option<T> {
    let Some(current) = current else {
        return if forward { ids.first().cloned() } else { ids.last().cloned() };
    };
    let i = ids.iter().position(|id| id == current)?;
    if forward { ids.get(i + 1).cloned() } else { i.checked_sub(1).and_then(|j| ids.get(j).cloned()) }
}

/// Threads agrupadas por projeto: o projeto com atividade mais recente primeiro (empate pelo nome), e dentro dele a
/// thread mais recente primeiro. Devolve os índices de `threads`.
pub fn group_by_project<T>(threads: &[T], project: impl Fn(&T) -> &str, activity_ms: impl Fn(&T) -> u64) -> Vec<(String, Vec<usize>)> {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, thread) in threads.iter().enumerate() {
        let key = project(thread);
        match groups.iter_mut().find(|(k, _)| k == key) {
            Some((_, list)) => list.push(i),
            None => groups.push((key.to_string(), vec![i])),
        }
    }
    for (_, list) in &mut groups {
        list.sort_by(|a, b| activity_ms(&threads[*b]).cmp(&activity_ms(&threads[*a])));
    }
    let latest = |list: &[usize]| list.iter().map(|i| activity_ms(&threads[*i])).max().unwrap_or(0);
    groups.sort_by(|(ka, la), (kb, lb)| latest(lb).cmp(&latest(la)).then_with(|| ka.to_lowercase().cmp(&kb.to_lowercase())));
    groups
}

#[cfg(test)]
mod tests;
