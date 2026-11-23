//! Navegação do t3code sem interface: histórico voltar/avançar, reabrir a visão fechada, seleção múltipla, salto por
//! número, seções da lista (fixadas, ativas, adiadas, concluídas), adiar (snooze) e o aviso de desfazer.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT: `navigationHistory.ts`, `closedViewStore.ts`,
//! `threadSelectionStore.ts`, `keybindings.ts` (`threadJumpIndexFromCommand`), `components/Sidebar.logic.ts`
//! (`resolveSidebarThreadSection`), `components/Sidebar.snooze.ts` e `sidebar/SidebarThreadUndoNotice.tsx`.

use std::collections::BTreeSet;

// ---------------------------------------------------------------------------------------------------------------------
// Histórico voltar/avançar
// ---------------------------------------------------------------------------------------------------------------------

/// Onde a pessoa estava: uma thread aberta ou a tela de nova conversa (`None`).
pub type Place = Option<String>;

/// A pilha do `window.history` do t3code: abrir algo novo corta o "avançar".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavHistory {
    entries: Vec<Place>,
    cursor: usize,
}

const HISTORY_LIMIT: usize = 100;

impl NavHistory {
    pub fn current(&self) -> Option<&Place> {
        self.entries.get(self.cursor)
    }

    /// Registra o lugar atual. Repetir o mesmo lugar não cria entrada.
    pub fn visit(&mut self, place: Place) {
        if self.current() == Some(&place) {
            return;
        }
        if !self.entries.is_empty() {
            self.entries.truncate(self.cursor + 1);
        }
        self.entries.push(place);
        if self.entries.len() > HISTORY_LIMIT {
            self.entries.remove(0);
        }
        self.cursor = self.entries.len() - 1;
    }

    pub fn can_back(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_forward(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    /// Volta uma entrada e devolve o lugar. `exists` pula threads que já não existem.
    pub fn back(&mut self, exists: impl Fn(&str) -> bool) -> Option<Place> {
        self.step(false, exists)
    }

    pub fn forward(&mut self, exists: impl Fn(&str) -> bool) -> Option<Place> {
        self.step(true, exists)
    }

    fn step(&mut self, forward: bool, exists: impl Fn(&str) -> bool) -> Option<Place> {
        let mut at = self.cursor;
        loop {
            at = if forward { at.checked_add(1).filter(|n| *n < self.entries.len())? } else { at.checked_sub(1)? };
            match &self.entries[at] {
                Some(id) if !exists(id) => continue,
                place => {
                    self.cursor = at;
                    return Some(place.clone());
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Reabrir a visão fechada
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClosedView {
    Diff,
    Terminal,
    Thread(String),
}

/// `useClosedViewStore`: as últimas 20 visões fechadas, a mais nova primeiro; fechar de novo a mesma sobe ao topo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClosedViews {
    entries: Vec<ClosedView>,
}

impl ClosedViews {
    pub fn remember(&mut self, view: ClosedView) {
        self.entries.retain(|e| *e != view);
        self.entries.insert(0, view);
        self.entries.truncate(20);
    }

    /// A visão mais recente que ainda vale (`valid`); as que já não valem saem da pilha.
    pub fn pop(&mut self, valid: impl Fn(&ClosedView) -> bool) -> Option<ClosedView> {
        while !self.entries.is_empty() {
            let view = self.entries.remove(0);
            if valid(&view) {
                return Some(view);
            }
        }
        None
    }

    /// `defer`: manda a visão ao fim da fila (a que não pôde ser reaberta agora).
    pub fn defer(&mut self, view: &ClosedView) {
        if let Some(at) = self.entries.iter().position(|e| e == view) {
            let item = self.entries.remove(at);
            self.entries.push(item);
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Seleção múltipla
// ---------------------------------------------------------------------------------------------------------------------

/// `useThreadSelectionStore`: Ctrl+clique alterna, Shift+clique seleciona o intervalo a partir da âncora.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub keys: BTreeSet<String>,
    pub anchor: Option<String>,
}

impl Selection {
    pub fn toggle(&mut self, key: &str) {
        if !self.keys.remove(key) {
            self.keys.insert(key.to_owned());
            self.anchor = Some(key.to_owned());
        }
    }

    pub fn range_to(&mut self, key: &str, ordered: &[String]) {
        let Some(anchor) = self.anchor.clone() else {
            self.keys.insert(key.to_owned());
            self.anchor = Some(key.to_owned());
            return;
        };
        let (a, b) = (ordered.iter().position(|k| *k == anchor), ordered.iter().position(|k| k == key));
        let (Some(a), Some(b)) = (a, b) else {
            self.keys.insert(key.to_owned());
            self.anchor = Some(key.to_owned());
            return;
        };
        for k in &ordered[a.min(b)..=a.max(b)] {
            self.keys.insert(k.clone());
        }
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.anchor = None;
    }

    pub fn remove(&mut self, keys: &[String]) {
        for key in keys {
            self.keys.remove(key);
        }
        if self.anchor.as_ref().is_some_and(|a| keys.contains(a)) {
            self.anchor = None;
        }
    }

    pub fn contains(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }
}

/// `getThreadKeysToDeselectAfterDelete`: o que sai da seleção quando threads são apagadas ou somem.
pub fn keys_to_deselect_after_delete(selected: &[String], deleted: &BTreeSet<String>, has_thread: impl Fn(&str) -> bool) -> Vec<String> {
    selected.iter().filter(|k| deleted.contains(*k) || !has_thread(k)).cloned().collect()
}

// ---------------------------------------------------------------------------------------------------------------------
// Salto por número
// ---------------------------------------------------------------------------------------------------------------------

/// `threadJumpIndexFromCommand`: `thread.jump.3` → índice 2.
pub fn jump_index(command: &str) -> Option<usize> {
    let n: usize = command.strip_prefix("thread.jump.")?.parse().ok()?;
    // `then`, não `then_some`: com `thread.jump.0` o `n - 1` passava do limite antes de conferir a faixa.
    (1..=9).contains(&n).then(|| n - 1)
}

pub const JUMP_COMMANDS: [&str; 9] = [
    "thread.jump.1", "thread.jump.2", "thread.jump.3", "thread.jump.4", "thread.jump.5",
    "thread.jump.6", "thread.jump.7", "thread.jump.8", "thread.jump.9",
];

// ---------------------------------------------------------------------------------------------------------------------
// Seções da lista e adiar (snooze)
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    Pinned,
    Active,
    Snoozed,
    Settled,
}

/// `resolveSidebarThreadSection`: adiada vence concluída, que vence fixada.
pub fn section_of(snoozed: bool, settled: bool, pinned: bool) -> Section {
    if snoozed {
        Section::Snoozed
    } else if settled {
        Section::Settled
    } else if pinned {
        Section::Pinned
    } else {
        Section::Active
    }
}

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Pinned => "Fixadas",
            Section::Active => "Ativas",
            Section::Snoozed => "Adiadas",
            Section::Settled => "Concluídas",
        }
    }
}

/// A thread adiada ainda dorme enquanto `until` (ms) estiver no futuro.
pub fn is_snoozed(until: u64, now_ms: u64) -> bool {
    until > now_ms
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnoozePreset {
    pub id: &'static str,
    pub label: &'static str,
    /// Quando acorda, em ms desde 1970 (relógio local, a mesma base de `stamp_ms`).
    pub wake_ms: u64,
}

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;

/// Os presets do menu "Adiar": 1 hora, 3 horas, amanhã às 9h e segunda às 9h. `weekday` conta de segunda = 0.
pub fn snooze_presets(now_ms: u64, weekday: u8) -> Vec<SnoozePreset> {
    let day_start = now_ms - now_ms % DAY;
    let tomorrow = day_start + DAY + 9 * HOUR;
    let to_monday = 7 - u64::from(weekday % 7);
    let next_week = day_start + to_monday * DAY + 9 * HOUR;
    vec![
        SnoozePreset { id: "1h", label: "Daqui a 1 hora", wake_ms: now_ms + HOUR },
        SnoozePreset { id: "3h", label: "Daqui a 3 horas", wake_ms: now_ms + 3 * HOUR },
        SnoozePreset { id: "amanha", label: "Amanhã às 9h", wake_ms: tomorrow },
        SnoozePreset { id: "semana", label: "Segunda-feira às 9h", wake_ms: next_week },
    ]
}

/// `pickSnoozePreset`: o preset escolhido só vale se o horário ainda não passou.
pub fn pick_snooze(shown: &[SnoozePreset], id: &str, now_ms: u64) -> Option<SnoozePreset> {
    shown.iter().find(|p| p.id == id && p.wake_ms > now_ms).cloned()
}

/// O dia da semana (segunda = 0) de um instante em ms desde 1970.
pub fn weekday_of(ms: u64) -> u8 {
    // 1970-01-01 foi quinta-feira (3).
    ((ms / DAY + 3) % 7) as u8
}

// ---------------------------------------------------------------------------------------------------------------------
// Aviso de desfazer
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndoKind {
    Archived,
    Snoozed,
    Settled,
}

/// `SidebarThreadUndoNotice`: "N threads arquivadas · Desfazer", some depois de alguns segundos.
#[derive(Clone, Debug, PartialEq)]
pub struct UndoNotice {
    pub kind: UndoKind,
    pub ids: Vec<String>,
    pub shown_at: f64,
}

pub const UNDO_SECONDS: f64 = 8.0;

impl UndoNotice {
    pub fn new(kind: UndoKind, ids: Vec<String>, now: f64) -> Self {
        Self { kind, ids, shown_at: now }
    }

    pub fn expired(&self, now: f64) -> bool {
        now - self.shown_at > UNDO_SECONDS
    }

    pub fn text(&self) -> String {
        match (&self.kind, self.ids.len()) {
            (UndoKind::Archived, 1) => "Thread arquivada".to_owned(),
            (UndoKind::Archived, n) => format!("{n} threads arquivadas"),
            (UndoKind::Snoozed, 1) => "Thread adiada".to_owned(),
            (UndoKind::Snoozed, n) => format!("{n} threads adiadas"),
            (UndoKind::Settled, 1) => "Thread concluída".to_owned(),
            (UndoKind::Settled, n) => format!("{n} threads concluídas"),
        }
    }
}

/// A frase de confirmação ao apagar (singular e plural do menu em lote).
pub fn delete_confirmation(count: usize, title: &str) -> String {
    if count == 1 {
        format!("Apagar \"{title}\"? Isto não pode ser desfeito.")
    } else {
        format!("Apagar {count} threads? Isto não pode ser desfeito.")
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Estado que sobrevive ao app: projetos fixados, ordem manual dos projetos
// ---------------------------------------------------------------------------------------------------------------------

/// `navegacao.json`: projetos fixados e a ordem manual da pessoa.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub pinned_projects: Vec<String>,
    #[serde(default)]
    pub project_order: Vec<String>,
    /// Projeto escolhido no filtro de escopo da barra (vazio = todos).
    #[serde(default)]
    pub scope: String,
    /// `SavedViewsMenu.tsx`: combinações de ordenação, projeto e busca que a pessoa guardou.
    #[serde(default)]
    pub views: Vec<SavedView>,
    /// Largura da barra lateral arrastada pela pessoa (`threadSidebarWidth.ts`); 0 = a padrão.
    #[serde(default)]
    pub sidebar_width: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedView {
    pub name: String,
    pub sort: usize,
    pub scope: String,
    pub query: String,
}

impl Prefs {
    pub fn parse(raw: &str) -> Self {
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    /// Guarda a visão; o mesmo nome substitui a anterior.
    pub fn save_view(&mut self, view: SavedView) {
        match self.views.iter_mut().find(|v| v.name == view.name) {
            Some(existing) => *existing = view,
            None => self.views.push(view),
        }
    }

    pub fn delete_view(&mut self, name: &str) {
        self.views.retain(|v| v.name != name);
    }

    pub fn is_pinned(&self, project: &str) -> bool {
        self.pinned_projects.iter().any(|p| p == project)
    }

    pub fn toggle_pin(&mut self, project: &str) {
        if let Some(at) = self.pinned_projects.iter().position(|p| p == project) {
            self.pinned_projects.remove(at);
        } else {
            self.pinned_projects.insert(0, project.to_owned());
        }
    }

    /// Move `project` para a posição de `target` (soltar uma pasta sobre outra).
    pub fn move_project(&mut self, current_order: &[String], project: &str, target: &str) {
        let mut order: Vec<String> = current_order.to_vec();
        let (Some(from), Some(to)) = (order.iter().position(|p| p == project), order.iter().position(|p| p == target)) else { return };
        let item = order.remove(from);
        order.insert(to, item);
        self.project_order = order;
    }
}

/// Ordena os projetos: fixados primeiro (na ordem em que foram fixados); depois a ordem manual; os demais mantêm a
/// ordem recebida (a de atividade). Estável.
pub fn order_projects(projects: Vec<String>, prefs: &Prefs) -> Vec<String> {
    let rank = |p: &String| -> (usize, usize) {
        if let Some(i) = prefs.pinned_projects.iter().position(|x| x == p) {
            return (0, i);
        }
        if let Some(i) = prefs.project_order.iter().position(|x| x == p) {
            return (1, i);
        }
        (2, 0)
    };
    let mut keyed: Vec<(usize, (usize, usize), String)> = projects.into_iter().enumerate().map(|(n, p)| (n, rank(&p), p)).collect();
    keyed.sort_by_key(|(n, r, _)| (*r, *n));
    keyed.into_iter().map(|(_, _, p)| p).collect()
}

/// O nome automático de uma visão salva: ordenação, projeto e busca.
pub fn view_name(sort_label: &str, scope: &str, query: &str) -> String {
    let mut parts = vec![sort_label.to_owned()];
    if !scope.is_empty() {
        parts.push(scope.to_owned());
    }
    if !query.trim().is_empty() {
        parts.push(format!("“{}”", query.trim()));
    }
    parts.join(" · ")
}

/// `filePicker`: os arquivos da pasta (caminhos relativos, com `/`), sem as pastas pesadas, até `limit`.
pub fn list_files(root: &std::path::Path, limit: usize) -> Vec<String> {
    const SKIP: &[&str] = &[".git", "node_modules", "target", ".next", "dist", "build", "__pycache__", ".venv"];
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        let mut entries: Vec<_> = read.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if path.is_dir() {
                if !SKIP.contains(&name.as_str()) {
                    stack.push(path);
                }
            } else if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
                if out.len() >= limit {
                    return out;
                }
            }
        }
    }
    out
}

/// Uma linha de arquivo que casou na busca de conteúdo (`ProjectContentSearchDialog`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentHit {
    pub path: String,
    pub line: usize,
    pub text: String,
}

/// Busca `query` (sem distinguir maiúsculas) dentro dos arquivos de texto da pasta, até `limit` linhas.
pub fn search_content(root: &std::path::Path, query: &str, limit: usize) -> Vec<ContentHit> {
    let needle = query.trim().to_lowercase();
    let mut hits = Vec::new();
    if needle.is_empty() {
        return hits;
    }
    for path in list_files(root, 5000) {
        let full = root.join(&path);
        if std::fs::metadata(&full).map(|m| m.len() > 1_000_000).unwrap_or(true) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&full) else { continue };
        for (i, line) in text.lines().enumerate() {
            if line.to_lowercase().contains(&needle) {
                hits.push(ContentHit { path: path.clone(), line: i + 1, text: line.trim().chars().take(140).collect() });
                if hits.len() >= limit {
                    return hits;
                }
            }
        }
    }
    hits
}

/// O endereço parece um repositório Git que dá para clonar (`https://…`, `ssh://…` ou `git@host:…`).
pub fn is_git_url(text: &str) -> bool {
    let t = text.trim();
    t.len() > 10
        && !t.contains(char::is_whitespace)
        && (t.starts_with("https://") || t.starts_with("http://") || t.starts_with("ssh://") || (t.starts_with("git@") && t.contains(':')))
}

/// O nome da pasta que o `git clone` criaria para o endereço (último trecho, sem `.git`).
pub fn repo_name_from_url(url: &str) -> Option<String> {
    let t = url.trim().trim_end_matches('/');
    let last = t.rsplit(['/', ':']).next()?;
    folder_name(last.strip_suffix(".git").unwrap_or(last))
}

/// Nome de pasta aceitável (sem separadores, sem só pontos, sem caracteres proibidos no Windows).
pub fn folder_name(name: &str) -> Option<String> {
    let n = name.trim().trim_matches('.').trim();
    let bad = |c: char| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control();
    (!n.is_empty() && !n.chars().any(bad)).then(|| n.to_owned())
}

#[cfg(test)]
#[path = "../../tests/regression/navegacao-historico-selecao-snooze.rs"]
mod regressao;

#[cfg(test)]
#[path = "../../tests/regression/navegacao-busca-de-conteudo-e-clonar-repositorio.rs"]
mod regressao_busca_clone;

/// Só grava a largura da barra quando mudou de verdade (mais de 1 px), para não escrever o arquivo a cada quadro.
pub fn width_changed(saved: f32, now: f32) -> bool {
    now.is_finite() && now > 0.0 && (saved - now).abs() > 1.0
}
