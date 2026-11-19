//! O Início no desenho do T3 Code, com a cara da Sett.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (https://github.com/pingdotgg/t3code).
//! A estrutura e as medidas vêm da interface web do t3code (`apps/web/src/components`): a barra lateral de
//! projetos e threads (`Sidebar.tsx`), o cabeçalho da conversa (`chat/ChatHeader.tsx`), a linha do tempo com a
//! mensagem do usuário em bolha à direita, a resposta em texto corrido e o grupo de trabalho recolhível
//! (`chat/MessagesTimeline.tsx`), o cartão de arquivos alterados (`chat/ChangedFilesTree.tsx`), o compositor
//! flutuante com os controles em pílula e o botão redondo de enviar (`chat/ChatComposer.tsx`,
//! `ComposerPrimaryActions.tsx`), o painel de diff (`DiffPanel.tsx`), a gaveta de terminal
//! (`ThreadTerminalDrawer.tsx`), a paleta de comandos (`CommandPalette.tsx`) e os atalhos padrão
//! (`packages/shared/src/keybindings.ts`). Reescrito em Rust/egui; os textos estão em português e as cores são
//! as da Sett.

use super::icones::{Icon, icon};
use super::inicio::{destinos_do_seletor, markdown, plan_name, provider_of, target_logo};
use super::*;
use crate::t3::diff::{self, FileDiff, LineKind};
use crate::t3::timeline::{StepKind, duration_label, elapsed_label, relative_time, step_title};
use crate::threads::Role;
use eframe::egui::{CornerRadius, Id, Key, KeyboardShortcut, Modifiers, Popup, RectAlign};
use std::collections::HashSet;
use std::sync::Arc;

const SIDE_MUTED: Color32 = Color32::from_rgb(148, 188, 196);
const ADD_FG: Color32 = Color32::from_rgb(4, 120, 87);
const DEL_FG: Color32 = Color32::from_rgb(185, 50, 36);
const ADD_BG: Color32 = Color32::from_rgb(214, 245, 229);
const DEL_BG: Color32 = Color32::from_rgb(252, 225, 219);
const ADD_SIDE: Color32 = Color32::from_rgb(92, 230, 160);
const DEL_SIDE: Color32 = Color32::from_rgb(255, 150, 130);
/// Largura máxima da coluna da conversa (46rem no t3code, um pouco mais larga aqui pela fonte de 15 px).
const LANE: f32 = 780.0;
/// Largura do cabeçalho da conversa a partir da qual os botões ficam ao lado do título.
/// Com o diff aberto numa janela estreita, a barra lateral recua para a conversa não ficar espremida.
pub(super) fn sidebar_yields_to_diff(window_width: f32, diff_open: bool) -> bool {
    diff_open && window_width < 1100.0
}

/// Faixa de largura do painel do diff: a conversa nunca fica menor que `CHAT_MIN_WIDTH` (mas o painel não passa de 640 nem cai de 300).
/// Largura mínima da conversa quando o diff está aberto.
pub(super) const CHAT_MIN_WIDTH: f32 = 480.0;
pub(super) fn diff_width_range(available: f32) -> (f32, f32) {
    let max = (available - CHAT_MIN_WIDTH).clamp(300.0, 640.0);
    (300.0_f32.min(max), max)
}
/// Largura mínima reservada ao título no cabeçalho da conversa; o que sobra é dos botões.
pub(super) const HEADER_TITLE_MIN: f32 = 200.0;
const HEADER_GAP: f32 = 8.0;
/// Largura do botão "…" do cabeçalho.
const HEADER_MORE: f32 = 30.0;
/// Altura e fonte das pílulas do cabeçalho e do compositor (`size="sm"` do t3code: 28 px, 13 px).
const PILL_HEIGHT: f32 = 28.0;
const PILL_FONT: f32 = 13.0;

/// As ações do cabeçalho da conversa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeaderAction {
    Diff,
    Terminal,
    Git,
    OpenIn,
    Preview,
    Interactive,
    Capture,
}

pub(super) struct HeaderActions {
    /// Em pílula, por prioridade (a primeira é a última a ir para o menu).
    pub pills: Vec<HeaderAction>,
    /// Sempre no menu "…".
    pub menu: Vec<HeaderAction>,
}

impl HeaderAction {
    pub(super) fn for_thread(bot: bool) -> HeaderActions {
        use HeaderAction::*;
        if bot {
            HeaderActions { pills: vec![Diff, Terminal, OpenIn], menu: vec![] }
        } else {
            HeaderActions { pills: vec![Diff, Terminal, Git, OpenIn], menu: vec![Preview, Interactive, Capture] }
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Diff => "Diff",
            Self::Terminal => "Terminal",
            Self::Git => "Commit e PR",
            Self::OpenIn => "Abrir em",
            Self::Preview => "Prévia",
            Self::Interactive => "Abrir interativa",
            Self::Capture => "Guardar",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Diff => Icon::Branch,
            Self::Terminal => Icon::Terminal,
            Self::Git => Icon::Check,
            Self::OpenIn | Self::Interactive => Icon::External,
            Self::Preview => Icon::Eye,
            Self::Capture => Icon::Memory,
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Diff => "Ctrl+D",
            Self::Terminal => "Ctrl+J",
            Self::Git => "Commit, push e PR desta pasta, com mensagem e descrição montadas por código, para você revisar",
            Self::OpenIn => "Abrir a pasta no terminal, no Claude interativo ou no Explorador",
            Self::Preview => "O site desta pasta em celular, tablet e desktop (Edge sem janela)",
            Self::Interactive => "Abrir o site em três janelas do Edge: celular, tablet e desktop",
            Self::Capture => "Resumir o resultado desta conversa e guardar no AI Memory do projeto, com sua revisão",
        }
    }
}

/// Quantas pílulas cabem em `room`, na ordem dada, deixando sempre lugar para o botão "…".
pub(super) fn header_fit(room: f32, widths: &[f32]) -> usize {
    let mut used = HEADER_MORE;
    for (i, w) in widths.iter().enumerate() {
        used += HEADER_GAP + w;
        if used > room {
            return i;
        }
    }
    widths.len()
}

/// Largura de uma pílula do cabeçalho com este rótulo (a mesma conta de `pill_button`).
fn pill_width(ui: &Ui, label: &str) -> f32 {
    ui.painter().layout_no_wrap(label.to_owned(), font(PILL_FONT, "dm-bold"), c_ink()).size().x + 40.0
}

/// O botão "…" do cabeçalho (mais ações).
fn more_button(ui: &mut Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(HEADER_MORE, PILL_HEIGHT), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    ui.painter().rect_filled(rect, CONTROL_RADIUS, mix(c_card(), c_bright(), hover));
    ui.painter().rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0_f32, hover_line(hover)), StrokeKind::Inside);
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(14.0)), Icon::More, c_ink());
    labeled(response, "Mais ações").on_hover_text("Mais ações")
}

pub(super) struct Palette {
    query: String,
    index: usize,
    focus: bool,
}

impl T3State {
    /// O total do painel de diff (testes).
    #[cfg(test)]
    pub(super) fn diff_total(&self) -> diff::Stat {
        self.diff.total
    }
}

impl DiffView {
    fn set(&mut self, parsed: diff::Parsed) {
        self.files = parsed.files;
        self.total = parsed.total;
        self.rows = parsed.rows;
    }
}

#[derive(Default)]
pub(super) struct DiffView {
    key: String,
    files: Arc<Vec<FileDiff>>,
    /// Total e árvore calculados junto com `files` (nunca por quadro).
    total: diff::Stat,
    rows: Arc<Vec<diff::TreeRow>>,
    picked: Option<String>,
    collapsed: HashSet<String>,
    /// `true`: a pasta como está agora (git); `false`: o diff guardado na última resposta.
    live: bool,
    loading: bool,
    note: String,
    rx: Option<mpsc::Receiver<Option<diff::Parsed>>>,
}

#[derive(Default)]
pub(super) struct Term {
    /// 0 saída, 1 erro, 2 comando digitado, 3 aviso do terminal.
    lines: Vec<(u8, String)>,
    input: String,
    run: Option<crate::term::Run>,
    history: Vec<String>,
    cursor: usize,
    focus: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum RenameTarget {
    Thread(String),
    Project(String),
}

pub(super) struct Rename {
    target: RenameTarget,
    draft: String,
    focus: bool,
}

impl Rename {
    pub(super) fn start(target: RenameTarget, title: &str) -> Self {
        Self { target, draft: title.to_owned(), focus: true }
    }
}

fn sidebar_name(
    ui: &mut Ui,
    row: &egui::Response,
    rect: Rect,
    target: RenameTarget,
    title: &str,
    rename: &mut Option<Rename>,
    accepted: &mut Option<Rename>,
) -> bool {
    let field = row.id.with(("renomear", match &target {
        RenameTarget::Thread(id) | RenameTarget::Project(id) => id,
    }));
    if let Some(edit) = rename.as_mut().filter(|edit| edit.target == target) {
        let first_frame = std::mem::take(&mut edit.focus);
        if first_frame {
            ui.memory_mut(|memory| memory.request_focus(field));
        }
        let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        let response = ui.put(rect, egui::TextEdit::singleline(&mut edit.draft)
            .id(field).desired_width(rect.width()));
        if first_frame {
            let mut state = egui::TextEdit::load_state(ui.ctx(), field).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0), egui::text::CCursor::new(edit.draft.chars().count()),
            )));
            state.store(ui.ctx(), field);
        }
        if escape {
            *rename = None;
        } else if !first_frame && enter && (response.has_focus() || response.lost_focus()) {
            *accepted = rename.take();
        } else if !first_frame && !response.has_focus() {
            *rename = None;
        }
        return true;
    }
    if row.double_clicked() && row.interact_pointer_pos().is_some_and(|pos| rect.contains(pos)) {
        *rename = Some(Rename::start(target, title));
        ui.ctx().request_repaint();
        return true;
    }
    false
}

pub(super) struct T3State {
    pub side_open: bool,
    pub(super) rename: Option<Rename>,
    pub(super) project_titles: crate::projetos::Titles,
    project_titles_loaded: bool,
    project_title_busy: bool,
    pub diff_open: bool,
    pub term_open: bool,
    /// Altura da gaveta do terminal (280 px no t3code; aqui começa em 250).
    pub(super) term_height: f32,
    pub(super) collapsed: HashSet<String>,
    pub(super) open_groups: HashSet<String>,
    closed_groups: HashSet<String>,
    /// As teclas que a pessoa trocou (`atalhos.json`) e o estado da janela "Atalhos de teclado" (`atalhos.rs`).
    pub keys: crate::t3::atalhos::Custom,
    pub keys_open: bool,
    pub keys_capture: Option<String>,
    pub keys_note: String,
    pub(super) palette: Option<Palette>,
    pub effort: String,
    pub plan: bool,
    /// `talk`, `plan` ou `create`. `plan` fica alinhado com o campo `plan`.
    pub mode: String,
    pub clip: bool,
    /// Clique na barra de rolagem ou no botão do meio desce sozinho.
    pub glide: bool,
    pub agent_draft: bool,
    pub agent_name: String,
    pub agent_text: String,
    pub agent_cli: String,
    /// Modelo escolhido para o CLI da thread nova (vazio só até o catálogo chegar: `resolve_model` completa).
    pub model: String,
    /// Padrões de todo o Rizoma (`padroes.json`), lidos uma vez.
    pub padroes: Option<crate::padroes::Padroes>,
    /// "Perguntar a várias IAs": os agentes escolhidos para a próxima conversa (vazio = um só).
    pub(super) varias: Vec<String>,
    /// "Editar daqui": (conversa, mensagem) em edição no compositor.
    pub(super) editing: Option<(String, usize)>,
    /// Altura medida de cada mensagem (`thread#n` → assinatura, altura), para não desenhar o que está fora da tela.
    pub(super) heights: HashMap<String, (u64, f32)>,
    /// Quantas mensagens a timeline desenhou no último quadro (testes de desempenho).
    pub(super) drawn: usize,
    /// Modelos e esforços de cada CLI, lidos em segundo plano das fontes locais.
    catalogs: HashMap<String, crate::t3::models::Catalog>,
    catalog_rx: Option<mpsc::Receiver<(String, crate::t3::models::Catalog)>>,
    diff: DiffView,
    term: Term,
    /// D2: abas do terminal interativo (`terminal_abas.rs`).
    pub(super) abas: super::terminal_abas::Abas,
    /// D1: aba "Commits" do painel de diff (`commits.rs`).
    pub(super) commits: super::commits::Commits,
    /// D3: área do foco do teclado e thread marcada na barra lateral (`foco.rs`).
    pub(super) foco: super::foco::Foco,
    git: HashMap<String, Option<diff::GitInfo>>,
    git_rx: Option<mpsc::Receiver<(String, Option<diff::GitInfo>)>>,
    git_at: f64,
    parsed: HashMap<String, (usize, Arc<Vec<FileDiff>>, diff::Stat)>,
    pub focus_composer: bool,
    pub new_worktree: bool,
    pub new_verify_command: Vec<String>,
    verify_edit: Option<(String, String)>,
    /// MCP do usuário no Claude para a thread aberta (ou a próxima nova). Desligado = modo enxuto.
    pub mcp: bool,
    /// v0.1.0: link de prompt, chamadas de ferramenta, rascunhos e afins (`recursos.rs`).
    pub(super) rec: super::recursos::Estado,
}

impl T3State {
    pub fn catalog(&self, label: &str) -> Option<&crate::t3::models::Catalog> {
        self.catalogs.get(label)
    }

    /// Abre a paleta de comandos (usado pelas capturas de tela).
    #[cfg(feature = "preview")]
    pub fn open_palette(&mut self) {
        self.palette = Some(Palette { query: String::new(), index: 0, focus: true });
    }
}

impl Default for T3State {
    fn default() -> Self {
        Self {
            side_open: true,
            rename: None,
            project_titles: Default::default(),
            project_titles_loaded: false,
            project_title_busy: false,
            diff_open: false,
            term_open: false,
            term_height: 250.0,
            collapsed: HashSet::new(),
            open_groups: HashSet::new(),
            closed_groups: HashSet::new(),
            keys: Default::default(),
            keys_open: false,
            keys_capture: None,
            keys_note: String::new(),
            palette: None,
            effort: String::new(),
            plan: false,
            mode: "talk".into(),
            clip: false,
            glide: false,
            agent_draft: false,
            agent_name: String::new(),
            agent_text: String::new(),
            agent_cli: "Claude Code".into(),
            model: String::new(),
            padroes: None,
            varias: Vec::new(),
            editing: None,
            heights: HashMap::new(),
            drawn: 0,
            catalogs: HashMap::new(),
            catalog_rx: None,
            diff: DiffView::default(),
            term: Term::default(),
            abas: Default::default(),
            commits: Default::default(),
            foco: Default::default(),
            git: HashMap::new(),
            git_rx: None,
            git_at: -100.0,
            parsed: HashMap::new(),
            focus_composer: true,
            new_worktree: false,
            new_verify_command: Vec::new(),
            verify_edit: None,
            mcp: false,
            rec: Default::default(),
        }
    }
}

/// O que a paleta de comandos e os atalhos podem pedir.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    NewThread,
    OpenThread(String),
    ToggleDiff,
    ToggleTerminal,
    ToggleSidebar,
    Shortcuts,
    Go(u8),
    Target(Target),
    Project(String),
    Recurso(super::recursos::Recurso),
}

/// `aaaa-mm-dd hh:mm:ss` em milissegundos (relógio local; só serve para diferenças).
pub(super) fn stamp_ms(stamp: &str) -> u64 {
    let num = |range: std::ops::Range<usize>| stamp.get(range).and_then(|t| t.parse::<i64>().ok()).unwrap_or(0);
    let (y, m, d) = (num(0..4), num(5..7), num(8..10));
    if y == 0 || m == 0 || d == 0 {
        return 0;
    }
    // dias desde 1970 (algoritmo civil de Howard Hinnant)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + num(11..13) * 3600 + num(14..16) * 60 + num(17..19);
    secs.max(0) as u64 * 1000
}

/// `hh:mm` de um carimbo `aaaa-mm-dd hh:mm:ss`.
fn clock(stamp: &str) -> &str {
    stamp.get(11..16).unwrap_or("")
}

/// A pontuação de um item da paleta para a consulta: a busca do t3code (`t3::keys::score`), em que maior é
/// melhor. Cada palavra da consulta tem de casar (começo de palavra, trecho, ou um erro de digitação). Consulta
/// vazia aceita tudo, na ordem original.
pub(super) fn palette_score(query: &str, candidate: &str) -> Option<u32> {
    if query.trim().is_empty() {
        return Some(0);
    }
    crate::t3::keys::score(query, candidate).map(|(score, _)| score)
}

/// Muda quando a altura de uma mensagem pode mudar: texto, passos, subagentes, plano, estado, arquivos e largura.
fn timeline_sig(message: &crate::threads::Message, lane: f32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (message.text.len(), message.thinking.len(), message.tools.len(), message.files.len(), message.todos.len()).hash(&mut h);
    (message.subagents.len(), message.subagents.iter().map(|s| s.steps.len()).sum::<usize>(), message.ok, message.diff.len(), message.reverted).hash(&mut h);
    (lane as u32, message.usage.len(), message.verification.is_some()).hash(&mut h);
    h.finish()
}

pub(super) fn step_icon(kind: StepKind) -> Icon {
    match kind {
        StepKind::Command => Icon::Terminal,
        StepKind::Read => Icon::Eye,
        StepKind::Edit => Icon::Pencil,
        StepKind::Search => Icon::Search,
        StepKind::Web => Icon::Globe,
        StepKind::Delegate | StepKind::Note => Icon::Chat,
        StepKind::Plan => Icon::Check,
        StepKind::Denied => Icon::Lock,
        StepKind::Other => Icon::Wrench,
    }
}

/// Botão em pílula com ícone e rótulo (cabeçalho da conversa).
fn pill_button(ui: &mut Ui, which: Icon, label: &str, active: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(PILL_FONT, "dm-bold"), c_ink());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 40.0, PILL_HEIGHT), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    // `Button variant="outline" size="sm"` do t3code; ligado = fundo neutro (`data-pressed:bg-accent`), não menta.
    let fill = if active { mix(c_card(), c_ink(), 0.08) } else { mix(c_card(), c_bright(), hover) };
    ui.painter().rect_filled(rect, CONTROL_RADIUS, fill);
    ui.painter().rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0_f32, hover_line(hover.max(if active { 1.0 } else { 0.0 }))), StrokeKind::Inside);
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), Vec2::splat(14.0)), which, c_ink());
    ui.painter().galley(pos2(rect.left() + 30.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
    labeled(response, label)
}

/// Pílula que abre um menu (controles do compositor): logo ou ícone, rótulo e seta.
fn dropdown_pill(ui: &mut Ui, logos: &Logos, logo: Option<crate::ecosystem::Logo>, which: Option<Icon>, label: &str, enabled: bool) -> egui::Response {
    // Com pouco espaço (painel de diff aberto), a pílula mostra só o ícone e o rótulo vai para a dica.
    let compact = ui.data(|d| d.get_temp::<bool>(Id::new("t3-compacto"))).unwrap_or(false) && (logo.is_some() || which.is_some());
    let galley = ui.painter().layout_no_wrap(if compact { String::new() } else { label.to_owned() }, font(PILL_FONT, "dm-bold"), c_ink());
    let lead = if logo.is_some() || which.is_some() { 22.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + lead + 34.0, PILL_HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && enabled, 0.12);
    // Controles do compositor do t3code: botão fantasma, o hover só acende um fundo neutro.
    ui.painter().rect_filled(rect, CONTROL_RADIUS, c_ink().gamma_multiply(0.06 * hover));
    let mut x = rect.left() + 9.0;
    if let Some(logo) = logo {
        crate::ecosystem::draw_logo(ui.painter(), logos, logo, Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0)), 1.0);
        x += lead;
    } else if let Some(which) = which {
        icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(13.0)), which, c_muted());
        x += lead;
    }
    let text = if enabled { mix(c_muted(), c_ink(), 0.6 + 0.4 * hover) } else { c_muted() };
    ui.painter().galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, text);
    if enabled {
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(10.0)), Icon::ChevronDown, c_muted());
    }
    let response = labeled(response, label);
    if compact { response.on_hover_text(label) } else { response }
}

/// Botão redondo só com ícone.
fn round_button(ui: &mut Ui, which: Icon, size: f32, fill: Color32, color: Color32, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), if enabled { Sense::click() } else { Sense::hover() });
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() && enabled, 0.12);
    let press = if response.is_pointer_button_down_on() { 0.94 } else { 1.0 + 0.05 * hover };
    ui.painter().circle_filled(rect.center(), size / 2.0 * press, if enabled { mix(fill, Color32::WHITE, hover * 0.18) } else { c_line().gamma_multiply(0.7) });
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(size * 0.44)), which, if enabled { color } else { c_muted() });
    labeled(response, which.name())
}

/// Botão pequeno sem moldura, com ícone e texto (ações de uma mensagem).
pub(super) fn ghost_button(ui: &mut Ui, which: Icon, label: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(12.5), c_muted());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 30.0, 24.0), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    ui.painter().rect_filled(rect, CONTROL_RADIUS - 2, c_ink().gamma_multiply(0.07 * hover));
    let color = mix(c_muted(), c_ink(), hover);
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(12.0)), which, color);
    ui.painter().galley(pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0), galley, color);
    labeled(response, label)
}

/// `+N −N` em verde e vermelho.
fn stat_text(ui: &mut Ui, adds: u32, dels: u32, size: f32) {
    ui.spacing_mut().item_spacing.x = 6.0;
    ui.label(RichText::new(format!("+{adds}")).monospace().size(size).color(crate::tema::c_add_fg()));
    ui.label(RichText::new(format!("−{dels}")).monospace().size(size).color(crate::tema::c_del_fg()));
}

impl Desktop {
    fn current_index(&self) -> Option<usize> {
        self.current.as_ref().and_then(|id| self.threads.iter().position(|t| &t.id == id))
    }

    pub(super) fn open_thread(&mut self, id: &str) {
        if let Some(thread) = self.threads.iter().find(|t| t.id == id) {
            self.access = thread.access_kind().to_owned();
            self.edit = self.access != "read";
            self.project = thread.project.clone();
            self.t3.effort = thread.effort.clone();
            self.t3.mode = thread.work_mode().to_owned();
            self.t3.plan = self.t3.mode == "plan";
            self.t3.model = thread.model.clone();
            self.t3.mcp = thread.mcp;
            if !thread.account.is_empty() {
                self.ag.account = thread.account.clone();
            }
        }
        self.current = Some(id.to_owned());
        self.t3.focus_composer = true;
    }

    pub(super) fn new_thread(&mut self) {
        self.current = None;
        self.t3.new_worktree = false;
        self.t3.new_verify_command.clear();
        self.t3.verify_edit = None;
        self.composer.clear();
        self.t3.focus_composer = true;
        self.apply_project_defaults();
    }

    fn run_action(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::NewThread => self.new_thread(),
            Action::OpenThread(id) => self.open_thread(&id),
            Action::ToggleDiff => self.t3.diff_open = !self.t3.diff_open,
            Action::ToggleTerminal => {
                self.t3.term_open = !self.t3.term_open;
                self.t3.term.focus = self.t3.term_open;
                self.t3.abas.focus = self.t3.term_open;
            }
            Action::ToggleSidebar => self.t3.side_open = !self.t3.side_open,
            Action::Shortcuts => self.t3.keys_open = true,
            Action::Go(page) => {
                self.page = match page {
                    1 => Page::Memory,
                    2 => Page::Graph,
                    3 => Page::Auto,
                    _ => Page::Apps,
                }
            }
            Action::Target(target) => {
                self.target = Some(target);
                self.t3.model.clear();
                self.t3.effort.clear();
                self.new_thread();
            }
            Action::Project(id) => {
                self.project = id;
                self.new_thread();
            }
            Action::Recurso(recurso) => self.run_recurso(ctx, recurso),
        }
    }

    /// Os atalhos do Início: os padrões do t3code, com as trocas da pessoa (`atalhos.json`, janela "Atalhos de teclado").
    fn t3_shortcuts(&mut self, ctx: &egui::Context) {
        if self.t3.keys_capture.is_some() {
            return; // a janela de atalhos está esperando uma tecla nova
        }
        self.foco_keys(ctx);
        let mut action = None;
        let mut palette = false;
        let mut thread_step: Option<bool> = None;
        let mut thread_key: Option<&str> = None;
        let keys = self.t3.keys.clone();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::U) {
                // `usage.open` do t3code (`mod+u`): abre o Uso.
                action = Some(Action::Go(4));
            }
            for (command, _) in crate::t3::atalhos::CONFIGURABLE {
                let Some((modifiers, key)) = keys.shortcut_for(command).and_then(|s| super::atalhos::egui_binding(&s)) else { continue };
                if !i.consume_key(modifiers, key) {
                    continue;
                }
                match *command {
                    "commandPalette.toggle" => palette = true,
                    "chat.new" => action = Some(Action::NewThread),
                    "diff.toggle" => action = Some(Action::ToggleDiff),
                    "terminal.toggle" => action = Some(Action::ToggleTerminal),
                    "sidebar.toggle" => action = Some(Action::ToggleSidebar),
                    "thread.previous" => thread_step = Some(false),
                    "thread.next" => thread_step = Some(true),
                    "thread.rename" | "thread.menu" | "composer.dictate" => thread_key = Some(*command),
                    _ => {}
                }
                break;
            }
        });
        if let Some(command) = thread_key {
            self.thread_key_command(ctx, command);
        }
        if let Some(next) = thread_step {
            let order: Vec<String> = crate::threads::by_project(&self.threads)
                .into_iter()
                .flat_map(|(_, list)| list)
                .map(|i| self.threads[i].id.clone())
                .collect();
            if let Some(id) = crate::t3::timeline::adjacent(&order, self.current.as_ref(), next) {
                action = Some(Action::OpenThread(id));
            }
        }
        if palette {
            self.t3.palette = match self.t3.palette {
                Some(_) => None,
                None => Some(Palette { query: String::new(), index: 0, focus: true }),
            };
        }
        if let Some(action) = action {
            self.run_action(ctx, action);
        }
    }

    /// Lê os modelos e os esforços do CLI em segundo plano (alguns rodam o próprio CLI: um a dois segundos).
    pub(super) fn ensure_catalog(&mut self, ctx: &egui::Context, label: &str) {
        if let Some(rx) = &self.t3.catalog_rx
            && let Ok((key, catalog)) = rx.try_recv()
        {
            self.t3.catalogs.insert(key, catalog);
            self.t3.catalog_rx = None;
        }
        if label.is_empty() || self.t3.catalogs.contains_key(label) || self.t3.catalog_rx.is_some() {
            return;
        }
        let (Some(provider), Some(Harness { delivery: harness::Delivery::Cli { exe, .. }, .. })) =
            (provider_of(label), self.harnesses.iter().find(|h| h.label == label).cloned())
        else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let (key, wake) = (label.to_owned(), ctx.clone());
        thread::spawn(move || {
            let catalog = crate::t3::models::load(provider, &exe);
            let _ = sender.send((key, catalog));
            wake.request_repaint();
        });
        self.t3.catalog_rx = Some(receiver);
    }

    /// O branch e o estado do git da pasta, lidos em segundo plano a cada 8 s.
    fn poll_git(&mut self, ctx: &egui::Context, cwd: &str) {
        if let Some(rx) = &self.t3.git_rx
            && let Ok((key, info)) = rx.try_recv()
        {
            self.t3.git.insert(key, info);
            self.t3.git_rx = None;
        }
        let now = ctx.input(|i| i.time);
        let due = now - self.t3.git_at > 8.0 || !self.t3.git.contains_key(cwd);
        if cwd.is_empty() || self.t3.git_rx.is_some() || !due {
            return;
        }
        self.t3.git_at = now;
        let (sender, receiver) = mpsc::channel();
        let (key, wake) = (cwd.to_owned(), ctx.clone());
        thread::spawn(move || {
            let info = diff::git_status(std::path::Path::new(&key));
            let _ = sender.send((key, info));
            wake.request_repaint();
        });
        self.t3.git_rx = Some(receiver);
    }

    pub(super) fn home(&mut self, ui: &mut Ui) {
        let area = ui.max_rect();
        self.t3_shortcuts(ui.ctx());
        self.keys_window(ui.ctx());
        let current = self.current_index();
        let cwd = current.map(|i| self.threads[i].cwd.clone()).unwrap_or_else(|| self.cwd.clone());
        self.poll_git(ui.ctx(), &cwd);
        self.poll_term();
        // Barra lateral, terminal e diff deslizam ao abrir e fechar (a duração vem de `style.animation_time`).
        egui::SidePanel::left("t3-barra")
            .resizable(true)
            .show_separator_line(false)
            .default_width(284.0)
            .width_range(236.0..=380.0)
            .frame(Frame::new().fill(NAVY).inner_margin(Margin { left: 14, right: 12, top: 16, bottom: 8 }))
            .show_animated_inside(ui, self.t3.side_open && !sidebar_yields_to_diff(ui.ctx().screen_rect().width(), self.t3.diff_open && current.is_some()), |ui| self.t3_sidebar(ui));
        // O terminal nunca come o lugar do cabeçalho e do compositor (≈ 300 px): em 860×620 ele cobria o enviar.
        let limit = (ui.available_height() * 0.7).min(ui.available_height() - 300.0);
        self.t3.term_height = self.t3.term_height.min(limit).max(120.0);
        egui::TopBottomPanel::bottom("t3-terminal")
            .resizable(false)
            .show_separator_line(false)
            .exact_height(self.t3.term_height)
            .frame(Frame::new().fill(NAVY).inner_margin(Margin { left: 18, right: 14, top: 10, bottom: 10 }))
            .show_animated_inside(ui, self.t3.term_open, |ui| self.t3_terminal_abas(ui, &cwd));
        let (diff_min, diff_max) = diff_width_range(ui.available_width());
        egui::SidePanel::right("t3-diff")
            .resizable(true)
            .default_width(470.0f32.clamp(diff_min, diff_max))
            .width_range(diff_min..=diff_max)
            .frame(Frame::new().fill(c_paper()).inner_margin(Margin { left: 16, right: 14, top: 14, bottom: 8 }))
            .show_animated_inside(ui, self.t3.diff_open && current.is_some(), |ui| {
                if let Some(index) = current {
                    self.t3_diff(ui, index);
                }
            });
        egui::CentralPanel::default().frame(Frame::new().fill(c_paper())).show_inside(ui, |ui| match current {
            Some(index) => self.t3_chat(ui, index),
            None => self.t3_draft(ui),
        });
        self.t3_palette(ui.ctx());
        self.overlay_ui(ui.ctx(), area);
    }

    // ------------------------------------------------------------------------------------------------------------
    // Barra lateral
    // ------------------------------------------------------------------------------------------------------------

    pub(super) fn poll_project_titles(&mut self, ctx: &egui::Context) {
        if self.t3.project_titles_loaded {
            return;
        }
        self.t3.project_titles_loaded = true;
        let Some(local) = &self.local else { return };
        let path = local.data_path("projetos-nomes.json");
        self.t3.project_title_busy = true;
        self.cb.bg.spawn(ctx, move || crate::projetos::load_titles(&path), Self::finish_project_titles);
    }

    fn finish_project_titles(&mut self, result: std::result::Result<crate::projetos::Titles, String>) {
        self.t3.project_title_busy = false;
        match result {
            Ok(titles) => {
                self.t3.project_titles = titles;
                self.apply_project_titles();
            }
            Err(error) => self.notice(format!("Não foi possível carregar ou salvar os nomes dos projetos: {error}"), true),
        }
    }

    pub(super) fn apply_project_titles(&mut self) {
        for project in &mut self.projects {
            if let Some(title) = self.t3.project_titles.get(&project.id) {
                project.title.clone_from(title);
            }
        }
    }

    fn save_sidebar_name(&mut self, ctx: &egui::Context, edit: Rename) {
        let title = edit.draft.trim();
        if title.is_empty() {
            return;
        }
        match edit.target {
            RenameTarget::Thread(id) => {
                if let Some(thread) = self.threads.iter_mut().find(|thread| thread.id == id)
                    && thread.rename(title)
                {
                    self.save_threads();
                }
            }
            RenameTarget::Project(id) => {
                if self.t3.project_titles.get(&id).map(String::as_str)
                    .or_else(|| self.projects.iter().find(|project| project.id == id).map(|project| project.title.as_str()))
                    .unwrap_or(&id) == title
                {
                    return;
                }
                let title = title.to_owned();
                if let Some(local) = &self.local {
                    let path = local.data_path("projetos-nomes.json");
                    self.t3.project_title_busy = true;
                    self.cb.bg.spawn(ctx, move || {
                        // Se a leitura inicial falhou, preserva o arquivo e mostra o erro.
                        let mut stored = crate::projetos::load_titles(&path)?;
                        stored.insert(id, title);
                        crate::projetos::save_titles(&path, &stored)?;
                        Ok(stored)
                    }, Self::finish_project_titles);
                } else {
                    self.t3.project_titles.insert(id, title);
                    self.apply_project_titles();
                }
            }
        }
    }

    fn t3_sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let width = ui.available_width();
        // Busca: abre a paleta de comandos.
        let (rect, response) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
        ui.painter().rect_filled(rect, 11, PAPER.gamma_multiply(0.05 + 0.05 * hover));
        ui.painter().rect_stroke(rect, 11, Stroke::new(1.0_f32, PALE.gamma_multiply(0.35)), StrokeKind::Inside);
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 21.0, rect.center().y), Vec2::splat(15.0)), Icon::Search, PALE);
        ui.painter().text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, "Buscar", FontId::proportional(15.0), SIDE_MUTED);
        let kbd = Rect::from_center_size(pos2(rect.right() - 34.0, rect.center().y), vec2(52.0, 24.0));
        ui.painter().rect_filled(kbd, 6, PAPER.gamma_multiply(0.10));
        ui.painter().text(kbd.center(), Align2::CENTER_CENTER, "Ctrl+K", font(11.5, "dm-bold"), PALE);
        if response.on_hover_text("Buscar threads, projetos e comandos").clicked() {
            self.t3.palette = Some(Palette { query: String::new(), index: 0, focus: true });
        }
        ui.add_space(12.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
        ui.painter().rect_filled(rect, 12, mix(MINT, MINT_LIGHT, hover));
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(15.0)), Icon::Plus, c_ink());
        ui.painter().text(pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, "Nova thread", font(16.0, "dm-bold"), c_ink());
        if labeled(response, "Nova thread").on_hover_text("Ctrl+N").clicked() {
            self.new_thread();
        }
        ui.add_space(14.0);
        let footer = 104.0;
        let mut action = None;
        let mut delete = None;
        let mut accepted_name = None;
        // Fixar, desafixar, arquivar ou desarquivar uma thread (id, o que fazer): aplicado depois de desenhar a lista.
        let mut mark: Option<(String, &'static str)> = None;
        let now_ms = stamp_ms(&crate::local::now_stamp());
        let m = motion::get(ui.ctx());
        egui::ScrollArea::vertical()
            .id_salt("t3-threads")
            .max_height((ui.available_height() - footer).max(120.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width();
                if self.threads.is_empty() {
                    ui.add(egui::Label::new(RichText::new("Nenhuma thread ainda. Escreva um pedido ao lado para começar.").size(13.5).color(SIDE_MUTED)).wrap());
                }
                for (project, list) in crate::threads::by_project(&self.threads) {
                    let title = self.t3.project_titles.get(&project).cloned()
                        .or_else(|| self.projects.iter().find(|p| p.id == project).map(|p| p.title.clone()))
                        .unwrap_or_else(|| project.clone());
                    let closed = self.t3.collapsed.contains(&project);
                    let (rect, response) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect_filled(rect, 9, PAPER.gamma_multiply(0.06 * hover));
                    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), Vec2::splat(16.0)), Icon::Folder, PAPER);
                    let name_rect = Rect::from_min_max(
                        pos2(rect.left() + 32.0, rect.top() + 5.0),
                        pos2(rect.right() - 51.0, rect.bottom() - 5.0),
                    );
                    let target = RenameTarget::Project(project.clone());
                    let editing = !self.t3.project_title_busy && sidebar_name(
                        ui, &response, name_rect, target.clone(), &title,
                        &mut self.t3.rename, &mut accepted_name,
                    );
                    if !editing {
                        ui.painter().with_clip_rect(name_rect).text(
                            name_rect.left_center(), Align2::LEFT_CENTER, &title, font(15.0, "dm-bold"), PAPER,
                        );
                    }
                    let response = labeled(response, &title);
                    response.context_menu(|ui| {
                        if ui.add_enabled(!self.t3.project_title_busy, egui::Button::new("Renomear")).clicked() {
                            self.t3.rename = Some(Rename::start(target, &title));
                            ui.close();
                        }
                    });
                    let plus = Rect::from_center_size(pos2(rect.right() - 38.0, rect.center().y), Vec2::splat(22.0));
                    let plus_hit = ui.interact(plus, response.id.with("mais"), Sense::click());
                    if hover > 0.0 || plus_hit.hovered() {
                        icon(ui.painter(), plus.shrink(4.0), Icon::Plus, PALE.gamma_multiply(hover.max(if plus_hit.hovered() { 1.0 } else { 0.0 })));
                    }
                    icon(
                        ui.painter(),
                        Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(13.0)),
                        if closed { Icon::ChevronRight } else { Icon::ChevronDown },
                        PALE,
                    );
                    if plus_hit.on_hover_text("Nova thread neste projeto").clicked() {
                        action = Some(Action::Project(project.clone()));
                    } else if response.clicked() && (!editing || response.double_clicked()) {
                        if closed {
                            self.t3.collapsed.remove(&project);
                        } else {
                            self.t3.collapsed.insert(project.clone());
                        }
                    }
                    if closed {
                        continue;
                    }
                    for index in list {
                        let thread = &self.threads[index];
                        let selected = self.current.as_deref() == Some(thread.id.as_str());
                        let running = self.runs.contains_key(&thread.id);
                        let (rect, response) = ui.allocate_exact_size(vec2(width, 48.0), Sense::click());
                        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                        if selected || hover > 0.0 {
                            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 10, PAPER.gamma_multiply(if selected { 0.12 } else { 0.06 * hover }));
                        }
                        if self.t3.foco.marks(&thread.id) {
                            ui.painter().rect_stroke(rect.shrink2(vec2(0.0, 1.0)), 10, Stroke::new(1.5_f32, MINT), StrokeKind::Inside);
                        }
                        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 17.0, rect.top() + 17.0), Vec2::splat(15.0)), Icon::Chat, PALE);
                        let text_x = rect.left() + 34.0;
                        let max = rect.right() - text_x - 24.0;
                        let target = RenameTarget::Thread(thread.id.clone());
                        let name_rect = Rect::from_min_size(pos2(text_x, rect.top() + 4.0), vec2(max, 24.0));
                        let editing = sidebar_name(ui, &response, name_rect, target.clone(), &thread.title,
                            &mut self.t3.rename, &mut accepted_name);
                        if !editing {
                            let mut name = thread.title.clone();
                            while name.chars().count() > 4 && ui.painter().layout_no_wrap(name.clone(), FontId::proportional(14.0), PAPER).size().x > max {
                                name = format!("{}…", name.chars().take(name.chars().count().saturating_sub(3)).collect::<String>().trim_end());
                            }
                            ui.painter().text(pos2(text_x, rect.top() + 16.0), Align2::LEFT_CENTER, name, FontId::proportional(14.0), PAPER);
                        }
                        let rel = relative_time(now_ms, stamp_ms(&thread.updated));
                        let rel = if thread.pinned { format!("Fixada · {rel}") } else { rel };
                        let mut x = text_x;
                        let small = FontId::proportional(12.0);
                        let rel_rect = ui.painter().text(pos2(x, rect.top() + 34.0), Align2::LEFT_CENTER, &rel, small.clone(), SIDE_MUTED);
                        x = rel_rect.right();
                        if thread.adds + thread.dels > 0 {
                            let dot = ui.painter().text(pos2(x + 5.0, rect.top() + 34.0), Align2::LEFT_CENTER, "·", small.clone(), SIDE_MUTED);
                            let add = ui.painter().text(pos2(dot.right() + 5.0, rect.top() + 34.0), Align2::LEFT_CENTER, format!("+{}", thread.adds), FontId::monospace(11.5), ADD_SIDE);
                            ui.painter().text(pos2(add.right() + 6.0, rect.top() + 34.0), Align2::LEFT_CENTER, format!("−{}", thread.dels), FontId::monospace(11.5), DEL_SIDE);
                        } else {
                            let dot = ui.painter().text(pos2(x + 5.0, rect.top() + 34.0), Align2::LEFT_CENTER, "·", small.clone(), SIDE_MUTED);
                            ui.painter().text(pos2(dot.right() + 5.0, rect.top() + 34.0), Align2::LEFT_CENTER, thread.target.label(), small, SIDE_MUTED);
                        }
                        let dot = pos2(rect.right() - 12.0, rect.center().y);
                        if running {
                            let pulse = 0.5 + 0.5 * ((m.now * 5.0) as f32).sin();
                            ui.painter().circle_filled(dot, 4.0 + pulse * 1.5, AMBER);
                            ui.ctx().request_repaint_after(Duration::from_millis(60));
                        } else if thread.failed() {
                            ui.painter().circle_filled(dot, 4.0, Color32::from_rgb(255, 120, 100));
                        } else if !thread.messages.is_empty() {
                            ui.painter().circle_filled(dot, 4.0, MINT);
                        }
                        let response = labeled(response, &thread.title);
                        if !editing && response.clicked() {
                            action = Some(Action::OpenThread(thread.id.clone()));
                        }
                        let id = thread.id.clone();
                        let (pinned, busy) = (thread.pinned, running);
                        super::atalhos::abrir_menu_pedido(ui.ctx(), &response, &id);
                        response.context_menu(|ui| {
                            if ui.button("Renomear").clicked() {
                                self.t3.rename = Some(Rename::start(target, &thread.title));
                                ui.close();
                            }
                            if ui.button(if pinned { "Desafixar" } else { "Fixar no topo do projeto" }).clicked() {
                                mark = Some((id.clone(), if pinned { "desafixar" } else { "fixar" }));
                                ui.close();
                            }
                            if ui.add_enabled(!busy, egui::Button::new("Arquivar")).on_disabled_hover_text("Espere o turno terminar para arquivar.").clicked() {
                                mark = Some((id.clone(), "arquivar"));
                                ui.close();
                            }
                            if ui.button("Apagar esta thread do Rizoma").clicked() {
                                delete = Some(id.clone());
                                ui.close();
                            }
                        });
                    }
                    ui.add_space(8.0);
                }
                let archived = crate::threads::archived_list(&self.threads);
                if !archived.is_empty() {
                    const KEY: &str = "__arquivadas_aberto__";
                    let open = self.t3.collapsed.contains(KEY);
                    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect_filled(rect, 9, PAPER.gamma_multiply(0.06 * hover));
                    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, format!("Arquivadas ({})", archived.len()), font(13.5, "dm-bold"), SIDE_MUTED);
                    icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(13.0)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, PALE);
                    if labeled(response, "Arquivadas").clicked() {
                        if open {
                            self.t3.collapsed.remove(KEY);
                        } else {
                            self.t3.collapsed.insert(KEY.to_owned());
                        }
                    }
                    if open {
                        for index in archived {
                            let thread = &self.threads[index];
                            let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
                            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 9, PAPER.gamma_multiply(0.06 * hover));
                            let target = RenameTarget::Thread(thread.id.clone());
                            let name_rect = rect.shrink2(vec2(16.0, 3.0));
                            let editing = sidebar_name(ui, &response, name_rect, target.clone(), &thread.title,
                                &mut self.t3.rename, &mut accepted_name);
                            if !editing {
                                let mut name = thread.title.clone();
                                while name.chars().count() > 4 && ui.painter().layout_no_wrap(name.clone(), FontId::proportional(13.5), SIDE_MUTED).size().x > rect.width() - 28.0 {
                                    name = format!("{}…", name.chars().take(name.chars().count().saturating_sub(3)).collect::<String>().trim_end());
                                }
                                ui.painter().text(pos2(rect.left() + 16.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.5), SIDE_MUTED);
                            }
                            let response = labeled(response, &thread.title);
                            if !editing && response.clicked() {
                                action = Some(Action::OpenThread(thread.id.clone()));
                            }
                            let id = thread.id.clone();
                            response.context_menu(|ui| {
                                if ui.button("Renomear").clicked() {
                                    self.t3.rename = Some(Rename::start(target, &thread.title));
                                    ui.close();
                                }
                                if ui.button("Desarquivar").clicked() {
                                    mark = Some((id.clone(), "desarquivar"));
                                    ui.close();
                                }
                                if ui.button("Apagar esta thread do Rizoma").clicked() {
                                    delete = Some(id.clone());
                                    ui.close();
                                }
                            });
                        }
                    }
                    ui.add_space(8.0);
                }
            });
        // Rodapé: atalhos para as outras áreas e o estado ao vivo.
        let width = ui.available_width();
        let (line, _) = ui.allocate_exact_size(vec2(width, 9.0), Sense::hover());
        ui.painter().line_segment([pos2(line.left() + 4.0, line.center().y), pos2(line.right() - 4.0, line.center().y)], Stroke::new(1.0_f32, PALE.gamma_multiply(0.25)));
        for (which, label, overlay) in [(Icon::Gear, "Automações", super::agentico::Overlay::Automacao), (Icon::Bars, "Uso", super::agentico::Overlay::Uso)] {
            let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
            let on = self.ag.overlay == Some(overlay);
            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
            ui.painter().rect_filled(rect, 9, if on { MINT.gamma_multiply(0.22) } else { PAPER.gamma_multiply(0.07 * hover) });
            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(16.0)), which, PAPER);
            ui.painter().text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(15.0), PAPER);
            if labeled(response, label).clicked() {
                self.open_overlay(ui.ctx(), overlay);
            }
        }
        let (rect, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
        let live = self.fontes.is_some();
        ui.painter().circle_filled(pos2(rect.left() + 16.0, rect.center().y), 3.5, if live { MINT } else { SIDE_MUTED });
        let text = match &self.fontes {
            Some(f) => format!("ao vivo · {} bots · {} rotinas ativas", f.bots.len(), f.routines.iter().filter(|r| r.active).count()),
            None => "lendo o ecossistema…".into(),
        };
        ui.painter().text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(11.5), SIDE_MUTED);
        if let Some(edit) = accepted_name {
            self.save_sidebar_name(ui.ctx(), edit);
        }
        if let Some((id, what)) = mark {
            self.mark_thread(&id, what);
        }
        if let Some(id) = delete {
            if let Some(run) = self.runs.remove(&id)
                && let Some(session) = &run.session
            {
                session.cancel();
            }
            self.threads.retain(|t| t.id != id);
            if self.current.as_deref() == Some(id.as_str()) {
                self.current = None;
            }
            self.save_threads();
        }
        if let Some(action) = action {
            self.run_action(ui.ctx(), action);
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // Conversa
    // ------------------------------------------------------------------------------------------------------------

    fn sidebar_toggle(&mut self, ui: &mut Ui) {
        if !self.t3.side_open {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
            icon(ui.painter(), rect.shrink(6.0), Icon::Sidebar, if response.hovered() { c_ink() } else { c_muted() });
            if response.on_hover_text("Mostrar a barra lateral (Ctrl+B)").clicked() {
                self.t3.side_open = true;
            }
        }
    }

    /// O conteúdo do menu "Abrir em" (terminal com o CLI, Claude interativo, Explorador, caminho da pasta).
    fn open_in_menu(&mut self, ui: &mut Ui, thread: &Thread) {
        ui.set_min_width(250.0);
        let opened = match &thread.target {
            Target::Cli { label } | Target::Agent { cli: label, .. } => Some(label.clone()),
            Target::Bot { .. } => None,
        };
        if let Some(label) = opened
            && let Some(Harness { delivery: harness::Delivery::Cli { exe, style }, .. }) = self.harnesses.iter().find(|h| h.label == label).cloned()
        {
            // Com texto no compositor, o terminal abre a sessão interativa já com o pedido.
            let request = self.composer.trim().to_owned();
            let text = if request.is_empty() { format!("Terminal com {label}") } else { format!("Terminal com {label}, já com o pedido") };
            if ui.button(text).clicked() {
                let dir = std::path::PathBuf::from(&thread.cwd);
                let prompt = (!request.is_empty()).then(|| crate::threads::prompt_with(&request, &self.contexts, &crate::t3::composer::mentions(&request), &thread.project));
                // Abrir processo com a pasta no Drive pode demorar: fora da thread da janela.
                let ok = format!("{label} abriu num terminal novo.");
                self.background(ui.ctx(), move || {
                    match &prompt {
                        None => harness::open_cli(&exe, &dir),
                        Some(prompt) => harness::launch_cli(&exe, style, prompt, &dir),
                    }
                    .map_err(|e| e.to_string())
                }, move |d, result| match result {
                    Ok(()) => d.notice(ok, false),
                    Err(error) => d.notice(error, true),
                });
                ui.close();
            }
        }
        // A mesma conversa no Claude interativo: você digita no TUI de verdade, na mesma sessão.
        if let (Target::Cli { label } | Target::Agent { cli: label, .. }, Some(session)) = (&thread.target, &thread.session)
            && label == "Claude Code"
            && let Some(exe) = self.claude_exe()
            && ui.button("Continuar esta conversa no Claude interativo (TUI)")
                .on_hover_text("Abre o Claude Code num terminal com --resume desta sessão e a conta da thread. Em medições publicadas (futin/claude-agents-dashboard#143), o uso interativo consumiu menos da janela de 5 horas por token que o headless.")
                .clicked()
        {
            let env = self.account_env(&thread);
            let (dir, session) = (std::path::PathBuf::from(&thread.cwd), session.clone());
            self.background(ui.ctx(), move || harness::resume_cli(&exe, &dir, &session, &env).map_err(|e| e.to_string()), |d, result| match result {
                Ok(()) => d.notice("O Claude interativo abriu num terminal novo, na mesma sessão.", false),
                Err(error) => d.notice(error, true),
            });
            ui.close();
        }
        if ui.button("Explorador de arquivos").clicked() {
            let _ = std::process::Command::new("explorer.exe").arg(&thread.cwd).spawn();
            ui.close();
        }
        if !thread.worktree_from.is_empty() {
            ui.label(bold("Worktree Git", 12.5, TEAL)).on_hover_text(&thread.worktree_from);
        }
        if ui.button("Copiar o caminho da pasta").clicked() {
            ui.ctx().copy_text(thread.cwd.clone());
            ui.close();
        }
    }

    /// Faz uma ação do cabeçalho da conversa (pílula ou item do menu "…").
    fn header_action(&mut self, ctx: &egui::Context, index: usize, action: HeaderAction) {
        match action {
            HeaderAction::Diff => self.run_action(ctx, Action::ToggleDiff),
            HeaderAction::Terminal => self.run_action(ctx, Action::ToggleTerminal),
            HeaderAction::Git => self.open_git(ctx, index),
            HeaderAction::Preview => self.open_preview(ctx, index),
            HeaderAction::Interactive => self.open_interactive_preview(ctx, index),
            HeaderAction::Capture => self.open_capture(ctx, index),
            HeaderAction::OpenIn => {}
        }
    }

    /// Botões do cabeçalho da conversa, como no `ChatHeader` do T3 Code: as ações principais em pílula (Diff, Terminal,
    /// Commit e PR, Abrir em, nessa prioridade) e o resto no menu "…". Com pouca largura, as pílulas que não cabem
    /// também vão para o menu, e o título nunca fica coberto. `room` é a largura que os botões podem ocupar.
    fn chat_buttons(&mut self, ui: &mut Ui, index: usize, thread: &Thread, room: f32) {
        ui.spacing_mut().item_spacing = vec2(HEADER_GAP, 6.0);
        let bot = matches!(thread.target, Target::Bot { .. });
        let diff_label = if thread.adds + thread.dels > 0 { format!("Diff  +{} −{}", thread.adds, thread.dels) } else { "Diff".to_owned() };
        let actions = HeaderAction::for_thread(bot);
        let widths: Vec<f32> = actions.pills.iter().map(|a| pill_width(ui, if *a == HeaderAction::Diff { &diff_label } else { a.label() })).collect();
        let shown = header_fit(room, &widths);
        let overflow: Vec<HeaderAction> = actions.pills[shown..].iter().rev().chain(actions.menu.iter()).copied().collect();
        // Da direita para a esquerda: "…" na ponta, depois Diff, Terminal, Commit e PR, Abrir em.
        if !overflow.is_empty() {
            let more = more_button(ui);
            Popup::menu(&more).align(RectAlign::BOTTOM_END).gap(6.0).show(|ui| {
                ui.set_min_width(220.0);
                for action in &overflow {
                    if *action == HeaderAction::OpenIn {
                        ui.menu_button("Abrir em", |ui| self.open_in_menu(ui, thread));
                    } else if ui.button(action.label()).on_hover_text(action.hint()).clicked() {
                        self.header_action(ui.ctx(), index, *action);
                        ui.close();
                    }
                }
            });
        }
        for action in &actions.pills[..shown] {
            let active = match action {
                HeaderAction::Diff => self.t3.diff_open,
                HeaderAction::Terminal => self.t3.term_open,
                HeaderAction::Git => self.ag.overlay == Some(super::agentico::Overlay::Git),
                _ => false,
            };
            let label = if *action == HeaderAction::Diff { diff_label.as_str() } else { action.label() };
            let response = pill_button(ui, action.icon(), label, active).on_hover_text(action.hint());
            if *action == HeaderAction::OpenIn {
                Popup::menu(&response).align(RectAlign::BOTTOM_END).gap(6.0).show(|ui| {
                    ui.set_min_width(250.0);
                    self.open_in_menu(ui, thread);
                });
            } else if response.clicked() {
                self.header_action(ui.ctx(), index, *action);
            }
        }
    }

    fn t3_chat(&mut self, ui: &mut Ui, index: usize) {
        let thread = self.threads[index].clone();
        let git = self.t3.git.get(&thread.cwd).cloned().flatten();
        // Cabeçalho do t3code (`ChatHeader`): título de 15 px, linha de contexto cinza de 12 px e borda fina embaixo.
        egui::TopBottomPanel::top("t3-cabecalho")
            .show_separator_line(true)
            .frame(Frame::new().fill(c_paper()).inner_margin(Margin { left: 20, right: 16, top: 8, bottom: 6 }))
            .show_inside(ui, |ui| {
                // Uma linha só, como no T3: o título fica com pelo menos `HEADER_TITLE_MIN` e os botões que não cabem
                // vão para o menu "…".
                ui.horizontal(|ui| {
                    self.sidebar_toggle(ui);
                    let room = (ui.available_width() - HEADER_TITLE_MIN).max(0.0);
                    let right = ui.max_rect().right();
                    let top = ui.cursor().min.y;
                    // Os botões primeiro (da direita para a esquerda), para o título saber quanto sobra.
                    let row = Rect::from_min_max(pos2(right - room, top), pos2(right, top + 46.0));
                    // Filho solto (não ocupa lugar na linha): o título continua começando à esquerda.
                    let mut strip = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center)));
                    self.chat_buttons(&mut strip, index, &thread, room);
                    let buttons = strip.min_rect();
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let title_room = (buttons.left() - ui.cursor().min.x - 16.0).max(80.0);
                        ui.set_max_width(title_room);
                        ui.add(egui::Label::new(bold(&thread.title, 15.0, c_ink())).truncate());
                        let project = self.projects.iter().find(|p| p.id == thread.project).map(|p| p.title.clone()).unwrap_or_else(|| thread.project.clone());
                        let mut parts = vec![project];
                        match &thread.target {
                            Target::Cli { .. } | Target::Agent { .. } => {
                                if let Some(branch) = git.as_ref().and_then(|g| g.branch.clone()) {
                                    parts.push(branch);
                                } else if let Some(name) = std::path::Path::new(&thread.cwd).file_name() {
                                    parts.push(name.to_string_lossy().into_owned());
                                }
                                if let Target::Agent { cli, .. } = &thread.target {
                                    parts.push(format!("agente · {cli}"));
                                }
                            }
                            Target::Bot { .. } => parts.push("bot do OpenBot".into()),
                        }
                        ui.add(egui::Label::new(RichText::new(parts.join("  ·  ")).size(12.0).color(c_muted())).truncate());
                    });
                });
            });
        egui::TopBottomPanel::bottom("t3-compositor")
            .show_separator_line(false)
            .frame(Frame::new().fill(c_paper()).inner_margin(Margin { left: 0, right: 0, top: 4, bottom: 14 }))
            .show_inside(ui, |ui| {
                let full = ui.available_width();
                let lane = (full - 40.0).min(LANE);
                ui.horizontal(|ui| {
                    ui.add_space(((full - lane) / 2.0).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(lane);
                        self.capture_hint(ui, index);
                        self.approval_ui(ui, index);
                        self.queue_ui(ui, index);
                        self.t3_composer(ui, Some(index));
                    });
                });
            });
        egui::CentralPanel::default().frame(Frame::new().fill(c_paper())).show_inside(ui, |ui| self.t3_timeline(ui, index));
    }

    fn parsed_diff(&mut self, key: &str, text: &str) -> Arc<Vec<FileDiff>> {
        self.parsed_diff_total(key, text).0
    }

    /// O diff de uma resposta e o total dele, lidos uma vez por versão do texto (não a cada quadro).
    fn parsed_diff_total(&mut self, key: &str, text: &str) -> (Arc<Vec<FileDiff>>, diff::Stat) {
        if let Some((len, files, total)) = self.t3.parsed.get(key)
            && *len == text.len()
        {
            return (files.clone(), *total);
        }
        let parsed = diff::parse_all(text);
        self.t3.parsed.insert(key.to_owned(), (text.len(), parsed.files.clone(), parsed.total));
        (parsed.files, parsed.total)
    }

    /// A conversa, como a timeline do t3code (`MessagesTimeline`): só as mensagens perto da área visível são
    /// desenhadas; as outras ocupam a altura medida da última vez. A thread não é mais copiada inteira a cada quadro:
    /// copia-se o cabeçalho dela e só as mensagens desenhadas.
    fn t3_timeline(&mut self, ui: &mut Ui, index: usize) {
        let messages = std::mem::take(&mut self.threads[index].messages);
        let mut thread = self.threads[index].clone();
        self.threads[index].messages = messages;
        let count = self.threads[index].messages.len();
        // `mark_seen` só olha o id e quantas mensagens há: uma sonda sem conteúdo basta.
        thread.messages = vec![crate::threads::Message::default(); count];
        self.mark_seen(&thread);
        thread.messages.clear();
        let run_started = self.runs.get(&thread.id).map(|r| r.started);
        let now = motion::get(ui.ctx()).now;
        let mut drawn = 0;
        egui::ScrollArea::vertical()
            .id_salt(("t3-conversa", &thread.id))
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                self.note_glide(ui);
                let top = ui.max_rect().top();
                // Uma margem acima e abaixo da área visível: a rolagem não mostra buraco antes do quadro seguinte.
                let wanted = viewport.expand2(vec2(0.0, 600.0));
                let full = ui.available_width();
                let lane = (full - 40.0).min(LANE);
                ui.horizontal_top(|ui| {
                    ui.add_space(((full - lane) / 2.0).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(lane);
                        ui.add_space(10.0);
                        self.group_tabs(ui, index);
                        if count == 0 {
                            ui.label(RichText::new("Envie uma mensagem para começar a conversa.").color(c_muted()));
                        }
                        for at in 0..count {
                            let key = format!("{}#{at}", thread.id);
                            let last = at + 1 == count;
                            let sig = timeline_sig(&self.threads[index].messages[at], lane);
                            let y = ui.cursor().top() - top;
                            let cached = self.t3.heights.get(&key).filter(|(s, _)| *s == sig).map(|(_, h)| *h);
                            if let Some(height) = cached
                                && at + 2 < count
                                && (y + height < wanted.top() || y > wanted.bottom())
                            {
                                ui.allocate_space(vec2(lane, height));
                                ui.add_space(14.0);
                                continue;
                            }
                            drawn += 1;
                            let message = self.threads[index].messages[at].clone();
                            let before = ui.cursor().top();
                            // Cada mensagem nova sobe e aparece (as que já estavam na tela não animam).
                            let t = self.appear(ui, &thread.id, &key);
                            ui.scope(|ui| {
                                ui.multiply_opacity(t);
                                ui.add_space(10.0 * (1.0 - t));
                                match message.role {
                                    Role::User => self.user_bubble(ui, &message, lane, if run_started.is_none() { Some(at) } else { None }),
                                    Role::Note => {
                                        // Aviso do sistema (ex.: "Conversa passada de X para Y"): quebra a linha dentro da coluna.
                                        ui.horizontal_top(|ui| {
                                            let (r, _) = ui.allocate_exact_size(vec2((lane * 0.12).min(56.0), 18.0), Sense::hover());
                                            ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
                                            ui.add(egui::Label::new(RichText::new(&message.text).italics().size(13.0).color(c_muted())).wrap());
                                        });
                                    }
                                    Role::Agent => self.agent_message(ui, &thread, at, &message, last, lane, if last { run_started.map(|s| (now - s).max(0.0)) } else { None }),
                                }
                            });
                            if t >= 1.0 {
                                self.t3.heights.insert(key, (sig, ui.cursor().top() - before));
                            }
                            ui.add_space(14.0);
                        }
                        ui.add_space(6.0);
                    });
                });
            });
        self.t3.drawn = drawn;
    }

    /// A mensagem de quem pede: bolha à direita, com no máximo 80% da coluna.
    /// `editable`: a posição do pedido quando dá para editar ("Editar daqui", como o t3code).
    fn user_bubble(&mut self, ui: &mut Ui, message: &crate::threads::Message, lane: f32, editable: Option<usize>) {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            Frame::new().fill(crate::tema::c_bubble()).corner_radius(CornerRadius { nw: 16, ne: 16, sw: 16, se: 6 }).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_max_width(lane * 0.8 - 28.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.add(egui::Label::new(RichText::new(&message.text).size(15.0).color(c_ink())).wrap().selectable(true));
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        ui.label(RichText::new(clock(&message.at)).size(11.5).color(crate::tema::c_link()));
                        if let Some(at) = editable
                            && labeled(ui.add(egui::Button::new(RichText::new("Editar").size(11.5).color(crate::tema::c_link())).frame(false)), "Editar este pedido").on_hover_text("Editar este pedido e refazer a conversa a partir dele").clicked()
                        {
                            self.start_edit(at);
                        }
                    });
                });
            });
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn agent_message(&mut self, ui: &mut Ui, thread: &Thread, at: usize, message: &crate::threads::Message, last: bool, lane: f32, running: Option<f64>) {
        let key = format!("{}#{at}", thread.id);
        let live = running.is_some() && message.ok.is_none();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (tile, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            ui.painter().circle_filled(tile.center(), 18.0, MINT);
            crate::ecosystem::draw_logo(ui.painter(), &self.logos, target_logo(&thread.target), tile.shrink(6.0), 1.0);
            ui.vertical(|ui| {
                ui.set_width(lane - 48.0);
                ui.horizontal(|ui| {
                    ui.label(bold(thread.target.label(), 15.5, c_ink()));
                    ui.label(RichText::new(clock(&message.at)).size(12.5).color(c_muted()));
                    if message.ok == Some(false) {
                        tag(ui, "com erro", CORAL.gamma_multiply(0.22), DEEP);
                    }
                    if !message.model.is_empty() {
                        tag(ui, &crate::t3::models::versioned_label(&message.model, ""), PALE.gamma_multiply(0.6), DEEP);
                    }
                    if message.reverted {
                        tag(ui, "desfeito", AMBER.gamma_multiply(0.25), DEEP);
                    }
                });
                self.thinking_ui(ui, &key, message, live);
                // Grupo de trabalho: recolhido depois de pronto, aberto enquanto trabalha.
                let steps = message.tools.len();
                if self.t3.rec.tools.shows_thinking_label(live) {
                    ui.label(RichText::new("Pensando…").size(13.5).color(c_muted()));
                }
                if self.t3.rec.tools.shows_group(steps, live, message.ok) {
                    let open = if live { !self.t3.closed_groups.contains(&key) } else { self.t3.open_groups.contains(&key) };
                    let label = if live {
                        let secs = running.unwrap_or(0.0) as u64;
                        if steps > 0 {
                            format!("Trabalhando há {} · {}", elapsed_label(secs), passos(steps))
                        } else {
                            format!("Trabalhando há {}", elapsed_label(secs))
                        }
                    } else if message.secs > 0.0 {
                        format!("Trabalhou por {} · {}", duration_label((message.secs * 1000.0) as u64), passos(steps))
                    } else {
                        format!("Trabalhou · {}", passos(steps))
                    };
                    let galley = ui.painter().layout_no_wrap(label, FontId::proportional(13.5), c_ink());
                    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 48.0, 32.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect_filled(rect, CONTROL_RADIUS, mix(c_card(), c_bright(), hover));
                    ui.painter().rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0_f32, mix(c_line(), TEAL, hover)), StrokeKind::Inside);
                    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(12.0)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, c_ink());
                    let shine = if live { 0.55 + 0.45 * ((ui.ctx().input(|i| i.time) * 3.0) as f32).sin().abs() } else { 1.0 };
                    ui.painter().galley(pos2(rect.left() + 32.0, rect.center().y - galley.size().y / 2.0), galley, c_ink().gamma_multiply(shine));
                    if response.clicked() {
                        let (set, other) = if live { (&mut self.t3.closed_groups, open) } else { (&mut self.t3.open_groups, !open) };
                        if other {
                            set.insert(key.clone());
                        } else {
                            set.remove(&key);
                        }
                    }
                    if open {
                        let skip = steps.saturating_sub(60);
                        for (i, tool) in message.tools.iter().enumerate().skip(skip) {
                            let (name, detail) = tool.split_once(" · ").unwrap_or((tool.as_str(), ""));
                            let active = live && i + 1 == steps;
                            let (kind, title) = step_title(name, detail, active);
                            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::hover());
                            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(14.0)), step_icon(kind), c_muted());
                            let mut title = title;
                            let max = rect.width() - 44.0;
                            while title.chars().count() > 8 && ui.painter().layout_no_wrap(title.clone(), FontId::proportional(13.5), c_muted()).size().x > max {
                                title = format!("{}…", title.chars().take(title.chars().count().saturating_sub(4)).collect::<String>().trim_end());
                            }
                            ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(13.5), if active { c_ink() } else { c_muted() });
                            if !detail.is_empty() {
                                response.on_hover_text(detail);
                            }
                        }
                    }
                    ui.add_space(4.0);
                }
                self.subagents_ui(ui, &key, message, live);
                self.todos_ui(ui, message);
                if message.text.is_empty() && live {
                    if steps == 0 && message.thinking.is_empty() {
                        ui.label(RichText::new("Esperando a primeira resposta…").size(14.0).color(c_muted()));
                    }
                } else {
                    markdown(ui, &message.text);
                }
                // Arquivos alterados, com +/− quando há diff.
                let (files, diff_total) = self.parsed_diff_total(&key, &message.diff);
                let mut paths: Vec<String> = files.iter().map(|f| f.path().to_owned()).collect();
                for file in &message.files {
                    let short = file.replace('\\', "/");
                    if !paths.iter().any(|p| short.ends_with(p.as_str()) || p.ends_with(short.as_str())) {
                        paths.push(short);
                    }
                }
                if !paths.is_empty() {
                    ui.add_space(6.0);
                    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                            icon(ui.painter(), r, Icon::File, c_ink());
                            ui.label(bold(if paths.len() == 1 { "1 arquivo alterado".to_owned() } else { format!("{} arquivos alterados", paths.len()) }, 15.0, c_ink()));
                            let total = diff_total;
                            if !total.is_zero() {
                                stat_text(ui, total.additions, total.deletions, 12.5);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if !files.is_empty() && ghost_button(ui, Icon::Branch, "Abrir diff").clicked() {
                                    self.t3.diff_open = true;
                                    self.t3.diff.live = false;
                                }
                            });
                        });
                        for path in paths.iter().take(14) {
                            let stat = files.iter().find(|f| f.path() == path).map(|f| (f.additions, f.deletions));
                            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::click());
                            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.1);
                            ui.painter().rect_filled(rect, 7, c_ink().gamma_multiply(0.05 * hover));
                            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(14.0)), Icon::File, c_muted());
                            ui.painter().text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, path, FontId::monospace(13.0), c_ink());
                            if let Some((adds, dels)) = stat {
                                let del = ui.painter().text(pos2(rect.right() - 6.0, rect.center().y), Align2::RIGHT_CENTER, format!("−{dels}"), FontId::monospace(12.5), crate::tema::c_del_fg());
                                ui.painter().text(pos2(del.left() - 8.0, rect.center().y), Align2::RIGHT_CENTER, format!("+{adds}"), FontId::monospace(12.5), crate::tema::c_add_fg());
                            }
                            if response.clicked() && stat.is_some() {
                                self.t3.diff_open = true;
                                self.t3.diff.live = false;
                                self.t3.diff.picked = Some(path.clone());
                            }
                        }
                        if paths.len() > 14 {
                            ui.label(RichText::new(format!("mais {} no diff completo", paths.len() - 14)).size(12.5).color(c_muted()));
                        }
                    });
                }
                if message.ok.is_some() {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if ghost_button(ui, Icon::Copy, "Copiar").clicked() {
                            ui.ctx().copy_text(message.text.clone());
                            self.notice("Resposta copiada.", false);
                        }
                        if ghost_button(ui, Icon::Branch, "Bifurcar").on_hover_text("Abre uma conversa nova com o histórico até esta mensagem; a original não muda.").clicked()
                            && let Some(index) = self.threads.iter().position(|t| t.id == thread.id)
                        {
                            self.fork_thread(index, at);
                        }
                        if ghost_button(ui, Icon::Copy, "Citar").on_hover_text("Cita esta resposta no compositor").clicked() {
                            self.composer = crate::t3::rascunho::quote_into(&self.composer, &message.text, 40);
                            self.t3.focus_composer = true;
                        }
                        if last && ghost_button(ui, Icon::Memory, "Guardar na memória").clicked() {
                            self.draft = Some(Draft {
                                memory: true,
                                memory_project: Some(thread.project.clone()),
                                title: format!("{} — {}", thread.title, thread.target.label()),
                                body: message.text.clone(),
                                source: format!("Rizoma / Início / thread {}", thread.id),
                            });
                        }
                        if let Some(index) = self.threads.iter().position(|t| t.id == thread.id) {
                            self.revert_button(ui, index, at);
                        }
                        if !message.usage.is_empty() {
                            ui.add_space(8.0);
                            ui.label(RichText::new(&message.usage).size(12.0).color(c_muted()));
                        }
                    });
                }
            });
        });
    }

    // ------------------------------------------------------------------------------------------------------------
    // Compositor
    // ------------------------------------------------------------------------------------------------------------

    pub(super) fn stop_run(&mut self, index: usize) {
        let thread = &self.threads[index];
        let is_bot = matches!(thread.target, Target::Bot { .. });
        if let Some(session) = self.runs.get(&thread.id).and_then(|run| run.session.as_ref()) {
            session.cancel();
            return;
        }
        self.runs.remove(&thread.id);
        if let Some(message) = self.threads[index].messages.last_mut() {
            message.ok = Some(false);
            let note = if is_bot { "Parei de acompanhar. A tarefa continua no OpenBot." } else { "Parado por você." };
            if !message.text.is_empty() {
                message.text.push_str("\n\n");
            }
            message.text.push_str(note);
        }
        self.save_threads();
    }

    fn approval_ui(&mut self, ui: &mut Ui, index: usize) {
        let id = self.threads[index].id.clone();
        let Some(session) = self.runs.get(&id).and_then(|run| run.session.as_ref()) else { return; };
        let Some(approval) = session.approval() else {
            if self.runs.get(&id).is_some_and(|run| run.verifying) {
                ui.label(bold("Verificando o resultado…", 12.0, TEAL));
            }
            return;
        };
        let mut decision = None;
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(12).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(bold(format!("Autorizar {}?", approval.tool), 14.0, c_ink()));
            egui::ScrollArea::vertical().id_salt((&id, &approval.id)).max_height(140.0).show(ui, |ui| {
                ui.label(RichText::new(&approval.detail).monospace().size(12.0));
            });
            ui.horizontal(|ui| {
                if ui.button("Autorizar uma vez").clicked() { decision = Some(true); }
                if ui.button("Recusar").clicked() { decision = Some(false); }
            });
        });
        if let Some(decision) = decision
            && let Err(error) = session.decide(&approval.id, decision)
        { self.notice(error, true); }
    }

    fn verification_menu(&mut self, ui: &mut Ui, index: Option<usize>, running: bool) {
        let id = index.map(|i| self.threads[i].id.clone()).unwrap_or_default();
        let active = index.map(|i| &self.threads[i].verify_command).unwrap_or(&self.t3.new_verify_command).clone();
        let label = if active.is_empty() { "Configurar verificação" } else { "Comando de verificação" };
        ui.menu_button(label, |ui| {
            ui.set_min_width(330.0);
            ui.label("Executa na pasta da conversa antes de concluir. O comando pode ler a resposta pelo stdin.");
            if self.t3.verify_edit.as_ref().is_none_or(|(owner, _)| owner != &id) {
                let command = if active.is_empty() { String::new() } else { serde_json::to_string(&active).unwrap_or_default() };
                self.t3.verify_edit = Some((id, command));
            }
            let (_, draft) = self.t3.verify_edit.as_mut().expect("editor inicializado");
            ui.add_enabled(!running, egui::TextEdit::singleline(draft).margin(Margin::symmetric(10, 7)).desired_width(330.0)
                .hint_text("[\"cargo\",\"test\",\"--locked\"]"));
            let parsed = crate::verify::parse_command(draft);
            if let Err(error) = &parsed { ui.label(error); }
            if ui.add_enabled(!running && parsed.is_ok(), egui::Button::new("Salvar")).clicked()
                && let Ok(command) = parsed
            {
                if let Some(index) = index {
                    self.threads[index].verify_command = command;
                    self.save_threads();
                } else {
                    self.t3.new_verify_command = command;
                }
                ui.close();
            }
        });
    }

    fn t3_composer(&mut self, ui: &mut Ui, current: Option<usize>) {
        let fixed = current.map(|i| self.threads[i].target.clone());
        let target = fixed.clone().or_else(|| self.target.clone());
        let running = current.is_some_and(|i| self.runs.contains_key(&self.threads[i].id));
        let cli_label = match &target {
            Some(Target::Cli { label }) => Some(label.clone()),
            Some(Target::Agent { cli, .. }) => Some(cli.clone()),
            _ => None,
        };
        let is_cli = cli_label.is_some();
        let supports_approval = match cli_label.as_deref() {
            Some("Claude Code") => true,
            Some("Codex CLI") => !self.isolated,
            _ => false,
        };
        let can_steer = current.and_then(|index| self.runs.get(&self.threads[index].id))
            .and_then(|run| run.session.as_ref()).is_some_and(|s| s.can_steer());
        let composer_rect = Frame::new()
            .fill(c_card())
            .stroke(Stroke::new(1.0_f32, c_line()))
            // `--shadow-composer` do t3code: sombra curta, quase só a borda.
            .corner_radius(14)
            .shadow(Shadow { offset: [0, 1], blur: 3, spread: 0, color: c_ink().gamma_multiply(0.06) })
            .inner_margin(Margin { left: 16, right: 12, top: 12, bottom: 10 })
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if !self.contexts.is_empty() || !self.ag.images.is_empty() {
                    self.context_chips(ui);
                    ui.add_space(4.0);
                }
                self.ditado_indicador(ui);
                if let Some(index) = current {
                    self.pergunta_painel(ui, index);
                }
                self.related_ui(ui);
                let hint = match &target {
                    Some(t) if running => format!("{} está trabalhando… Enter põe na fila", t.label()),
                    Some(t) => format!("Escreva para {}… @ arquivo · / comando", t.label()),
                    None => "Escolha um destino abaixo…".into(),
                };
                self.edit_banner(ui);
                let picked = self.menu_keys(ui);
                let edit = ui.add(
                    egui::TextEdit::multiline(&mut self.composer)
                        .id(Id::new(super::agentico::COMPOSER_ID))
                        .frame(false)
                        .hint_text(RichText::new(hint).color(c_muted()))
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .font(FontId::proportional(15.5))
                        .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)),
                );
                if self.t3.focus_composer && self.t3.palette.is_none() {
                    edit.request_focus();
                    self.t3.focus_composer = false;
                }
                let menu_open = !self.ag.menu.is_empty() || picked.is_some();
                self.composer_menu(ui, &edit, picked);
                self.recursos_do_compositor(ui, &edit, menu_open);
                let enter = !menu_open && edit.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
                ui.add_space(4.0);
                // Compacto (pílulas só com ícone) quando a linha inteira, medida no quadro anterior sem compactar, não
                // cabe: assim o spinner e o clipe nunca cobrem o seletor de acesso (janela de 1024 px, diff aberto).
                let need_id = Id::new("t3-compositor-precisa");
                let need: f32 = ui.data(|d| d.get_temp(need_id)).unwrap_or(0.0);
                let compact = ui.available_width() < need.max(600.0);
                ui.data_mut(|d| d.insert_temp(Id::new("t3-compacto"), compact));
                ui.horizontal(|ui| {
                    let row_left = ui.cursor().min.x;
                    ui.spacing_mut().item_spacing.x = if compact { 6.0 } else { 8.0 };
                    // Destino: CLI ou bot. Numa thread já aberta ele é fixo.
                    let label = target.as_ref().map(|t| t.label().to_owned()).unwrap_or_else(|| "Escolher".into());
                    // Clicável também numa conversa aberta: aí o menu passa a conversa para outro agente.
                    let pill = dropdown_pill(ui, &self.logos, target.as_ref().map(target_logo), None, &label, true);
                    if fixed.is_none() {
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(270.0);
                            ui.label(bold("Agentes de código", 12.0, c_muted()));
                            for destino in destinos_do_seletor(&self.harnesses) {
                                let on = matches!(&self.target, Some(Target::Cli { label }) if *label == destino.texto);
                                if ui.add_enabled(destino.enabled, egui::Button::selectable(on, &destino.texto)).clicked() {
                                    self.target = Some(Target::Cli { label: destino.texto });
                                    self.t3.model.clear();
                                    self.t3.effort.clear();
                                    ui.close();
                                }
                            }
                            ui.separator();
                            ui.label(bold("Agentes do Rizoma", 12.0, c_muted()));
                            for agent in self.agents.clone() {
                                let on = matches!(&self.target, Some(Target::Agent { id, .. }) if *id == agent.id);
                                if ui.selectable_label(on, format!("{} · {}", agent.name, agent.cli)).clicked() {
                                    self.target = Some(Target::Agent { id: agent.id, name: agent.name, cli: agent.cli });
                                    self.t3.model.clear();
                                    self.t3.effort.clear();
                                    ui.close();
                                }
                            }
                            if ui.button("Criar agente do Rizoma…").clicked() {
                                self.t3.agent_draft = true;
                                if self.t3.agent_cli.is_empty() {
                                    self.t3.agent_cli = "Claude Code".into();
                                }
                                ui.close();
                            }
                            ui.separator();
                            ui.label(bold("Bots do OpenBot", 12.0, c_muted()));
                            let bots = self.fontes.as_ref().map(|f| f.bots.clone()).unwrap_or_default();
                            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                for bot in bots {
                                    let on = matches!(&self.target, Some(Target::Bot { id, .. }) if *id == bot.id);
                                    if ui.selectable_label(on, format!("{} · {}", bot.name, crate::ecosystem::pretty(&bot.model))).clicked() {
                                        self.target = Some(Target::Bot { id: bot.id.clone(), name: bot.name.clone() });
                                        ui.close();
                                    }
                                }
                            });
                        });
                    } else if let Some(index) = current {
                        // Trocar de provedor no meio da conversa, levando o histórico (o handoff do t3code).
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(300.0);
                            ui.label(bold("Passar a conversa para…", 12.0, c_muted()));
                            ui.label(RichText::new("A próxima mensagem leva o pedido original e as mensagens recentes (até 16 mil bytes).").size(11.5).color(c_muted()));
                            let mut pick = None;
                            for destino in destinos_do_seletor(&self.harnesses) {
                                let on = matches!(&self.threads[index].target, Target::Cli { label } if *label == destino.texto);
                                if ui.add_enabled(destino.enabled && !on, egui::Button::selectable(on, &destino.texto)).clicked() {
                                    pick = Some(Target::Cli { label: destino.texto });
                                }
                            }
                            if !self.agents.is_empty() {
                                ui.separator();
                                for agent in self.agents.clone() {
                                    let on = matches!(&self.threads[index].target, Target::Agent { id, .. } if *id == agent.id);
                                    if ui.add_enabled(!on, egui::Button::selectable(on, format!("{} · {}", agent.name, agent.cli))).clicked() {
                                        pick = Some(Target::Agent { id: agent.id, name: agent.name, cli: agent.cli });
                                    }
                                }
                            }
                            if let Some(target) = pick {
                                self.handoff_to(index, target);
                                ui.close();
                            }
                        });
                    }
                    if is_cli {
                        let cli = cli_label.clone().unwrap_or_default();
                        self.ensure_catalog(ui.ctx(), &cli);
                        self.resolve_model(&cli);
                        let catalog = self.t3.catalogs.get(&cli).cloned();
                        let model_label = if self.t3.model.is_empty() {
                            catalog
                                .as_ref()
                                .and_then(|c| {
                                    c.default_model.as_ref().and_then(|id| c.models.iter().find(|m| &m.id == id).map(|m| m.label.clone()))
                                        .or_else(|| c.default_model.as_ref().map(|id| crate::t3::models::versioned_label(id, id)))
                                })
                                .map(|label| format!("Padrão · {label}"))
                                .unwrap_or_else(|| "Modelo padrão".into())
                        } else {
                            catalog
                                .as_ref()
                                .and_then(|c| c.models.iter().find(|m| m.id == self.t3.model).map(|m| m.label.clone()))
                                .unwrap_or_else(|| crate::t3::models::versioned_label(&self.t3.model, &self.t3.model))
                        };
                        let mut text = if self.t3.effort.is_empty() {
                            model_label
                        } else {
                            format!("{model_label} · {}", crate::t3::models::effort_label(&self.t3.effort).to_lowercase())
                        };
                        // A conta faz parte da escolha do modelo, como a instância do provedor no t3code.
                        let account = self.account_of(&current.map(|i| self.threads[i].account.clone()).unwrap_or_default());
                        if cli == "Claude Code" && !account.is_default() {
                            text = format!("{text} · {}", account.name);
                        }
                        let logo = crate::ecosystem::harness_logo(&cli);
                        let pill = dropdown_pill(ui, &self.logos, Some(logo), None, &text, true);
                        Popup::menu(&pill)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .align(RectAlign::TOP_START)
                            .gap(6.0)
                            .show(|ui| {
                                ui.set_min_width(320.0);
                                ui.set_max_width(380.0);
                                if cli == "Claude Code" {
                                    ui.label(bold("Conta do Claude", 12.0, c_muted()));
                                    for acc in self.ag.accounts.clone() {
                                        let label = self.ag_title(&acc);
                                        if ui.selectable_label(acc.id == account.id, label).clicked() {
                                            self.set_account(ui.ctx(), &acc.id);
                                        }
                                    }
                                    if small_btn(ui, "Gerenciar contas e uso…").clicked() {
                                        self.open_overlay(ui.ctx(), super::agentico::Overlay::Uso);
                                        ui.close();
                                    }
                                    ui.separator();
                                }
                                ui.label(bold("Modelo", 12.0, c_muted()));
                                let Some(catalog) = &catalog else {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(RichText::new("Lendo os modelos deste CLI…").size(13.0).color(c_muted()));
                                    });
                                    return;
                                };
                                // Sempre um modelo de verdade (pedido do Bernardo): sem a opção "Padrão do CLI".
                                let hidden = self.padroes().hidden_models;
                                let selected = self.t3.model.clone();
                                egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                                    for model in catalog.models.iter().filter(|m| !crate::padroes::is_hidden(&hidden, &m.id, &selected)) {
                                        if ui.selectable_label(self.t3.model == model.id, &model.label).on_hover_text(&model.id).clicked() {
                                            self.t3.model = model.id.clone();
                                            self.remember_padroes();
                                        }
                                    }
                                });
                                ui.separator();
                                ui.label(bold("Esforço", 12.0, c_muted()));
                                let model = (!self.t3.model.is_empty()).then(|| self.t3.model.clone());
                                let efforts = catalog.efforts_for(model.as_deref()).to_vec();
                                if efforts.is_empty() {
                                    ui.label(RichText::new("Este CLI não tem ajuste de esforço.").size(12.5).color(c_muted()));
                                    self.t3.effort.clear();
                                } else {
                                    if let Some(picked) = effort_track(ui, &self.t3.effort, &efforts) {
                                        self.t3.effort = picked;
                                        self.remember_padroes();
                                    }
                                    ui.label(RichText::new(effort_hint(&self.t3.effort)).size(12.0).color(c_muted()));
                                }
                                ui.label(RichText::new(format!("Fonte: {}", catalog.source)).size(11.5).color(c_muted()));
                            });
                        let mode_label = match self.t3.mode.as_str() {
                            "plan" => "Planejar",
                            "create" => "Criar",
                            _ => "Conversar",
                        };
                        let mode_icon = match self.t3.mode.as_str() {
                            "plan" => Icon::Check,
                            "create" => Icon::Pencil,
                            _ => Icon::Chat,
                        };
                        let pill = dropdown_pill(ui, &self.logos, None, Some(mode_icon), mode_label, true);
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(280.0);
                            ui.label(bold("Modo", 12.0, c_muted()));
                            if ui.selectable_label(self.t3.mode == "talk", "Conversar").on_hover_text("O agente responde e trabalha direto.").clicked() {
                                self.set_mode("talk");
                                ui.close();
                            }
                            if ui.selectable_label(self.t3.mode == "plan", "Planejar").on_hover_text("O agente só propõe um plano, sem alterar nada.").clicked() {
                                self.set_mode("plan");
                                ui.close();
                            }
                            if ui.selectable_label(self.t3.mode == "create", "Criar").on_hover_text("O agente implementa na pasta e confere.").clicked() {
                                self.set_mode("create");
                                ui.close();
                            }
                        });
                        let (perm_label, perm_icon) = if self.t3.mode == "plan" {
                            ("Só leitura", Icon::Lock)
                        } else {
                            match self.access.as_str() {
                                "full" => ("Acesso total", Icon::Terminal),
                                "edit" => ("Pode editar", Icon::Pencil),
                                "approve" => ("Pedir aprovação", Icon::Lock),
                                _ => ("Só leitura", Icon::Lock),
                            }
                        };
                        let pill = dropdown_pill(ui, &self.logos, None, Some(perm_icon), perm_label, true);
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(320.0);
                            ui.label(bold("Permissões", 12.0, c_muted()));
                            if self.t3.mode == "plan" {
                                ui.label(RichText::new("No modo Planejar o acesso fica em só leitura.").size(12.0).color(c_muted()));
                            }
                            if ui.selectable_label(self.access == "read", "Só leitura").on_hover_text("O agente lê a pasta e não altera nada.").clicked() {
                                self.set_access("read");
                                ui.close();
                            }
                            if ui.selectable_label(self.access == "edit", "Pode editar").on_hover_text("O agente pode alterar arquivos da pasta. O diff aparece no fim.").clicked() {
                                self.set_access("edit");
                                ui.close();
                            }
                            if supports_approval && ui.selectable_label(self.access == "approve", "Pedir aprovação")
                                .on_hover_text("O provedor pede sua decisão ao chegar a uma ação que exige autorização.").clicked() {
                                self.set_access("approve");
                                ui.close();
                            }
                            if current.is_none() {
                                ui.separator();
                                ui.checkbox(&mut self.t3.new_worktree, "Usar worktree para esta conversa")
                                    .on_hover_text("Abre uma cópia do último commit numa branch própria.");
                            }
                            ui.separator();
                            let mut mcp = self.t3.mcp;
                            if ui.checkbox(&mut mcp, "Carregar os MCP do Claude")
                                .on_hover_text("Desligado (padrão) é o modo enxuto: o Claude não carrega os servidores MCP do usuário. Numa tarefa curta medida, isso custou 40% menos e começou mais rápido. Ligue quando a conversa precisar dessas ferramentas.")
                                .changed()
                            {
                                self.t3.mcp = mcp;
                                if let Some(index) = current {
                                    self.threads[index].mcp = mcp;
                                    self.save_threads();
                                }
                            }
                            ui.separator();
                            self.verification_menu(ui, current, running);
                            if ui.selectable_label(self.access == "full", "Acesso total").on_hover_text("Acesso completo ao computador, fora da pasta. Use com um pedido que você entende. No OpenCode isso é o mesmo que pode editar.").clicked() {
                                self.set_access("full");
                                ui.close();
                            }
                        });
                    }
                    let left_used = ui.cursor().min.x - row_left;
                    let right_used = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let has_text = !self.composer.trim().is_empty() || (!self.contexts.is_empty() && running);
                        if running && !has_text {
                            if round_button(ui, Icon::Stop, 40.0, CORAL, Color32::WHITE, true).on_hover_text("Parar").clicked()
                                && let Some(index) = current
                            {
                                self.stop_run(index);
                            }
                        } else {
                            let ready = has_text && target.is_some();
                            let tip = if running { "Pôr na fila (Enter): vai quando o turno atual terminar" } else { "Enviar (Enter) · nova linha com Shift+Enter" };
                            let clicked = round_button(ui, Icon::Send, 40.0, MINT, DEEP, ready).on_hover_text(tip).clicked();
                            if (clicked || enter) && ready {
                                self.apply_edit(ui.ctx());
                                if !self.send_many(ui.ctx()) {
                                    self.send(ui.ctx());
                                }
                                self.t3.focus_composer = true;
                            }
                        }
                        if let Some(index) = current
                            && can_steer && !self.composer.trim().is_empty() && self.contexts.is_empty() && self.ag.images.is_empty()
                            && (small_btn(ui, "Orientar").on_hover_text("Envia a orientação para o turno em andamento (Ctrl+Shift+Enter).").clicked()
                                || ui.input_mut(|input| input.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Enter)))
                        {
                            self.steer_turn(index);
                        }
                        if current.is_none() {
                            self.many_button(ui);
                        }
                        let open = self.ag.overlay == Some(super::agentico::Overlay::Anexo);
                        let clip = round_button(ui, Icon::Clip, 36.0, if open { MINT } else { c_bright() }, if open { DEEP } else { c_ink() }, true).on_hover_text("Anexar contexto: arquivo da pasta, nota do Obsidian, AI Memory ou imagem");
                        self.ag.clip_rect = Some(clip.rect);
                        if clip.clicked() {
                            self.open_overlay(ui.ctx(), super::agentico::Overlay::Anexo);
                        }
                        self.context_ring(ui, current);
                        if !compact {
                            self.sent_badge(ui);
                        }
                        ui.min_rect().width()
                    }).inner;
                    if !compact {
                        let measured = left_used + right_used + 16.0;
                        if (measured - need).abs() > 1.0 {
                            ui.data_mut(|d| d.insert_temp(need_id, measured));
                            ui.ctx().request_discard("compositor mediu a linha");
                        }
                    }
                });
                ui.data_mut(|d| d.insert_temp(Id::new("t3-compacto"), false));
                if self.t3.agent_draft {
                    ui.add_space(8.0);
                    self.agent_card(ui);
                }
            });
        self.ag.composer_rect = Some(composer_rect.response.rect);
    }

    pub(super) fn set_mode(&mut self, mode: &str) {
        self.t3.mode = mode.to_owned();
        self.t3.plan = mode == "plan";
        self.remember_padroes();
    }

    fn set_access(&mut self, access: &str) {
        self.access = access.to_owned();
        self.edit = access != "read";
        self.remember_padroes();
    }

    /// Clique na faixa da direita da rolagem, ou o botão do meio, desce sozinho. A roda do mouse para.
    fn note_glide(&mut self, ui: &mut Ui) {
        let clip = ui.clip_rect();
        let track = Rect::from_min_max(pos2(clip.right() - 16.0, clip.top()), clip.right_bottom());
        let (pos, primary, middle, wheel) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_clicked(),
                i.pointer.button_clicked(egui::PointerButton::Middle),
                i.raw_scroll_delta.y != 0.0,
            )
        });
        if wheel {
            self.t3.glide = false;
        }
        if let Some(pos) = pos {
            let on_track = primary && track.contains(pos);
            let on_middle = middle && clip.contains(pos);
            if on_track || on_middle {
                self.t3.glide = !self.t3.glide;
            }
        }
        if self.t3.glide {
            ui.scroll_with_delta(vec2(0.0, -18.0));
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn agent_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.label(bold("Agente do Rizoma", 15.0, c_ink()));
            ui.label(RichText::new("Ele roda num CLI deste computador, com a instrução na frente de cada pedido. O bot do OpenBot continua no OpenBot.").size(12.5).color(c_muted()));
            ui.horizontal(|ui| {
                ui.label("Nome");
                ui.add(egui::TextEdit::singleline(&mut self.t3.agent_name).margin(Margin::symmetric(10, 7)).desired_width(220.0).hint_text("Revisor"));
            });
            let clis: Vec<String> = self.harnesses.iter().filter(|h| provider_of(&h.label).is_some()).map(|h| h.label.clone()).collect();
            ui.horizontal(|ui| {
                ui.label("CLI");
                egui::ComboBox::from_id_salt("agente-cli")
                    .selected_text(if self.t3.agent_cli.is_empty() { "Claude Code" } else { self.t3.agent_cli.as_str() })
                    .show_ui(ui, |ui| {
                        for cli in clis {
                            ui.selectable_value(&mut self.t3.agent_cli, cli.clone(), cli);
                        }
                    });
            });
            ui.add(egui::TextEdit::multiline(&mut self.t3.agent_text).desired_rows(3).desired_width(f32::INFINITY).hint_text("O que este agente deve fazer."));
            ui.horizontal(|ui| {
                if primary(ui, "Criar agente").clicked() {
                    self.create_agent();
                }
                if secondary(ui, "Cancelar").clicked() {
                    self.t3.agent_draft = false;
                }
            });
        });
    }

    fn create_agent(&mut self) {
        let name = self.t3.agent_name.trim().to_owned();
        if name.is_empty() {
            self.notice("Dê um nome ao agente.", true);
            return;
        }
        let cli = if self.t3.agent_cli.is_empty() { "Claude Code".into() } else { self.t3.agent_cli.clone() };
        let id = format!("ag{}", crate::local::now_stamp().replace([' ', ':', '-'], ""));
        self.agents.push(crate::agentes::Agent {
            id: id.clone(),
            name: name.clone(),
            instructions: self.t3.agent_text.trim().to_owned(),
            cli: cli.clone(),
            model: self.t3.model.clone(),
            effort: self.t3.effort.clone(),
        });
        self.save_agents();
        self.target = Some(Target::Agent { id, name: name.clone(), cli });
        self.t3.agent_draft = false;
        self.t3.agent_name.clear();
        self.t3.agent_text.clear();
        self.page = Page::Home;
        self.notice(format!("“{name}” está pronto. A conversa usa o CLI dele."), false);
    }

    /// Thread nova: a chamada grande no centro, o compositor e o estado do ecossistema.
    fn t3_draft(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        egui::ScrollArea::vertical().id_salt("t3-rascunho").auto_shrink([false, false]).show(ui, |ui| {
            self.note_glide(ui);
            let full = ui.available_width();
            let lane = (full - 40.0).min(LANE);
            ui.horizontal_top(|ui| {
                ui.add_space(((full - lane) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(lane);
                    ui.horizontal(|ui| self.sidebar_toggle(ui));
                    ui.add_space((height * 0.10).clamp(12.0, 90.0));
                    let m = motion::get(ui.ctx());
                    let shown = |delay: f64| if m.on { ease_out_cubic(progress(m.now, self.page_at + delay, 0.55)) } else { 1.0 };
                    // Chamada do t3code (`DraftHeroHeadline`): uma linha, peso normal, sem cor de destaque.
                    let (rect, _) = ui.allocate_exact_size(vec2(lane, 40.0), Sense::hover());
                    let t = shown(0.0);
                    ui.painter().text(pos2(rect.center().x, rect.center().y + 6.0 * (1.0 - t)), Align2::CENTER_CENTER, "Em que vamos trabalhar?", font(26.0, "dm"), c_ink().gamma_multiply(t));
                    let project = self.projects.iter().find(|p| p.id == self.project).map(|p| p.title.clone()).unwrap_or_else(|| self.project.clone());
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(project.clone()).size(13.0).color(c_muted()));
                    });
                    ui.add_space(14.0);
                    self.t3_composer(ui, None);
                    ui.add_space(8.0);
                    self.welcome_card(ui);
                    // Faixa de contexto: projeto e pasta da thread nova.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let pill = dropdown_pill(ui, &self.logos, None, Some(Icon::Memory), &project, true);
                        Popup::menu(&pill).align(RectAlign::BOTTOM_START).gap(6.0).show(|ui| {
                            ui.set_min_width(260.0);
                            ui.label(bold("Projeto do AI Memory", 12.0, c_muted()));
                            ui.label(RichText::new("Uma pasta do computador muda o lugar de trabalho. O projeto do AI Memory continua o selecionado.").size(12.0).color(c_muted()));
                            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                for entry in self.projects.clone() {
                                    if ui.selectable_label(self.project == entry.id, &entry.title).clicked() {
                                        self.project = entry.id;
                                        self.apply_project_defaults();
                                        ui.close();
                                    }
                                }
                            });
                            if ui.button("Configurar este projeto…").on_hover_text("Instruções fixas, verificação, destino, modelo, conta, MCP, pasta e prévia do site").clicked() {
                                let id = self.project.clone();
                                self.open_project_settings(ui.ctx(), &id);
                                ui.close();
                            }
                            if let Some(fontes) = &self.fontes {
                                for option in fontes.cwds.clone() {
                                    let name = std::path::Path::new(&option).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(option.clone());
                                    if ui.selectable_label(false, format!("Computador · {name}")).on_hover_text(&option).clicked() {
                                        self.cwd = option;
                                        ui.close();
                                    }
                                }
                            }
                            if ui.selectable_label(self.sem_projeto_ativo(), "Sem projeto (pasta própria)").on_hover_text("Cada thread sem projeto trabalha numa pasta nova, sem git. Ctrl+Alt+N").clicked() {
                                self.escolher_sem_projeto();
                                ui.close();
                            }
                            if ui.button("Escolher pasta do computador").clicked() {
                                self.pick_in_background(ui.ctx(), super::segundo_plano::Dialog::Folder, |d, path| d.cwd = path);
                                ui.close();
                            }
                        });
                        if matches!(self.target, Some(Target::Cli { .. } | Target::Agent { .. })) {
                            let name = if self.sem_projeto_ativo() { "Sem projeto".to_owned() } else { std::path::Path::new(&self.cwd).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.cwd.clone()) };
                            let pill = dropdown_pill(ui, &self.logos, None, Some(Icon::Folder), &name, true);
                            Popup::menu(&pill).align(RectAlign::BOTTOM_START).gap(6.0).show(|ui| {
                                ui.set_min_width(420.0);
                                ui.label(bold("Pasta onde o agente trabalha", 12.0, c_muted()));
                                let mut options: Vec<String> = Vec::new();
                                if let Some(local) = &self.local {
                                    options.push(local.vault().display().to_string());
                                }
                                if let Some(fontes) = &self.fontes {
                                    options.extend(fontes.cwds.iter().cloned());
                                }
                                options.dedup();
                                for option in options {
                                    if ui.selectable_label(self.cwd == option, &option).clicked() {
                                        self.cwd = option;
                                        ui.close();
                                    }
                                }
                                if ui.button("Escolher no computador").clicked() {
                                    self.pick_in_background(ui.ctx(), super::segundo_plano::Dialog::Folder, |d, path| d.cwd = path);
                                    ui.close();
                                }
                            });
                            if let Some(branch) = self.t3.git.get(&self.cwd).cloned().flatten().and_then(|g| g.branch) {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                icon(ui.painter(), r, Icon::Branch, c_muted());
                                ui.label(RichText::new(branch).size(13.0).color(c_muted()));
                            }
                        }
                    });
                    ui.add_space(26.0);
                    self.t3_pulse(ui);
                    ui.add_space(20.0);
                });
            });
        });
    }

    /// Agora no ecossistema: assinaturas, próximas rotinas e esteiras recentes.
    fn t3_pulse(&mut self, ui: &mut Ui) {
        let Some(fontes) = self.fontes.clone() else {
            return;
        };
        ui.columns(3, |columns| {
            card_equal(&mut columns[0], "pulso-inicio", |ui| {
                ui.label(bold("Assinaturas", 15.0, c_ink()));
                if let Some(claude) = &fontes.subs.claude {
                    ui.label(RichText::new(format!("Claude Code · {}", fontes::claude_plan(claude))).size(13.0));
                    if let Some(week) = &claude.week {
                        usage_bar(ui, week.pct, ui.available_width());
                        ui.label(RichText::new(crate::t3::limits::used_in(week.pct, "semana")).size(11.5).color(c_muted()));
                    }
                }
                if let Some(desktop) = &fontes.subs.desktop {
                    ui.label(RichText::new("Claude Desktop").size(13.0));
                    if let Some(five) = &desktop.five {
                        ui.label(RichText::new(format!("{} · {}", crate::t3::limits::used_in(five.pct, "5 h"), crate::t3::limits::used_in(desktop.week.as_ref().map(|w| w.pct).unwrap_or(0.0), "semana"))).size(11.5).color(c_muted()));
                    }
                }
                if let Some(codex) = &fontes.subs.codex {
                    ui.label(RichText::new(format!("ChatGPT · {}", plan_name(&codex.plan))).size(13.0));
                    if let Some(window) = &codex.primary {
                        usage_bar(ui, window.pct, ui.available_width());
                        ui.label(RichText::new(crate::t3::limits::used_in(window.pct, &fontes::window_name(window, "uso"))).size(11.5).color(c_muted()));
                    }
                }
                if small_btn(ui, "Abrir Uso").clicked() {
                    self.open_overlay(ui.ctx(), super::agentico::Overlay::Uso);
                }
            });
            card_equal(&mut columns[1], "pulso-inicio", |ui| {
                ui.label(bold("Próximas rotinas", 15.0, c_ink()));
                let mut next: Vec<_> = fontes.routines.iter().filter(|r| r.active && !r.next_run.is_empty()).collect();
                next.sort_by_key(|r| fontes::stamp_key(&r.next_run));
                if next.is_empty() {
                    ui.label(RichText::new("Nenhuma rotina ativa com horário.").size(13.0).color(c_muted()));
                }
                for routine in next.into_iter().take(3) {
                    ui.add(egui::Label::new(RichText::new(&routine.name).size(13.0)).truncate());
                    ui.label(RichText::new(format!("{} · {}", fontes.bot_name(&routine.agent_id), routine.next_run)).size(11.5).color(c_muted()));
                }
                if small_btn(ui, "Abrir Automações").clicked() {
                    self.open_overlay(ui.ctx(), super::agentico::Overlay::Automacao);
                }
            });
            card_equal(&mut columns[2], "pulso-inicio", |ui| {
                ui.label(bold("Esteiras · 30 dias", 15.0, c_ink()));
                if fontes.chains.is_empty() {
                    ui.label(RichText::new("Nenhuma mensagem entre bots.").size(13.0).color(c_muted()));
                }
                for chain in fontes.chains.iter().take(4) {
                    ui.label(RichText::new(format!("{}{ARROW}{}", fontes.bot_label(&chain.from), fontes.bot_label(&chain.to))).size(13.0));
                    ui.label(RichText::new(format!("{} mensagens", chain.count)).size(11.5).color(c_muted()));
                }
            });
        });
    }

    // ------------------------------------------------------------------------------------------------------------
    // Painel de diff
    // ------------------------------------------------------------------------------------------------------------

    fn t3_diff(&mut self, ui: &mut Ui, index: usize) {
        let thread = &self.threads[index];
        let cwd = thread.cwd.clone();
        let latest = thread.messages.iter().enumerate().rev().find(|(_, message)| message.ok.is_some() && (!message.checkpoint.is_empty() || !message.diff.is_empty()));
        let (position, saved) = latest.map_or((0, ""), |(i, message)| (i + 1, message.diff.as_str()));
        let key = if self.t3.diff.live { format!("{}|pasta", thread.id) } else { format!("{}|turno|{position}|{}", thread.id, saved.len()) };
        if self.t3.diff.key != key {
            self.t3.diff.key = key;
            self.t3.diff.note.clear();
            self.t3.diff.rx = None;
            self.t3.diff.set(diff::Parsed::default());
            if self.t3.diff.live {
                self.refresh_live_diff(ui.ctx(), &cwd);
            } else {
                // O diff guardado pode ser grande: é lido fora da thread da janela.
                let (sender, receiver) = mpsc::channel();
                let (text, wake) = (saved.to_owned(), ui.ctx().clone());
                thread::spawn(move || {
                    let _ = sender.send(Some(diff::parse_all(&text)));
                    wake.request_repaint();
                });
                self.t3.diff.rx = Some(receiver);
                self.t3.diff.loading = true;
            }
        }
        if let Some(rx) = &self.t3.diff.rx
            && let Ok(answer) = rx.try_recv()
        {
            self.t3.diff.rx = None;
            self.t3.diff.loading = false;
            match answer {
                Some(parsed) => self.t3.diff.set(parsed),
                None => self.t3.diff.note = "Esta pasta não é um repositório git.".into(),
            }
        }
        let files = self.t3.diff.files.clone();
        let total = self.t3.diff.total;
        ui.horizontal(|ui| {
            ui.label(display("Alterações", 23.0, c_ink()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                icon(ui.painter(), rect.shrink(7.0), Icon::Close, if response.hovered() { c_ink() } else { c_muted() });
                if response.on_hover_text("Fechar (Ctrl+D)").clicked() {
                    self.t3.diff_open = false;
                }
                if self.t3.diff.live {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    icon(ui.painter(), rect.shrink(6.0), Icon::Refresh, if response.hovered() { c_ink() } else { c_muted() });
                    if response.on_hover_text("Atualizar o diff").clicked() {
                        self.refresh_live_diff(ui.ctx(), &cwd);
                    }
                }
                if !total.is_zero() {
                    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(10, 3)).show(ui, |ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| stat_text(ui, total.additions, total.deletions, 14.0));
                    });
                }
            });
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if chip(ui, "Última resposta", !self.t3.diff.live && !self.t3.commits.open).clicked() {
                self.t3.diff.live = false;
                self.t3.commits.open = false;
            }
            if chip(ui, "Pasta agora", self.t3.diff.live && !self.t3.commits.open).on_hover_text("O que mudou na pasta em relação ao último commit do git.").clicked() {
                self.t3.diff.live = true;
                self.t3.commits.open = false;
            }
            if chip(ui, "Commits", self.t3.commits.open).on_hover_text("Um commit de cada vez, ou cole um link de commit.").clicked() {
                self.t3.commits.open = true;
            }
            if self.t3.diff.loading {
                ui.spinner();
            }
        });
        ui.add_space(4.0);
        if self.t3_commits_view(ui, &cwd) {
            return;
        }
        if files.is_empty() {
            let text = if self.t3.diff.loading {
                "Lendo as alterações…"
            } else if !self.t3.diff.note.is_empty() {
                self.t3.diff.note.as_str()
            } else if self.t3.diff.live {
                "Nenhuma alteração na pasta em relação ao último commit."
            } else {
                "Esta thread ainda não tem diff. Ele aparece quando o agente edita arquivos numa pasta com git."
            };
            ui.add(egui::Label::new(RichText::new(text).size(13.5).color(c_muted())).wrap());
            return;
        }
        let picked = self.t3.diff.picked.clone().filter(|p| files.iter().any(|f| f.path() == p)).unwrap_or_else(|| files[0].path().to_owned());
        // Árvore de arquivos.
        let rows = self.t3.diff.rows.clone();
        let visible: Vec<diff::TreeRow> = diff::visible_rows(&rows, &self.t3.diff.collapsed).into_iter().cloned().collect();
        egui::ScrollArea::vertical().id_salt("t3-arvore").max_height((ui.available_height() * 0.32).max(90.0)).show(ui, |ui| {
            for row in &visible {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.1);
                let selected = !row.is_dir && row.path == picked;
                if selected {
                    ui.painter().rect_filled(rect, 8, MINT.gamma_multiply(0.45));
                } else if hover > 0.0 {
                    ui.painter().rect_filled(rect, 8, c_ink().gamma_multiply(0.05 * hover));
                }
                let mut x = rect.left() + 8.0 + row.depth as f32 * 14.0;
                if row.is_dir {
                    let closed = self.t3.diff.collapsed.contains(&row.path);
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 6.0, rect.center().y), Vec2::splat(11.0)), if closed { Icon::ChevronRight } else { Icon::ChevronDown }, c_muted());
                    x += 16.0;
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(14.0)), Icon::Folder, c_muted());
                    if response.clicked() {
                        if closed {
                            self.t3.diff.collapsed.remove(&row.path);
                        } else {
                            self.t3.diff.collapsed.insert(row.path.clone());
                        }
                    }
                } else {
                    x += 16.0;
                    icon(ui.painter(), Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(14.0)), Icon::File, c_ink());
                    if response.clicked() {
                        self.t3.diff.picked = Some(row.path.clone());
                    }
                }
                ui.painter().text(pos2(x + 20.0, rect.center().y), Align2::LEFT_CENTER, &row.name, if row.is_dir { FontId::monospace(12.0) } else { FontId::monospace(13.0) }, c_ink());
                if let Some(stat) = &row.stat {
                    let del = ui.painter().text(pos2(rect.right() - 6.0, rect.center().y), Align2::RIGHT_CENTER, format!("−{}", stat.deletions), FontId::monospace(11.5), crate::tema::c_del_fg());
                    ui.painter().text(pos2(del.left() - 7.0, rect.center().y), Align2::RIGHT_CENTER, format!("+{}", stat.additions), FontId::monospace(11.5), crate::tema::c_add_fg());
                }
            }
        });
        ui.add_space(6.0);
        // O diff do arquivo escolhido, empilhado (uma coluna), como o padrão do t3code.
        let Some(file) = files.iter().find(|f| f.path() == picked) else {
            return;
        };
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            Frame::new().inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    icon(ui.painter(), r, Icon::File, c_ink());
                    ui.add(egui::Label::new(bold(file.path(), 14.0, c_ink())).truncate());
                });
            });
            if file.binary {
                ui.label(RichText::new("   Arquivo binário: sem prévia.").size(13.0).color(c_muted()));
            }
            egui::ScrollArea::both().id_salt(("t3-diff-linhas", &picked)).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let mono = FontId::monospace(12.5);
                let mut shown = 0;
                for hunk in &file.hunks {
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(600.0), 22.0), Sense::hover());
                    ui.painter().rect_filled(rect, 0, c_ink().gamma_multiply(0.04));
                    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, &hunk.header, FontId::monospace(11.5), c_muted());
                    for line in &hunk.lines {
                        shown += 1;
                        if shown > 3000 {
                            break;
                        }
                        let galley = ui.painter().layout_no_wrap(line.text.clone(), mono.clone(), c_ink());
                        let (rect, _) = ui.allocate_exact_size(vec2((galley.size().x + 92.0).max(ui.available_width()), 20.0), Sense::hover());
                        let (bg, sign, color) = match line.kind {
                            LineKind::Add => (crate::tema::c_add_bg(), "+", crate::tema::c_add_fg()),
                            LineKind::Del => (crate::tema::c_del_bg(), "−", crate::tema::c_del_fg()),
                            LineKind::Context => (Color32::TRANSPARENT, "", c_muted()),
                        };
                        if bg != Color32::TRANSPARENT {
                            ui.painter().rect_filled(rect, 0, bg);
                        }
                        let number = line.new_no.or(line.old_no).map(|n| n.to_string()).unwrap_or_default();
                        ui.painter().text(pos2(rect.left() + 46.0, rect.center().y), Align2::RIGHT_CENTER, number, FontId::monospace(11.5), c_muted());
                        ui.painter().text(pos2(rect.left() + 60.0, rect.center().y), Align2::CENTER_CENTER, sign, mono.clone(), color);
                        ui.painter().galley(pos2(rect.left() + 76.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
                    }
                }
                if shown > 3000 {
                    ui.label(RichText::new("   Diff longo: mostrando as primeiras 3.000 linhas.").size(12.5).color(c_muted()));
                }
            });
        });
    }

    fn refresh_live_diff(&mut self, ctx: &egui::Context, cwd: &str) {
        let (sender, receiver) = mpsc::channel();
        let (path, wake) = (PathBuf::from(cwd), ctx.clone());
        thread::spawn(move || {
            let _ = sender.send(crate::sessions::git_diff(&path).map(|text| diff::parse_all(&text)));
            wake.request_repaint();
        });
        self.t3.diff.rx = Some(receiver);
        self.t3.diff.loading = true;
    }

    // ------------------------------------------------------------------------------------------------------------
    // Terminal
    // ------------------------------------------------------------------------------------------------------------

    fn poll_term(&mut self) {
        let term = &mut self.t3.term;
        let mut ended = false;
        if let Some(run) = &term.run {
            while let Ok(line) = run.lines.try_recv() {
                match line {
                    crate::term::Line::Out(text) => term.lines.push((0, text)),
                    crate::term::Line::Err(text) => term.lines.push((1, text)),
                    crate::term::Line::Exit(code) => {
                        match code {
                            Some(0) => {}
                            Some(code) => term.lines.push((3, format!("terminou com código {code}"))),
                            None => term.lines.push((3, "interrompido".into())),
                        }
                        ended = true;
                    }
                }
            }
        }
        if ended {
            term.run = None;
            term.focus = true;
        }
        if term.lines.len() > crate::term::MAX_LINES {
            let cut = term.lines.len() - crate::term::MAX_LINES;
            term.lines.drain(..cut);
        }
    }

    fn t3_terminal(&mut self, ui: &mut Ui, cwd: &str) {
        let running = self.t3.term.run.is_some();
        // Alça no topo: arrastar muda a altura da gaveta.
        let top = ui.max_rect().top() - 10.0;
        let handle = Rect::from_min_max(pos2(ui.max_rect().left(), top), pos2(ui.max_rect().right(), top + 8.0));
        let drag = ui.interact(handle, Id::new("t3-terminal-alca"), Sense::drag());
        if drag.hovered() || drag.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            ui.painter().rect_filled(Rect::from_center_size(handle.center(), vec2(46.0, 3.0)), 2, PALE.gamma_multiply(0.6));
        }
        if drag.dragged() {
            self.t3.term_height -= drag.drag_delta().y;
        }
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            icon(ui.painter(), r, Icon::Terminal, PAPER);
            ui.label(bold("Terminal", 15.0, PAPER));
            ui.add(egui::Label::new(RichText::new(cwd).size(12.0).color(SIDE_MUTED)).truncate());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (label, id) in [("Fechar", 0), ("Limpar", 1), ("Parar", 2)] {
                    if id == 2 && !running {
                        continue;
                    }
                    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(12.5, "dm-bold"), PAPER);
                    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(22.0, 10.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect_filled(rect, 9, PAPER.gamma_multiply(0.06 + 0.08 * hover));
                    ui.painter().rect_stroke(rect, 9, Stroke::new(1.0_f32, PALE.gamma_multiply(0.35)), StrokeKind::Inside);
                    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, if id == 2 { Color32::from_rgb(255, 170, 150) } else { PAPER });
                    if response.clicked() {
                        match id {
                            0 => self.t3.term_open = false,
                            1 => self.t3.term.lines.clear(),
                            _ => {
                                if let Some(run) = &self.t3.term.run {
                                    run.kill();
                                }
                            }
                        }
                    }
                }
            });
        });
        ui.add_space(4.0);
        let input_height = 28.0;
        egui::ScrollArea::vertical()
            .id_salt("t3-terminal-saida")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .max_height((ui.available_height() - input_height - 6.0).max(40.0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if self.t3.term.lines.is_empty() {
                    ui.label(RichText::new("Rode um comando do PowerShell na pasta desta thread. Ex.: git status, npm test, cargo test.").monospace().size(12.5).color(SIDE_MUTED));
                }
                for (kind, text) in &self.t3.term.lines {
                    let color = match kind {
                        1 => Color32::from_rgb(255, 170, 150),
                        2 => MINT,
                        3 => SIDE_MUTED,
                        _ => PAPER,
                    };
                    ui.add(egui::Label::new(RichText::new(text).monospace().size(13.0).color(color)).wrap().selectable(true));
                }
            });
        ui.horizontal(|ui| {
            ui.label(RichText::new("PS >").monospace().size(13.5).color(SIDE_MUTED));
            ui.visuals_mut().override_text_color = Some(PAPER);
            ui.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
            let edit = ui.add_enabled(
                !running,
                egui::TextEdit::singleline(&mut self.t3.term.input).margin(Margin::symmetric(10, 7))
                    .frame(false)
                    .font(FontId::monospace(13.5))
                    .text_color(MINT)
                    .hint_text(RichText::new(if running { "rodando…" } else { "comando" }).color(SIDE_MUTED))
                    .desired_width(f32::INFINITY),
            );
            if self.t3.term.focus && !running {
                edit.request_focus();
                self.t3.term.focus = false;
            }
            if edit.has_focus() {
                let (up, down) = ui.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown)));
                let term = &mut self.t3.term;
                if up && term.cursor > 0 {
                    term.cursor -= 1;
                    term.input = term.history[term.cursor].clone();
                } else if down && term.cursor < term.history.len() {
                    term.cursor += 1;
                    term.input = term.history.get(term.cursor).cloned().unwrap_or_default();
                }
            }
            if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.t3.term.input.trim().is_empty() {
                let command = self.t3.term.input.trim().to_owned();
                self.t3.term.input.clear();
                self.t3.term.lines.push((2, format!("PS > {command}")));
                self.t3.term.history.push(command.clone());
                self.t3.term.cursor = self.t3.term.history.len();
                // Abrir o PowerShell na pasta (Drive) é feito fora da thread da janela.
                let ctx = ui.ctx().clone();
                let (wake, dir) = (ctx.clone(), std::path::PathBuf::from(cwd));
                self.background(&ctx, move || crate::term::run(&command, &dir, move || wake.request_repaint()).map_err(|e| e.to_string()), |d, result| match result {
                    Ok(run) => d.t3.term.run = Some(run),
                    Err(error) => {
                        d.t3.term.lines.push((1, error));
                        d.t3.term.focus = true;
                    }
                });
            }
        });
    }

    // ------------------------------------------------------------------------------------------------------------
    // Paleta de comandos
    // ------------------------------------------------------------------------------------------------------------

    fn palette_items(&self) -> Vec<(&'static str, String, String, Action)> {
        let mut items = vec![
            ("Ações", "Nova thread".to_owned(), self.t3.keys.label_for("chat.new"), Action::NewThread),
            ("Ações", "Alternar o diff".to_owned(), self.t3.keys.label_for("diff.toggle"), Action::ToggleDiff),
            ("Ações", "Alternar o terminal".to_owned(), self.t3.keys.label_for("terminal.toggle"), Action::ToggleTerminal),
            ("Ações", "Alternar a barra lateral".to_owned(), self.t3.keys.label_for("sidebar.toggle"), Action::ToggleSidebar),
            ("Ações", "Atalhos de teclado".to_owned(), "trocar as teclas".to_owned(), Action::Shortcuts),
            ("Ações", "Abrir Memória".to_owned(), String::new(), Action::Go(1)),
            ("Ações", "Abrir Modelos".to_owned(), String::new(), Action::Go(2)),
            ("Ações", "Abrir Automações".to_owned(), String::new(), Action::Go(3)),
            ("Ações", "Abrir Uso".to_owned(), String::new(), Action::Go(4)),
        ];
        for harness in self.harnesses.iter().filter(|h| provider_of(&h.label).is_some()) {
            items.push(("Nova thread com", harness.label.clone(), "agente de código".into(), Action::Target(Target::Cli { label: harness.label.clone() })));
        }
        for agent in &self.agents {
            items.push(("Nova thread com", agent.name.clone(), format!("agente · {}", agent.cli), Action::Target(Target::Agent { id: agent.id.clone(), name: agent.name.clone(), cli: agent.cli.clone() })));
        }
        if let Some(fontes) = &self.fontes {
            for bot in &fontes.bots {
                items.push(("Nova thread com", bot.name.clone(), "bot do OpenBot".into(), Action::Target(Target::Bot { id: bot.id.clone(), name: bot.name.clone() })));
            }
        }
        let mut order: Vec<usize> = (0..self.threads.len()).collect();
        order.sort_by(|a, b| self.threads[*b].updated.cmp(&self.threads[*a].updated));
        for index in order.into_iter().take(40) {
            let thread = &self.threads[index];
            items.push(("Threads", thread.title.clone(), thread.target.label().to_owned(), Action::OpenThread(thread.id.clone())));
        }
        for project in &self.projects {
            items.push(("Nova thread no projeto", project.title.clone(), String::new(), Action::Project(project.id.clone())));
        }
        items.extend(self.recurso_palette_items().into_iter().map(|(group, title, hint, recurso)| (group, title, hint, Action::Recurso(recurso))));
        items
    }

    fn t3_palette(&mut self, ctx: &egui::Context) {
        let Some(mut palette) = self.t3.palette.take() else {
            return;
        };
        let all = self.palette_items();
        let mut matches: Vec<(u32, usize)> = all.iter().enumerate().filter_map(|(i, item)| palette_score(&palette.query, &item.1).map(|score| (score, i))).collect();
        if !palette.query.trim().is_empty() {
            matches.sort_by_key(|m| std::cmp::Reverse(m.0));
        }
        matches.truncate(60);
        palette.index = palette.index.min(matches.len().saturating_sub(1));
        let (up, down, enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if down && palette.index + 1 < matches.len() {
            palette.index += 1;
        }
        if up && palette.index > 0 {
            palette.index -= 1;
        }
        let mut chosen = if enter { matches.get(palette.index).map(|m| m.1) } else { None };
        let mut close = escape;
        let screen = ctx.screen_rect();
        let backdrop = egui::Area::new(Id::new("t3-paleta-fundo")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0, DEEP.gamma_multiply(0.35));
            response.clicked()
        });
        let width = 580.0_f32.min(screen.width() - 40.0);
        egui::Area::new(Id::new("t3-paleta"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos2(screen.center().x - width / 2.0, screen.top() + (screen.height() * 0.12).max(70.0)))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(c_card())
                    .stroke(Stroke::new(1.0_f32, c_line()))
                    .corner_radius(12)
                    .shadow(Shadow { offset: [0, 14], blur: 36, spread: 0, color: c_ink().gamma_multiply(0.22) })
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(width - 20.0);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                            icon(ui.painter(), r.shrink(2.0), Icon::Search, c_muted());
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut palette.query).margin(Margin::symmetric(10, 7))
                                    .frame(false)
                                    .font(FontId::proportional(16.5))
                                    .hint_text("Buscar comandos, projetos e threads…")
                                    .desired_width(f32::INFINITY),
                            );
                            if palette.focus {
                                edit.request_focus();
                                palette.focus = false;
                            }
                            if edit.changed() {
                                palette.index = 0;
                            }
                        });
                        ui.separator();
                        egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                            if matches.is_empty() {
                                ui.label(RichText::new("Nenhum comando, projeto ou thread com esse nome.").size(13.5).color(c_muted()));
                            }
                            let mut group = "";
                            for (position, (_, index)) in matches.iter().enumerate() {
                                let (item_group, label, hint, _) = &all[*index];
                                if *item_group != group && palette.query.trim().is_empty() {
                                    group = item_group;
                                    ui.add_space(4.0);
                                    ui.label(bold(group, 12.0, c_muted()));
                                }
                                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                                let active = position == palette.index;
                                if active || response.hovered() {
                                    ui.painter().rect_filled(rect, 8, if active { MINT.gamma_multiply(0.45) } else { c_ink().gamma_multiply(0.05) });
                                }
                                if active && (up || down) {
                                    ui.scroll_to_rect(rect, None);
                                }
                                ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(14.5), c_ink());
                                ui.painter().text(pos2(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, hint, FontId::proportional(12.0), c_muted());
                                if response.clicked() {
                                    chosen = Some(*index);
                                }
                            }
                        });
                        ui.separator();
                        ui.label(RichText::new("↑ ↓ navegar  ·  Enter escolher  ·  Esc fechar").size(12.0).color(c_muted()));
                    });
            });
        if backdrop.inner {
            close = true;
        }
        if let Some(index) = chosen {
            let action = all[index].3.clone();
            self.run_action(ctx, action);
            self.t3.focus_composer = true;
            return;
        }
        if close {
            self.t3.focus_composer = true;
            return;
        }
        self.t3.palette = Some(palette);
    }
}

fn passos(n: usize) -> String {
    if n == 1 { "1 passo".into() } else { format!("{n} passos") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carimbo_vira_milissegundos_para_o_tempo_relativo() {
        let a = stamp_ms("2026-11-18 09:00:00");
        let b = stamp_ms("2026-11-18 11:30:00");
        assert_eq!(b - a, 9_000_000);
        assert_eq!(relative_time(b, a), "2h");
        assert_eq!(stamp_ms("2026-03-01 00:00:00") - stamp_ms("2026-02-28 00:00:00"), 86_400_000, "virada de mês");
        assert_eq!(stamp_ms("1970-01-02 00:00:00"), 86_400_000);
        assert_eq!(stamp_ms("lixo"), 0);
        assert_eq!(clock("2026-11-18 09:05:10"), "09:05");
    }

    #[test]
    fn busca_da_paleta_casa_palavras_trechos_e_acentos() {
        assert_eq!(palette_score("", "Nova thread"), Some(0));
        let whole = palette_score("nova thread", "Nova thread").unwrap();
        let part = palette_score("nova thr", "Nova thread").unwrap();
        assert!(whole > part, "o nome inteiro vale mais que um trecho ({whole} > {part})");
        assert_eq!(palette_score("xyz", "Nova thread"), None);
        assert_eq!(palette_score("nova xyz", "Nova thread"), None, "toda palavra da busca tem de casar");
        assert!(palette_score("automacoes", "Abrir Automações").is_some(), "sem acento também acha");
    }

    #[test]
    fn rotulos_do_compositor() {
        assert_eq!(passos(1), "1 passo");
        assert_eq!(passos(6), "6 passos");
        assert_eq!(step_icon(StepKind::Command), Icon::Terminal);
    }
}

#[cfg(test)]
impl Desktop {
    pub(super) fn test_palette_open(&self) -> bool {
        self.t3.palette.is_some()
    }
}

impl T3State {
    /// O estado inicial com as teclas que a pessoa trocou (lidas de `atalhos.json`).
    pub(super) fn with_keys(keys: crate::t3::atalhos::Custom) -> Self {
        Self { keys, ..Default::default() }
    }
}

#[cfg(test)]
#[path = "t3_regressao.rs"]
mod regressao;
