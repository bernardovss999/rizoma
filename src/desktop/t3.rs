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
use super::inicio::{destinos_do_seletor, markdown, provider_of, target_logo};
use super::*;
use crate::t3::diff::{self, FileDiff};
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
mod compositor;
mod conversa;
mod estado_ui;
/// Com o diff aberto numa janela estreita, a barra lateral recua para a conversa não ficar espremida.
pub(super) fn sidebar_yields_to_diff(window_width: f32, diff_open: bool) -> bool {
    diff_open && window_width < 1100.0
}

/// Largura mínima da conversa quando o diff está aberto.
pub(super) const CHAT_MIN_WIDTH: f32 = 480.0;
/// Faixa de largura do painel do diff: a conversa nunca fica menor que `CHAT_MIN_WIDTH` (mas o painel não passa de 640 nem cai de 300).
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
    /// Os agentes do chat de várias IAs que o próximo envio vai criar (o envio normal os grava na thread nova).
    pub(super) varias_novas: Vec<String>,
    /// A cadeia de passagens entre IAs de cada conversa em andamento (só em memória).
    pub(super) cadeias: HashMap<String, crate::t3::varias_ias::Cadeia>,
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
            varias_novas: Vec::new(),
            cadeias: HashMap::new(),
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
