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
mod tests {
    use super::*;

    // orchestrationTiming.test.ts: formatDuration
    #[test]
    fn duracao_igual_ao_formatduration_do_t3code() {
        for (ms, esperado) in [
            (59_000, "59s"),
            (59_500, "1m 0s"),
            (60_000, "1m 0s"),
            (720_000, "12m 0s"),
            (736_000, "12m 16s"),
            (3_600_000, "1h"),
            (3_660_000, "1h 1m 0s"),
            (850, "850ms"),
            (0, "1ms"),
            (4_250, "4.3s"),
            (4_000, "4s"),
        ] {
            assert_eq!(duration_label(ms), esperado, "{ms}");
        }
    }

    #[test]
    fn cronometro_de_trabalho_com_minutos_e_horas_em_dois_digitos() {
        assert_eq!(elapsed_label(0), "0s");
        assert_eq!(elapsed_label(42), "42s");
        assert_eq!(elapsed_label(65), "1m 05s");
        assert_eq!(elapsed_label(3_720), "1h 02m");
    }

    #[test]
    fn tempo_relativo_curto_em_portugues() {
        let agora = 10 * DAY_MS;
        assert_eq!(relative_time(agora, agora - 59_000), "agora");
        assert_eq!(relative_time(agora, agora + 5_000), "agora");
        assert_eq!(relative_time(agora, agora - 5 * MINUTE_MS), "5min");
        assert_eq!(relative_time(agora, agora - 2 * HOUR_MS - 10), "2h");
        assert_eq!(relative_time(agora, agora - 3 * DAY_MS), "3d");
    }

    #[test]
    fn proxima_mudanca_do_tempo_relativo() {
        let entao = 1_000_000;
        assert_eq!(relative_refresh_ms(entao + 10_000, entao), 50_000);
        assert_eq!(relative_refresh_ms(entao + 90 * MINUTE_MS, entao), 30 * MINUTE_MS);
        assert_eq!(relative_refresh_ms(entao + 3 * DAY_MS, entao), DAY_MS);
    }

    #[test]
    fn programa_do_comando_pula_cd_atribuicao_e_caminho() {
        assert_eq!(command_program("cd repo && git status --short").as_deref(), Some("git"));
        assert_eq!(command_program("\"C:\\Program Files\\Git\\cmd\\git.exe\" diff").as_deref(), Some("git"));
        assert_eq!(command_program("& 'C:\\tools\\node.exe' build.js").as_deref(), Some("node"));
        assert_eq!(command_program("$nota = Join-Path (Get-Location) 'nota.txt'").as_deref(), Some("Join-Path"));
        assert_eq!(command_program("Get-Content README.md | Select-Object -First 5").as_deref(), Some("Get-Content"));
        assert_eq!(command_program("FOO=1 BAR=2 npm test").as_deref(), Some("npm"));
        assert_eq!(command_program("[System.IO.File]::WriteAllText('a', 'b')"), None);
        assert_eq!(command_program(""), None);
    }

    #[test]
    fn titulo_curto_de_cada_ferramenta_dos_quatro_provedores() {
        let casos = [
            ("Bash", "cd x && cargo test", false, StepKind::Command, "Rodou cargo"),
            ("Comando", "npm run build", true, StepKind::Command, "Rodando npm"),
            ("shell", "[IO.File]::Exists('a')", false, StepKind::Command, "Rodou comando"),
            ("Read", "C:\\proj\\src\\main.rs", false, StepKind::Read, "Leu main.rs"),
            ("read_file", "nota.txt", true, StepKind::Read, "Lendo nota.txt"),
            ("Write", "C:\\proj\\nota.txt", false, StepKind::Edit, "Criou nota.txt"),
            ("write_file", "nota.txt", false, StepKind::Edit, "Criou nota.txt"),
            ("Edit", "src/a.rs", false, StepKind::Edit, "Editou a.rs"),
            ("apply_patch", "src/a.rs", false, StepKind::Edit, "Editou a.rs"),
            ("Grep", "fn main", false, StepKind::Search, "Buscou fn main"),
            ("glob", "**/*.rs", false, StepKind::Search, "Buscou **/*.rs"),
            ("WebSearch", "preço do dólar", false, StepKind::Web, "Pesquisou na web: preço do dólar"),
            ("Busca na web", "", false, StepKind::Web, "Pesquisou na web"),
            ("WebFetch", "https://exemplo.com/a?b=1", false, StepKind::Web, "Abriu exemplo.com"),
            ("Task", "revisar", false, StepKind::Delegate, "Delegou a um subagente"),
            ("TodoWrite", "", false, StepKind::Plan, "Atualizou as tarefas"),
            ("tool_search", "{}", false, StepKind::Other, "Procurou ferramentas"),
            ("Negado: Write", "nota.txt", false, StepKind::Denied, "Negado: Write"),
            ("rizoma-local/memory_get", "", false, StepKind::Other, "Memory get"),
        ];
        for (nome, detalhe, ativo, tipo, titulo) in casos {
            assert_eq!(step_title(nome, detalhe, ativo), (tipo, titulo.to_string()), "{nome}");
        }
    }

    fn ev(at: u64, e: Event) -> (u64, Event) {
        (at, e)
    }

    #[test]
    fn turno_so_com_resposta_nao_tem_grupo_de_trabalho() {
        let turno = build_turn(
            1_000,
            &[
                ev(1_100, Event::Started { session_id: "s1".into() }),
                ev(1_200, Event::Text("o".into())),
                ev(1_300, Event::Text("k".into())),
                ev(1_400, Event::Usage { input_tokens: 10, output_tokens: 2, cost_usd: Some(0.01), details: None }),
                ev(1_500, Event::Done { ok: true, summary: "ok".into() }),
            ],
        );
        assert_eq!(turno.answer, "ok");
        assert_eq!(turno.work, None);
        assert_eq!(turno.work_label(9_999), None);
        assert_eq!(turno.session_id.as_deref(), Some("s1"));
        assert_eq!(turno.usage, Usage { input_tokens: 10, output_tokens: 2, cost_usd: Some(0.01) });
        assert_eq!(turno.outcome, Outcome::Done { ok: true, summary: "ok".into() });
    }

    // a sequência real do Codex criando nota.txt (comentário, comando, arquivo, resposta)
    #[test]
    fn trabalho_antes_da_resposta_vira_grupo_recolhivel_com_comentarios() {
        let turno = build_turn(
            0,
            &[
                ev(500, Event::Started { session_id: "t".into() }),
                ev(4_000, Event::Text("Vou criar `nota.txt`.".into())),
                ev(5_000, Event::Tool { name: "Comando".into(), detail: "$nota = Join-Path (Get-Location) 'nota.txt'".into(), output: String::new(), truncated: false }),
                ev(6_000, Event::FileChange { path: "C:\\proj\\nota.txt".into() }),
                ev(7_000, Event::Tool { name: "Read".into(), detail: "C:\\proj\\nota.txt".into(), output: String::new(), truncated: false }),
                ev(40_000, Event::Text("\n\nfeito".into())),
                ev(42_000, Event::Done { ok: true, summary: "feito".into() }),
            ],
        );
        assert_eq!(turno.answer, "feito");
        let work = turno.work.as_ref().unwrap();
        let titulos: Vec<(StepKind, &str)> = work.steps.iter().map(|s| (s.kind, s.title.as_str())).collect();
        assert_eq!(
            titulos,
            vec![(StepKind::Note, "Vou criar `nota.txt`."), (StepKind::Command, "Rodou Join-Path"), (StepKind::Read, "Leu nota.txt")]
        );
        assert_eq!(work.steps[1].files, vec!["C:\\proj\\nota.txt".to_string()]);
        assert_eq!(turno.files, vec!["C:\\proj\\nota.txt".to_string()]);
        assert_eq!(turno.work_label(99_000).as_deref(), Some("Trabalhou por 42s · 2 passos"));
    }

    #[test]
    fn rotulo_do_grupo_enquanto_trabalha_cancelado_e_com_falha() {
        let base = vec![ev(1_000, Event::Tool { name: "Bash".into(), detail: "cargo build".into(), output: String::new(), truncated: false })];
        let rodando = build_turn(0, &base);
        assert_eq!(rodando.work_label(12_400).as_deref(), Some("Trabalhando há 12s · 1 passo"));
        assert_eq!(rodando.live_step().map(|s| s.title.as_str()), Some("Rodou cargo"));

        let mut cancelado = base.clone();
        cancelado.push(ev(9_000, Event::Done { ok: false, summary: CANCELLED.into() }));
        let cancelado = build_turn(0, &cancelado);
        assert_eq!(cancelado.outcome, Outcome::Cancelled);
        assert_eq!(cancelado.work_label(99_000).as_deref(), Some("Você parou depois de 9s"));
        assert_eq!(cancelado.live_step(), None);

        let mut falhou = base;
        falhou.push(ev(3_000, Event::Error("limite".into())));
        falhou.push(ev(3_000, Event::Done { ok: false, summary: "limite".into() }));
        let falhou = build_turn(0, &falhou);
        assert_eq!(falhou.errors, vec!["limite".to_string()]);
        assert_eq!(falhou.work_label(99_000).as_deref(), Some("Falhou depois de 3s · 1 passo"));
    }

    #[test]
    fn arquivo_alterado_sem_passo_de_edicao_vira_passo_proprio() {
        let turno = build_turn(
            0,
            &[
                ev(1, Event::Text("Editando.".into())),
                ev(2, Event::FileChange { path: "src/a.rs".into() }),
                ev(3, Event::FileChange { path: "src/a.rs".into() }),
            ],
        );
        let work = turno.work.unwrap();
        assert_eq!(work.steps.len(), 2);
        assert_eq!(work.steps[1].title, "Alterou a.rs");
        assert_eq!(turno.files, vec!["src/a.rs".to_string()]);
    }

    fn entrada(running: bool, last_ok: Option<bool>, completed: Option<u64>, visited: Option<u64>) -> StatusInput {
        StatusInput { running, needs_input: false, last_ok, last_error: None, completed_ms: completed, visited_ms: visited }
    }

    #[test]
    fn estado_da_thread_segue_a_prioridade_do_t3code() {
        let mut pedindo = entrada(true, None, None, None);
        pedindo.needs_input = true;
        assert_eq!(thread_status(&pedindo), ThreadStatus::NeedsAttention);
        assert_eq!(thread_status(&entrada(true, Some(true), None, None)), ThreadStatus::Working);
        assert_eq!(thread_status(&entrada(false, Some(true), Some(20), Some(10))), ThreadStatus::Done);
        assert_eq!(thread_status(&entrada(false, Some(true), Some(20), Some(30))), ThreadStatus::Idle, "já vista");
        assert_eq!(thread_status(&entrada(false, Some(true), Some(20), None)), ThreadStatus::Idle, "sem visita não é não lida");
        assert_eq!(thread_status(&entrada(false, Some(false), Some(20), Some(10))), ThreadStatus::Error);
        assert_eq!(thread_status(&entrada(false, Some(false), Some(20), Some(30))), ThreadStatus::Idle, "falha já vista assenta");
        let mut limite = entrada(false, Some(false), Some(20), Some(30));
        limite.last_error = Some("You've hit your usage limit.".into());
        assert_eq!(thread_status(&limite), ThreadStatus::Limited);
        assert_eq!(ThreadStatus::NeedsAttention.label(), "Precisa de você");
        assert!(ThreadStatus::Working.pulses());
    }

    #[test]
    fn ponto_da_pasta_mostra_o_estado_mais_urgente() {
        use ThreadStatus::*;
        assert_eq!(folder_dot(&[Working, Done, Limited]), Some(FolderDot::Attention));
        assert_eq!(folder_dot(&[Working, Error, Done]), Some(FolderDot::Failed));
        assert_eq!(folder_dot(&[Working, Done]), Some(FolderDot::Unread));
        assert_eq!(folder_dot(&[Idle, Working]), Some(FolderDot::Working));
        assert_eq!(folder_dot(&[Idle]), None);
    }

    #[test]
    fn thread_anterior_e_seguinte_sem_dar_a_volta() {
        let ids = ["a", "b", "c"];
        assert_eq!(adjacent(&ids, None, true), Some("a"));
        assert_eq!(adjacent(&ids, None, false), Some("c"));
        assert_eq!(adjacent(&ids, Some(&"b"), true), Some("c"));
        assert_eq!(adjacent(&ids, Some(&"b"), false), Some("a"));
        assert_eq!(adjacent(&ids, Some(&"c"), true), None);
        assert_eq!(adjacent(&ids, Some(&"a"), false), None);
        assert_eq!(adjacent(&ids, Some(&"x"), true), None);
        assert_eq!(adjacent::<&str>(&[], None, true), None);
    }

    #[test]
    fn threads_agrupadas_por_projeto_pela_atividade_mais_recente() {
        let threads = [("Rizoma", 10), ("Sett", 50), ("Rizoma", 70), ("alfa", 5), ("Beta", 5)];
        let grupos = group_by_project(&threads, |t| t.0, |t| t.1);
        let resumo: Vec<(&str, Vec<usize>)> = grupos.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        assert_eq!(resumo, vec![("Rizoma", vec![2, 0]), ("Sett", vec![1]), ("alfa", vec![3]), ("Beta", vec![4])]);
    }

    #[test]
    fn limite_de_uso_reconhecido_nas_mensagens_dos_provedores() {
        assert!(is_usage_limit("You've hit your usage limit."));
        assert!(is_usage_limit("Billing or credits exhausted: HTTP 403"));
        assert!(!is_usage_limit("Agent not found"));
    }
}
