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

use super::barra_lateral::Rename;
use super::icones::{Icon, icon};
use super::inicio::{destinos_do_seletor, markdown, plan_name, provider_of, target_logo};
use super::*;
use crate::t3::diff::{self, FileDiff, LineKind};
use crate::t3::timeline::{StepKind, duration_label, elapsed_label, relative_time, step_title};
use crate::threads::Role;
use eframe::egui::{CornerRadius, Id, Key, KeyboardShortcut, Modifiers, Popup, RectAlign};
use std::collections::HashSet;
use std::sync::Arc;

pub(super) const SIDE_MUTED: Color32 = Color32::from_rgb(148, 188, 196);
pub(super) const ADD_SIDE: Color32 = Color32::from_rgb(92, 230, 160);
pub(super) const DEL_SIDE: Color32 = Color32::from_rgb(255, 150, 130);
/// Largura máxima da coluna da conversa (46rem no t3code, um pouco mais larga aqui pela fonte de 15 px).
const LANE: f32 = 780.0;
mod cabecalho_chat;
mod linha_do_tempo;
mod painel_diff;
mod paleta;
mod nova_conversa;
mod projetos_inicio;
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
    pub(super) query: String,
    pub(super) index: usize,
    pub(super) focus: bool,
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

pub(super) struct T3State {
    pub side_open: bool,
    pub(super) rename: Option<Rename>,
    pub(super) project_titles: crate::projetos::Titles,
    project_titles_loaded: bool,
    pub(super) project_title_busy: bool,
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
    /// Ordenação, filtro e "vista" da barra lateral (`barra_lateral.rs`).
    pub(super) side: super::barra_lateral::SideState,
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
            side: Default::default(),
        }
    }
}

/// O que a paleta de comandos e os atalhos podem pedir.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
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

    pub(super) fn run_action(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::NewThread => self.new_thread(),
            Action::OpenThread(id) => self.open_thread(&id),
            Action::ToggleDiff => self.t3.diff_open = !self.t3.diff_open,
            Action::ToggleTerminal => {
                self.t3.term_open = !self.t3.term_open;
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
            let order = super::barra_logica::visible_order(&self.threads, self.t3.side.sort);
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

    // ------------------------------------------------------------------------------------------------------------
    // Conversa
    // ------------------------------------------------------------------------------------------------------------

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

    // ------------------------------------------------------------------------------------------------------------
    // Painel de diff
    // ------------------------------------------------------------------------------------------------------------

    // ------------------------------------------------------------------------------------------------------------
    // Terminal
    // ------------------------------------------------------------------------------------------------------------

    // ------------------------------------------------------------------------------------------------------------
    // Paleta de comandos
    // ------------------------------------------------------------------------------------------------------------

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
