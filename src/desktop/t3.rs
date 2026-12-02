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
use eframe::egui::{CornerRadius, Id, Key, Modifiers, Popup, RectAlign};
use std::collections::HashSet;
use std::sync::Arc;

pub(super) const SIDE_MUTED: Color32 = Color32::from_rgb(150, 150, 150); // ENCAIXE o-voz-ui: cinza neutro.
/// Largura máxima da coluna da conversa (46rem no t3code, um pouco mais larga aqui pela fonte de 15 px e para os
/// seletores do compositor caberem com o nome): `largura::CONVERSA` da biblioteca.
const LANE: f32 = largura::CONVERSA;
mod cabecalho_chat;
mod linha_do_tempo;
pub(in crate::desktop) mod atividade_ui;

mod fade_lista;
mod meta_uso;
mod painel_diff;
mod paleta;
mod nova_conversa;
mod projetos_inicio;
mod botoes;
pub(in crate::desktop) use botoes::*;
mod rodape_compositor;
pub(in crate::desktop) use rodape_compositor::*;
mod acoes_e_atalhos;
mod conversa;
mod estado_ui;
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
const HEADER_GAP: f32 = espaco::S;
/// Largura do botão "…" do cabeçalho: quadrado da altura dos controles (`icon-sm` do t3code).
const HEADER_MORE: f32 = altura::CONTROLE;
/// Altura e fonte das pílulas do cabeçalho e do compositor (`size="sm"` do t3code: 28 px, 13 px).
const PILL_HEIGHT: f32 = altura::CONTROLE;
const PILL_FONT: f32 = tipo::CONTROLE;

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
    ui.painter().layout_no_wrap(label.to_owned(), botoes::fonte_fantasma(), c_ink()).size().x + 40.0
}

/// O botão "…" do cabeçalho (mais ações): quadrado fantasma, como os botões de ícone do `ChatHeader` do t3code.
fn more_button(ui: &mut Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(HEADER_MORE, PILL_HEIGHT), Sense::click());
    let rect = movimento::apertar(ui, &response, rect);
    let aberto = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered() || aberto, estado::TRANSICAO);
    ui.painter().rect_filled(rect, CONTROL_RADIUS, camada(estado::HOVER, hover));
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(icone::PADRAO)), Icon::More, mix(c_muted(), c_ink(), 0.6 + 0.4 * hover));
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
    /// Busca na conversa (Ctrl+F): aberta, consulta, achado atual e pedido de rolar até ele.
    pub(super) busca: (bool, String, usize, bool),
    /// Banners, minimapa, visita, anúncio e rewind (`estado_ui.rs`).
    pub(super) estado: estado_ui::Estado,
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
    /// ENCAIXE paineis: injeta um catálogo (testes de teclado do seletor de modelo).
    pub(in crate::desktop) fn inserir_catalogo(&mut self, label: &str, c: crate::t3::models::Catalog) {
        self.catalogs.insert(label.to_owned(), c);
    }
    /// ENCAIXE paridade-c: as dobras e as linhas da árvore do diff (teste do diffCollapse).
    #[cfg(test)]
    pub(in crate::desktop) fn dobras_do_diff(&mut self) -> (&mut HashSet<String>, Vec<diff::TreeRow>) {
        (&mut self.diff.collapsed, self.diff.rows.to_vec())
    }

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
            busca: (false, String::new(), 0, false),
            estado: Default::default(),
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
    PinProject(String),
    File(String),
    ProjectSettings(String),
    CopyConversation,
    RestartSession,
    Theme(&'static str),
    PaletteQuery(String),
    AddFolder,
    CloneRepo(String),
    NewRepo(String),
    /// v0.2.2: "Buscar na memória: “…”" da paleta (q_077): abre a Memória com a busca pronta.
    BuscarMemoria(String),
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
    (message.subagents.len(), message.subagents.iter().map(|s| s.steps.len() + s.thread_id.len()).sum::<usize>(), message.ok, message.diff.len(), message.reverted).hash(&mut h);
    (lane as u32, message.usage.len(), message.verification.is_some(), message.plano.len(), message.compactacao.is_some(), message.atividade.len(), message.model.len(), message.tools.iter().map(|t| t.len()).sum::<usize>(), message.aviso.len()).hash(&mut h);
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
        // v0.1.6, capítulo I ("a página assenta, a pílula respira"): na conversa nova, depois que a página assenta, a
        // borda do compositor respira duas vezes e para; escrever para na hora (`movimento::respiro`).
        let respiro = movimento::respiro(ui.ctx(), Id::new("t3-compositor-respiro"), self.page_at, current.is_none() && self.composer.trim().is_empty());
        // v0.2.2: o cartão do vídeo (q_017–023): fundo do cartão, contorno finíssimo, raio 18 e brilho no canto.
        let composer_rect = moldura_do_compositor(respiro)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if !self.contexts.is_empty() {
                    self.context_chips(ui);
                    ui.add_space(4.0);
                }
                self.compositor_faixa(ui);
                if let Some(index) = current {
                    self.pergunta_painel(ui, index);
                }
                self.related_ui(ui);
                // v0.2.2: o texto do vídeo; @ arquivos, $ habilidades e / comandos continuam (e aparecem no menu ao digitar).
                let mut hint = dica_do_compositor(target.as_ref().filter(|_| running).map(|t| t.label()), target.is_some());
                if can_steer && let Some(destino) = &target {
                    hint = format!("{} está trabalhando… Enter direciona, Ctrl+Enter põe na fila", destino.label());
                }
                self.edit_banner(ui);
                self.chips_do_compositor(ui);
                let picked = self.menu_keys(ui);
                self.historico_do_compositor(ui, current); // ENCAIXE automacoes: seta para cima lembra só o que a pessoa digitou.
                // v0.1.6: o campo cresce e encolhe em altura animada, como o campo de chat de referência (ease-out curto
                // enquanto se digita, mola ao limpar), em vez de saltar linhas inteiras (`movimento::altura_animada`).
                let edit = movimento::altura_animada(ui, Id::new("t3-compositor-altura"), |ui| self.compositor_campo(ui, &hint));
                if self.t3.focus_composer && self.t3.palette.is_none() {
                    edit.request_focus();
                    self.t3.focus_composer = false;
                }
                let menu_open = !self.ag.menu.is_empty() || picked.is_some();
                self.composer_menu(ui, &edit, picked);
                self.compositor_menu_habilidade(ui, &edit);
                self.recursos_do_compositor(ui, &edit, menu_open);
                self.ditado_indicador(ui); // ENCAIXE o-voz-ui: a prévia ao vivo do ditado fica abaixo do campo, como no T3.
                let (apertou_enter, shift, ctrl, alt) = ui.input(|i| (i.key_pressed(Key::Enter), i.modifiers.shift, i.modifiers.command, i.modifiers.alt));
                let intencao = crate::t3::editor_rico::intencao_de_envio(apertou_enter, shift, ctrl, alt, running, current.is_none());
                let enter = !menu_open && edit.has_focus() && intencao.is_some();
                ui.add_space(espaco::S);
                // Os seletores mostram ícone e nome. Em janela estreita encolhem por etapas (modo, acesso e conta viram
                // só ícone; depois agente e modelo), medindo a linha no quadro anterior: assim o clipe e o microfone
                // nunca cobrem um seletor (janela de 1024 px com o diff aberto).
                let need_full_id = Id::new("t3-compositor-precisa");
                let need_mid_id = Id::new("t3-compositor-precisa-1");
                let need_full: f32 = ui.data(|d| d.get_temp(need_full_id)).unwrap_or(0.0);
                let need_mid: f32 = ui.data(|d| d.get_temp(need_mid_id)).unwrap_or(0.0);
                let nivel = nivel_compacto(ui.available_width(), need_full, need_mid);
                let compact = nivel >= 1;
                ui.data_mut(|d| {
                    d.insert_temp(Id::new(NIVEL_COMPACTO), nivel);
                    d.insert_temp(Id::new("t3-compacto"), nivel >= 2);
                    d.insert_temp(Id::new(super::t3::botoes::ECONOMIA).with(1u8), 0.0f32);
                    d.insert_temp(Id::new(super::t3::botoes::ECONOMIA).with(2u8), 0.0f32);
                });
                ui.horizontal(|ui| {
                    ui.set_min_height(LINHA);
                    let row_left = ui.cursor().min.x;
                    // Vídeo: 12 px entre os chips (8 no app). O mesmo em todos os níveis: com 4 no compacto, a estimativa da
                    // linha cheia errava por 4 px × chips, a linha alternava entre os níveis a cada quadro e cada troca
                    // descartava o quadro (a seleção e o "Copiar" da resposta se perdiam).
                    ui.spacing_mut().item_spacing.x = espaco::S;
                    // Destino: CLI ou bot. Clicável também numa conversa aberta: aí o menu passa a conversa para outro agente.
                    let label = target.as_ref().map(|t| t.label().to_owned()).unwrap_or_else(|| "Escolher agente".into());
                    let lead = target.as_ref().map(|t| Lead::Logo(target_logo(t))).unwrap_or(Lead::Icon(Icon::Bot));
                    let pill = chip_do_agente(ui, lead, &label);
                    if fixed.is_none() {
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(290.0);
                            grupo_menu(ui, "Agentes de código");
                            for destino in destinos_do_seletor(&self.harnesses) {
                                let on = matches!(&self.target, Some(Target::Cli { label }) if *label == destino.texto);
                                let logo = crate::ecosystem::harness_logo(&destino.texto);
                                if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &destino.texto, "", on, destino.enabled).clicked() {
                                    self.target = Some(Target::Cli { label: destino.texto });
                                    self.t3.model.clear();
                                    self.t3.effort.clear();
                                    ui.close();
                                }
                            }
                            ui.separator();
                            grupo_menu(ui, "Agentes do Rizoma");
                            for agent in self.agents.clone() {
                                let on = matches!(&self.target, Some(Target::Agent { id, .. }) if *id == agent.id);
                                let logo = crate::ecosystem::harness_logo(&agent.cli);
                                if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &agent.name, &agent.cli, on, true).clicked() {
                                    self.target = Some(Target::Agent { id: agent.id, name: agent.name, cli: agent.cli });
                                    self.t3.model.clear();
                                    self.t3.effort.clear();
                                    ui.close();
                                }
                            }
                            if item_menu(ui, &self.logos, Some(Lead::Icon(Icon::Plus)), "Criar agente do Rizoma…", "", false, true).clicked() {
                                self.t3.agent_draft = true;
                                if self.t3.agent_cli.is_empty() {
                                    self.t3.agent_cli = "Claude Code".into();
                                }
                                ui.close();
                            }
                        });
                    } else if let Some(index) = current {
                        // Trocar de provedor no meio da conversa, levando o histórico (o handoff do t3code).
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(300.0);
                            grupo_menu(ui, "Passar a conversa para…");
                            ui.label(RichText::new("A próxima mensagem leva o pedido original e as mensagens recentes.").size(12.0).color(c_muted()));
                            let mut pick = None;
                            for destino in destinos_do_seletor(&self.harnesses) {
                                let on = matches!(&self.threads[index].target, Target::Cli { label } if *label == destino.texto);
                                let logo = crate::ecosystem::harness_logo(&destino.texto);
                                if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &destino.texto, "", on, destino.enabled && !on).clicked() {
                                    pick = Some(Target::Cli { label: destino.texto });
                                }
                            }
                            if !self.agents.is_empty() {
                                ui.separator();
                                for agent in self.agents.clone() {
                                    let on = matches!(&self.threads[index].target, Target::Agent { id, .. } if *id == agent.id);
                                    let logo = crate::ecosystem::harness_logo(&agent.cli);
                                    if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &agent.name, &agent.cli, on, !on).clicked() {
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
                        // Só o nome do modelo, como o `ProviderModelPicker` do t3code: o esforço fica no menu e na dica.
                        // Com o esforço junto ("Opus 5.5 · médio") a linha cheia passava de 810 px e tudo virava ícone.
                        let text = model_label;
                        // v0.2.2: o vídeo mostra agente e acesso com nome; o modelo é o primeiro a virar só ícone.
                        let pill = chip_seletor(ui, Lead::Icon(Icon::Cpu), &text, 1);
                        let pill = if self.t3.effort.is_empty() {
                            pill
                        } else {
                            pill.on_hover_text(format!("{text} · esforço {}", crate::t3::models::effort_label(&self.t3.effort).to_lowercase()))
                        };
                        if super::atalhos_extra::pedido(ui.ctx(), "modelo") { Popup::toggle_id(ui.ctx(), Popup::default_response_id(&pill)); } // ENCAIXE paineis: atalho do seletor de modelo
                        Popup::menu(&pill)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .align(RectAlign::TOP_START)
                            .gap(6.0)
                            .show(|ui| {
                                ui.set_min_width(320.0);
                                ui.set_max_width(380.0);
                                grupo_menu(ui, &format!("Modelo do {cli}"));
                                let Some(catalog) = &catalog else {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(RichText::new("Lendo os modelos deste CLI…").size(13.0).color(c_muted()));
                                    });
                                    return;
                                };
                                // Sempre um modelo de verdade (pedido do Bernardo): sem a opção "Padrão do CLI".
                                let prefs = self.padroes();
                                let selected = self.t3.model.clone();
                                let ordem = prefs.extras.ordem_modelos.get(&cli).cloned().unwrap_or_default();
                                let visiveis = super::ajustes::nucleo::modelos_visiveis(&catalog.models, |m| m.id.as_str(), &ordem, &prefs.extras.favoritos, &prefs.hidden_models, &selected);
                                let logo = crate::ecosystem::harness_logo(&cli);
                                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                    if let Some(m) = super::atalhos_extra::no_seletor_de_modelos(ui.ctx(), visiveis.len()).and_then(|n| visiveis.get(n)) { self.t3.model = m.id.clone(); self.remember_padroes(); } // ENCAIXE paineis: modelPicker.jump.N
                                    for model in visiveis {
                                        if item_menu(ui, &self.logos, Some(Lead::Logo(logo)), &model.label, "", self.t3.model == model.id, true).on_hover_text(&model.id).clicked() {
                                            self.t3.model = model.id.clone();
                                            self.remember_padroes();
                                        }
                                    }
                                });
                                ui.separator();
                                grupo_menu(ui, "Esforço");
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
                                self.linha_modo_rapido(ui, &cli, model.as_deref().or(catalog.default_model.as_deref()).unwrap_or_default()); // ENCAIXE paridade-c: T3 #33588
                                ui.label(RichText::new(format!("Fonte: {}", catalog.source)).size(11.5).color(c_muted()));
                            });
                        // A conta do Claude tem seletor próprio, com o nome à vista (a instância do provedor no t3code).
                        if cli == "Claude Code" {
                            let account = self.account_of(&current.map(|i| self.threads[i].account.clone()).unwrap_or_default());
                            let pill = chip_seletor(ui, Lead::Icon(Icon::User), &account.name, 1);
                            Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                                ui.set_min_width(300.0);
                                grupo_menu(ui, "Conta do Claude");
                                for acc in self.ag.accounts.clone() {
                                    let title = self.ag_title(&acc);
                                    let (nome, detalhe) = title.split_once(" · ").map(|(a, b)| (a.to_owned(), b.to_owned())).unwrap_or((title.clone(), String::new()));
                                    if item_menu(ui, &self.logos, Some(Lead::Icon(Icon::User)), &nome, &detalhe, acc.id == account.id, true).clicked() {
                                        self.set_account(ui.ctx(), &acc.id);
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if item_menu(ui, &self.logos, Some(Lead::Icon(Icon::Bars)), "Gerenciar contas e uso…", "", false, true).clicked() {
                                    self.open_overlay(ui.ctx(), super::agentico::Overlay::Uso);
                                    ui.close();
                                }
                            });
                        }
                        let (mode_label, mode_icon) = rotulo_modo(&self.t3.mode);
                        let pill = chip_seletor(ui, Lead::Icon(mode_icon), mode_label, 1);
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(300.0);
                            grupo_menu(ui, "Modo");
                            for (mode, about) in [
                                ("talk", "Responde e trabalha direto."),
                                ("plan", "Só propõe um plano, sem alterar nada."),
                                ("create", "Implementa na pasta e confere."),
                            ] {
                                let (nome, icone) = rotulo_modo(mode);
                                if item_menu(ui, &self.logos, Some(Lead::Icon(icone)), nome, about, self.t3.mode == mode, true).clicked() {
                                    self.set_mode(mode);
                                    ui.close();
                                }
                            }
                        });
                        let (perm_label, perm_icon) = rotulo_acesso(if self.t3.mode == "plan" { "read" } else { &self.access });
                        let mut pill = chip_seletor(ui, Lead::Icon(perm_icon), perm_label, 2);
                        if cli == "Claude Code" {
                            let nomes = self.mcp_ativos(current);
                            if !nomes.is_empty() {
                                pill = pill.on_hover_text(format!("{perm_label} · MCP ativos: {}", nomes.join(", ")));
                            }
                        }
                        Popup::menu(&pill).align(RectAlign::TOP_START).gap(6.0).show(|ui| {
                            ui.set_min_width(330.0);
                            grupo_menu(ui, "Acesso");
                            if self.t3.mode == "plan" {
                                ui.label(RichText::new("No modo Planejar o acesso fica em só leitura.").size(12.0).color(c_muted()));
                            }
                            for (access, about) in [
                                ("read", "Lê a pasta e não altera nada."),
                                ("edit", "Altera arquivos da pasta; o diff aparece no fim."),
                                ("approve", "Pergunta antes de cada ação que exige autorização."),
                                ("full", "Acesso completo ao computador, fora da pasta."),
                            ] {
                                if access == "approve" && !supports_approval {
                                    continue;
                                }
                                let (nome, icone) = rotulo_acesso(access);
                                if item_menu(ui, &self.logos, Some(Lead::Icon(icone)), nome, about, self.access == access, true).clicked() {
                                    self.set_access(access);
                                    ui.close();
                                }
                            }
                            if current.is_none() && self.oferece_worktree() {
                                ui.separator();
                                ui.checkbox(&mut self.t3.new_worktree, "Usar worktree para esta conversa")
                                    .on_hover_text("Abre uma cópia do último commit numa branch própria.");
                            }
                            if cli == "Claude Code" {
                                ui.separator();
                                self.menu_mcp(ui, current);
                            }
                            ui.separator();
                            self.verification_menu(ui, current, running);
                        });
                    }
                    // v0.2.2: "Várias IAs" é um chip da esquerda, logo depois do acesso, como no vídeo.
                    if current.is_none() {
                        self.many_button(ui);
                    }
                    let left_used = ui.cursor().min.x - row_left;
                    let right_used = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // Mede pelo cursor (que anda para a esquerda), não por `min_rect`: este ocupava a sobra da linha e
                        // a medida passava sempre da largura livre, deixando os seletores só com ícone (captura image.png).
                        let direita = ui.cursor().max.x;
                        // Grupo da direita do `ComposerFooterControls` do t3code: botões de 32 px a 4 px um do outro e o
                        // enviar redondo de 36 px na ponta (era 40, com o clipe de 34 e o microfone de 36 desalinhados).
                        // Os 10 px poupados fazem agente e modelo caberem com nome na janela mínima.
                        ui.spacing_mut().item_spacing.x = espaco::S;
                        let has_text = !self.composer.trim().is_empty() || !self.contexts.is_empty() || self.compositor_tem_anexo();
                        if running && !has_text {
                            // v0.2.2: parar não é ação destrutiva; fica no círculo branco do vídeo, com o quadrado preto.
                            if botao_redondo(ui, Icon::Stop, REDONDO, true, false, true).on_hover_text("Parar").clicked()
                                && let Some(index) = current
                            {
                                self.stop_run(index);
                            }
                        } else {
                            let ready = (has_text || self.ditado_bloqueia_envio()) && target.is_some(); // ENCAIXE o-voz-ui
                            let orientar = current.filter(|&index| self.pode_orientar(index));
                            let tip = match (orientar, running) {
                                (Some(_), _) => "Direcionar o agente (Enter) · Ctrl+Enter põe na fila",
                                (None, true) => "Pôr na fila (Enter): vai quando o turno atual terminar",
                                (None, false) => "Enviar (Enter) · nova linha com Shift+Enter",
                            };
                            let clicked = botao_redondo(ui, Icon::ArrowUp, REDONDO, true, false, ready).on_hover_text(tip).clicked();
                            if (clicked || enter) && ready && !self.ditado_enviar_depois(ui.ctx()) {
                                let fundo = matches!(intencao, Some(crate::t3::editor_rico::IntencaoEnvio::Fundo));
                                if self.apply_edit(ui.ctx()) { // ENCAIXE interface: a edição inválida não envia
                                    let alternativo = matches!(intencao, Some(crate::t3::editor_rico::IntencaoEnvio::Alternativo));
                                    match orientar.filter(|_| !alternativo) {
                                        Some(index) => self.steer_turn(index),
                                        None => {
                                            if !self.send_many(ui.ctx()) {
                                                self.send(ui.ctx());
                                            }
                                        }
                                    }
                                }
                                if fundo && current.is_none() && self.current.is_some() {
                                    self.new_thread();
                                }
                                self.t3.focus_composer = true;
                            }
                        }
                        // Microfone ao lado do enviar, como o `ComposerSpeechButton` do T3 (lógica em `ditado.rs`).
                        self.botao_microfone(ui);
                        if let Some(index) = current
                            && can_steer && !self.composer.trim().is_empty() && self.contexts.is_empty() && self.ag.images.is_empty() && self.comp.arquivos.is_empty()
                            && !crate::t3::paridade_b::comando_barra::e_comando_de_barra(&self.composer, false) // ENCAIXE paridade-b: T3 #40316
                            && (small_btn(ui, "Orientar").on_hover_text("Envia a orientação para o turno em andamento (Enter).").clicked()
                                || ui.input_mut(|input| input.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Enter)))
                        {
                            self.steer_turn(index);
                        }
                        let open = self.ag.overlay == Some(super::agentico::Overlay::Anexo);
                        // Clipe de papel (Lucide `Paperclip`) em botão fantasma, como o anexo do compositor do t3code.
                        let clip = botao_redondo(ui, Icon::Clip, REDONDO, false, open, true).on_hover_text("Anexar: arquivo da pasta, nota do Obsidian, AI Memory ou imagem");
                        self.ag.clip_rect = Some(clip.rect);
                        if clip.clicked() {
                            self.open_overlay(ui.ctx(), super::agentico::Overlay::Anexo);
                        }
                        self.context_ring(ui, current);
                        // O selo de "enviado" é opcional: fica fora da medida (senão a linha cheia nunca cabia e os
                        // seletores ficavam só com ícone mesmo em 1280 px) e só aparece se ainda sobra lugar.
                        let medida = direita - ui.cursor().max.x;
                        if !compact && ui.available_width() > 110.0 {
                            self.sent_badge(ui);
                        }
                        medida
                    }).inner;
                    let medido = left_used + right_used + 16.0;
                    // Medida de cada nível a partir deste quadro: o nível atual é medido; os mais largos são estimados
                    // somando o que os seletores compactos economizaram. Antes, a medida cheia do primeiro quadro (com
                    // "Várias IAs", antes de a conversa abrir) ficava presa e os seletores nunca voltavam a ter nome.
                    let economia = |p: u8| ui.data(|d| d.get_temp::<f32>(Id::new(super::t3::botoes::ECONOMIA).with(p))).unwrap_or(0.0);
                    let (cheia, meio) = match nivel {
                        0 => (Some(medido), None),
                        1 => (Some(medido + economia(1)), Some(medido)),
                        _ => (Some(medido + economia(1) + economia(2)), Some(medido + economia(2))),
                    };
                    let mut mudou = false;
                    for (id, nova, antes) in [(need_full_id, cheia, need_full), (need_mid_id, meio, need_mid)] {
                        if let Some(nova) = nova
                            && (nova - antes).abs() > 1.0
                        {
                            ui.data_mut(|d| d.insert_temp(id, nova));
                            mudou = true;
                        }
                    }
                    if mudou {
                        ui.ctx().request_discard("compositor mediu a linha");
                    }
                });
                ui.data_mut(|d| {
                    d.insert_temp(Id::new("t3-compacto"), false);
                    d.insert_temp(Id::new(NIVEL_COMPACTO), 0u8);
                });
                if self.t3.agent_draft {
                    ui.add_space(8.0);
                    self.agent_card(ui);
                }
            });
        brilho_do_canto(ui.painter(), composer_rect.response.rect, RAIO_CARTAO as f32);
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

    /// Os servidores MCP do Claude no menu de acesso: liga/desliga e os nomes dos que entram no turno.
    fn menu_mcp(&mut self, ui: &mut Ui, current: Option<usize>) {
        let mut mcp = self.t3.mcp;
        if ui.checkbox(&mut mcp, "Usar os MCP do Claude")
            .on_hover_text("Os servidores MCP configurados no seu Claude (e no projeto) entram em cada turno, em qualquer conta.")
            .changed()
        {
            self.t3.mcp = mcp;
            if let Some(index) = current {
                self.threads[index].mcp = mcp;
                self.save_threads();
            }
        }
        if !mcp {
            ui.label(RichText::new("Modo enxuto: o Claude roda sem servidores MCP.").size(12.0).color(c_muted()));
            return;
        }
        let account = self.account_of(&current.map(|i| self.threads[i].account.clone()).unwrap_or_default());
        let nomes = crate::mcp::servidores_ativos(std::path::Path::new(&self.work_cwd()), &account.dir);
        if nomes.is_empty() {
            ui.label(RichText::new("Nenhum servidor MCP configurado no Claude.").size(12.0).color(c_muted()));
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(320.0);
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                icon(ui.painter(), Rect::from_min_size(ui.cursor().min + vec2(0.0, 2.0), Vec2::splat(14.0)), Icon::Plug, c_muted());
                ui.add_space(18.0);
                ui.label(RichText::new(format!("{} ativos: {}", nomes.len(), nomes.join(", "))).size(12.0).color(c_muted()));
            });
        }
    }

    /// Os nomes dos MCP que entram no próximo turno do Claude (para a dica do seletor de acesso).
    fn mcp_ativos(&self, current: Option<usize>) -> Vec<String> {
        if !self.t3.mcp {
            return Vec::new();
        }
        let account = self.account_of(&current.map(|i| self.threads[i].account.clone()).unwrap_or_default());
        crate::mcp::servidores_ativos(std::path::Path::new(&self.work_cwd()), &account.dir)
    }
}

fn passos(n: usize) -> String {
    if n == 1 { "1 passo".into() } else { format!("{n} passos") }
}

/// Nome e ícone do modo da conversa no seletor do compositor.
pub(super) fn rotulo_modo(mode: &str) -> (&'static str, Icon) {
    match mode {
        "plan" => ("Planejar", Icon::ListChecks),
        "create" => ("Criar", Icon::Pencil),
        _ => ("Conversar", Icon::Chat),
    }
}

/// Nome e ícone do acesso no seletor do compositor (os do modo de execução do t3code).
pub(super) fn rotulo_acesso(access: &str) -> (&'static str, Icon) {
    match access {
        "full" => ("Acesso total", Icon::LockOpen),
        "edit" => ("Pode editar", Icon::Pencil),
        "approve" => ("Pedir aprovação", Icon::Shield),
        _ => ("Só leitura", Icon::Eye),
    }
}

/// Nível de compactação da linha do compositor, pelas larguras medidas no quadro anterior: 0 com todos os nomes,
/// 1 com modo, acesso e conta só no ícone, 2 com todos só no ícone. Larguras ainda não medidas valem 0.
pub(super) fn nivel_compacto(livre: f32, precisa_cheia: f32, precisa_meio: f32) -> u8 {
    if livre >= precisa_cheia.max(560.0) {
        0
    } else if livre >= precisa_meio {
        1
    } else {
        2
    }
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

    /// Bug da captura image.png (20/11): numa janela comum a barra do compositor só mostrava ícones minúsculos com
    /// seta, sem nome. Agora a linha só perde nomes quando não cabe, e por etapas: primeiro modo, acesso e conta.
    #[test]
    fn compositor_mostra_nomes_quando_cabe() {
        assert_eq!(nivel_compacto(780.0, 700.0, 520.0), 0, "780 px livres e 700 pedidos: todos com nome");
        assert_eq!(nivel_compacto(640.0, 700.0, 520.0), 1, "aperta: modo, acesso e conta viram ícone; agente e modelo ficam");
        assert_eq!(nivel_compacto(400.0, 700.0, 520.0), 2, "muito estreito: só ícones");
        assert_eq!(nivel_compacto(800.0, 0.0, 0.0), 0, "antes de medir, começa com os nomes");
        // O seletor com nome é bem mais largo que o só-ícone, e o só-ícone ainda é um alvo de clique confortável.
        assert!(seletor_largura(80.0, false) >= 80.0 + 40.0);
        assert!(seletor_largura(80.0, true) < seletor_largura(80.0, false) - 60.0);
        assert!(seletor_largura(80.0, true) >= 44.0);
        assert_eq!(rotulo_acesso("full"), ("Acesso total", Icon::LockOpen));
        assert_eq!(rotulo_modo("create"), ("Criar", Icon::Pencil));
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
