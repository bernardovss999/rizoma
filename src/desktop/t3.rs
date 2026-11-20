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
use crate::t3::timeline::{StepKind, duration_label, elapsed_label, step_title};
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
mod botoes;
pub(in crate::desktop) use botoes::*;
mod acoes_e_atalhos;
mod conversa;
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

impl Desktop {
    // ------------------------------------------------------------------------------------------------------------
    // Conversa
    // ------------------------------------------------------------------------------------------------------------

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
                        // Microfone ao lado do enviar, como o `ComposerSpeechButton` do T3 (lógica em `ditado.rs`).
                        self.botao_microfone(ui);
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
    use crate::t3::timeline::relative_time;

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
