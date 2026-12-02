//! As telas do Rizoma Desktop. Este arquivo tem a janela, a navegação, os dados vivos e os componentes
//! visuais comuns; cada página grande fica num submódulo de `desktop/`.

mod compositor;
mod memoria;
mod icones;
mod inicio;
mod paineis;
mod t3;
mod selecao;
mod barra_lateral;
mod cartao_thread; // ENCAIXE paridade-c: cartão da conversa no hover dos chips (T3 #38895)
mod modo_rapido_ui; // ENCAIXE paridade-c: interruptor Modo rápido no seletor de modelo (T3 #33588)
mod listras_recarga; // ENCAIXE paridade-c: listras de recarga na barra de limite (T3 #30407)
mod tamanho_anexo; // ENCAIXE paridade-c: extensão e tamanho do anexo (formatBytes do T3)
mod dobrar_diff; // ENCAIXE paridade-c: recolher/expandir tudo no diff (diffCollapse do T3)
mod tecla_altgr; // ENCAIXE paridade-c: AltGr digita texto, não dispara atalho (surfaceShortcutKey do T3)
mod desfazer_aviso; // ENCAIXE paridade-c: textos e prazo do aviso de desfazer (showThreadUndoNotice do T3)
mod relogio; // ENCAIXE paridade-c: useNowSecond/useNowMinute/useDeadline do T3
pub(crate) mod diff_proativo; // ENCAIXE paridade-c: diff do turno concluído abre sozinho (useProactivePanels do T3)
pub(crate) mod pr_graphql; // ENCAIXE paridade-c: reações e conversas de revisão do PR (T3 PullRequestReactions/ResolveThread)
pub(crate) mod pr_diff_arquivo; // ENCAIXE paridade-c: diff por arquivo do PR e nota de linha cortada (T3 cutLineNotes)
pub(crate) mod diff_turno; // ENCAIXE paridade-c: diff de um turno escolhido (T3 "Turn N")
pub(crate) mod diff_ramo; // ENCAIXE paridade-c: escopo Ramo e seletor de base no diff (baseRefChoices do T3)
pub(crate) mod visto_no_diff; // ENCAIXE paridade-c: "Visto" nos arquivos do diff (filesViewedStore do T3)
mod copia_html; // ENCAIXE paridade-c: copiar tabela como HTML (T3 #33286)
pub(crate) mod barra_logica;
mod agentico;
mod extras;
mod cerebro;
mod segundo_plano;
mod oficina;
mod agenda_view;
mod issues_view;
mod atalhos;
mod pergunta_view;
mod ditado;
mod recursos;
mod padroes_view;
mod subagentes_view;
mod eventos_da_conversa_view;
mod varias_ias_view;
mod editar_view;
pub(crate) mod ajustes;
#[cfg(test)]
mod testes_cartoes;
mod terminal_abas;
mod barra_ordem; // ENCAIXE paineis: ordem manual das threads
pub(in crate::desktop) mod atalhos_extra; // ENCAIXE paineis: atalhos padrão do T3 que faltavam
mod painel_proativo; // ENCAIXE paineis
mod commits;
mod foco;
mod captura_previa;
mod grafo_view;
mod dados_vivos;
mod cabecalho_rodape;
mod dialogos;
mod componentes;
pub(in crate::desktop) mod visual; // v0.2.2: primitivos do vídeo (cartão, segmentado, interruptor, chips, avisos…)
/// v0.2.1: a casca de página do T3 (barra com migalha, segmentados, gravura no espaço livre).
mod pagina;
mod uso_pagina;
mod rotinas_pagina;
mod carga_bg; // ENCAIXE interface: carga em segundo plano com cache
mod estado_da_interface; // ENCAIXE interface: estado de interface fora da pasta do projeto
mod previa_rtf; // ENCAIXE paridade-b: prévia de RTF
mod linhagem_view; // ENCAIXE paridade-b: Linhagem
/// v0.1.6: as placas de gravura da interface (cabeçalhos, estados vazios, grão dos cartões, base das telas largas).
mod gravuras;
/// A abertura animada, do app abrindo até o Início (`desktop/entrada/`).
mod entrada;
/// v0.1.6: o motor de movimento (curvas, animadores, rolagem inercial, gavetas, virada de página, toque).
mod movimento;
pub(in crate::desktop) use movimento::RolagemSuave;
/// v0.1.6: o quadro comum de toda tela depois da abertura (papel com grão, título em serifa, pílula, faixa de gravura)
/// e a história do app em capítulos (`../HISTORIA.md`).
mod atelier;
pub(in crate::desktop) use componentes::*;
/// v0.1.5: a biblioteca de padrões (espaços, tipos, raios, alturas, larguras e estados) que todas as telas usam.
mod estilo;
pub(in crate::desktop) use estilo::{altura, camada, coluna, degrau, espaco, estado, icone, largura, margem, raio, tipo};
mod construir;
mod quadro;
#[cfg(test)]
mod testes_janela;
#[cfg(test)]
mod ui_tests;
#[cfg(test)]
#[path = "../tests/regression/paineis_mod.rs"]
mod paineis_mod; // ENCAIXE paineis: regressões da v0.1.8
#[cfg(test)]
#[path = "../tests/regression/paridade_b_ui.rs"]
mod paridade_b_ui; // ENCAIXE paridade-b: regressões com a interface (v0.1.9)
#[cfg(test)]
#[path = "../tests/regression/paridade_c_desktop.rs"]
mod paridade_c_desktop; // ENCAIXE paridade-c: regressões da v0.1.9
#[cfg(test)]
#[path = "../tests/regression/cores-telas-pintavam-menta-e-coral-soltos.rs"]
mod cores_telas_pintavam_menta_e_coral_soltos;
#[cfg(test)]
#[path = "../tests/regression/paridade_desktop.rs"]
mod paridade_desktop; // ENCAIXE paridade v0.1.9: regressões que leem o estado interno do app
#[cfg(test)]
#[path = "../tests/regression/e2e_fluxos_criticos.rs"]
mod e2e_fluxos_criticos;
#[cfg(test)]
#[path = "../tests/regression/interface_mod.rs"]
mod interface_mod; // ENCAIXE interface: regressões da v0.2.0
#[cfg(test)]
#[path = "../tests/regression/design_v021_mod.rs"]
mod design_v021_mod;
#[cfg(test)]
#[path = "../tests/regression/forja_mod.rs"]
mod forja_mod; // ENCAIXE v021-bugs: telas de pull requests e issues

use crate::acervo::{Doc, Filter, Group};
use crate::ecosystem::{self, Ecosystem, Logos, Pick};
use crate::fontes::{self, Fontes};
use crate::harness::{self, Harness};
use crate::local::{Hit, Inventory, Local, Note, Project, Result, slugify};
use crate::motion::{self, Motion, ease_out_back, ease_out_cubic, mix, progress};
use crate::threads::{Context, Target, Thread};
use self::icones::{Icon, icon};
use crate::tema::{
    c_aviso, c_bright, c_card, c_destaque, c_destaque_hover, c_destaque_texto, c_foco, c_ink, c_line, c_muted, c_paper,
    c_perigo, c_sobre_destaque, c_sucesso,
};
use eframe::egui::{
    self, Align, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Layout, Margin, Rect, RichText, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc,
    thread,
    time::Duration,
};

const NAVY: Color32 = Color32::from_rgb(12, 12, 12); // ENCAIXE o-voz-ui: só preto, branco e cinza (era azul-marinho).
/// Azul-escuro fixo: texto sobre menta, olhos e fundos que não mudam com o tema (o texto do tema é `c_ink()`).
const DEEP: Color32 = Color32::from_rgb(12, 12, 12); // ENCAIXE o-voz-ui: preto neutro (era azul-escuro).
// v0.1.6: as telas pintam com os papéis de `tema.rs` (`c_destaque`, `c_destaque_texto`, `c_foco`, `c_sucesso`,
// `c_perigo`, `c_aviso`, `c_selecao`; na barra lateral, no terminal e nos quadros azul-marinho, `papeis_lateral()`).
// A menta, o verde-água, o coral e o âmbar soltos de antes ficam só nos testes que provam o caso de cada bug antigo.
#[cfg(test)]
const MINT: Color32 = Color32::from_rgb(98, 242, 221);
const PAPER: Color32 = Color32::from_rgb(245, 245, 245); // ENCAIXE o-voz-ui: branco neutro.
const PALE: Color32 = Color32::from_rgb(178, 178, 178); // ENCAIXE o-voz-ui: cinza neutro (era menta pálida).
#[cfg(test)]
const TEAL: Color32 = Color32::from_rgb(38, 170, 152);
/// Separador “de → para”, num caractere que as fontes do app têm.
#[cfg(test)]
const ARROW: &str = "  ›  ";
#[cfg(test)]
const CORAL: Color32 = Color32::from_rgb(214, 92, 70);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Graph,
    Memory,
    Auto,
    Apps,
    Settings,
}

const NAV: [(Page, &str); 4] = [
    (Page::Home, "Início"),
    (Page::Memory, "Memória"),
    (Page::Auto, "Bots e automações"),
    (Page::Apps, "Uso"),
];

/// Modelos e Automações são duas seções da mesma aba "Bots e automações": a aba acesa é a mesma nas duas.
fn nav_page(page: Page) -> Page {
    if page == Page::Graph { Page::Auto } else { page }
}

#[derive(Clone)]
enum Source {
    Vault,
    Memory(String),
}

impl Source {
    fn link(&self, note: &Note) -> String {
        match self {
            Self::Vault => format!(
                "Rizoma / {}, linhas {}–{}",
                note.path,
                note.start,
                note.start + note.text.lines().count().saturating_sub(1) as u32
            ),
            Self::Memory(project) => format!("AI Memory / local/{project}/{}", note.path),
        }
    }
}

#[derive(Clone)]
struct Selected {
    source: Source,
    note: Note,
}

#[derive(Default)]
struct Draft {
    memory: bool,
    memory_project: Option<String>,
    title: String,
    body: String,
    source: String,
}

enum Outcome {
    Status(bool, Option<String>, Option<Selected>),
    Search(Vec<(Source, Hit)>),
    Read(Selected),
    Saved(String),
    ProjectCreated(Project),
}

/// Formulário de “Novo projeto”.
#[derive(Default)]
struct ProjectDraft {
    title: String,
    id: String,
    /// O identificador foi editado à mão e não acompanha mais o nome.
    id_touched: bool,
    origins: Vec<String>,
    description: String,
}

/// Uma conversa em andamento: a sessão de um CLI ou o acompanhamento de uma entrega a um bot.
struct Run {
    events: mpsc::Receiver<crate::sessions::Event>,
    session: Option<crate::sessions::Session>,
    started: f64,
    restart_queue: bool,
    pause_queue: bool,
    verifying: bool,
}

struct Desktop {
    local: Option<Local>,
    inventory: Inventory,
    page: Page,
    query: String,
    project: String,
    projects: Vec<Project>,
    new_project: Option<ProjectDraft>,
    eco: Option<Ecosystem>,
    eco_at: f64,
    eco_pick: Option<Pick>,
    logos: Logos,
    hits: Option<Vec<(Source, Hit)>>,
    /// Onde a busca da Memória procura: 0 tudo, 1 só Obsidian, 2 só AI Memory.
    mem_scope: u8,
    selected: Option<Selected>,
    harnesses: Vec<Harness>,
    /// Modelo padrão de cada CLI, lido em segundo plano (a janela nunca lê os arquivos de configuração por quadro).
    cli_models: std::collections::HashMap<String, String>,
    /// Uso do Grok dos últimos 30 dias lido de `~/.grok` (em segundo plano); `None` até a primeira leitura.
    grok_uso: Option<crate::grok::Uso>,
    /// Pedidos de aprovação já avisados (`conversa/pedido`), para avisar uma vez só.
    avisos_vistos: std::collections::HashSet<String>,
    /// Versão (`--version`) de cada CLI, lida em segundo plano ao abrir as Configurações; `None` = ainda não leu.
    provedores_versao: Option<std::collections::HashMap<String, String>>,
    provedores_lendo: bool,
    // Dados vivos.
    fontes: Option<Fontes>,
    fontes_rx: Option<mpsc::Receiver<Result<Fontes>>>,
    fontes_wanted: bool,
    fontes_last: f64,
    fontes_error: String,
    /// Uso do ChatGPT / Codex lido direto da conta (`uso.rs`), que vale mais que o do último turno em disco.
    codex_live: Option<fontes::Codex>,
    codex_rx: Option<mpsc::Receiver<std::result::Result<fontes::Codex, String>>>,
    codex_at: f64,
    codex_note: String,
    usage_force: bool,
    live_rx: Option<mpsc::Receiver<Vec<PathBuf>>>,
    live_note: String,
    live_at: f64,
    // Acervo.
    acervo: Option<Vec<Doc>>,
    acervo_rx: Option<mpsc::Receiver<Result<Vec<Doc>>>>,
    acervo_wanted: bool,
    acervo_error: String,
    acervo_filter: Filter,
    acervo_group: Group,
    acervo_show: usize,
    // Harness do Início.
    threads: Vec<Thread>,
    threads_dirty_at: Option<f64>,
    atividade_pronta: bool,
    /// Agentes criados no Rizoma (`agentes.json`), com CLI e instruções próprios.
    agents: Vec<crate::agentes::Agent>,
    current: Option<String>,
    composer: String,
    /// O que vai com a próxima mensagem: notas, arquivos (o envelope do t3code).
    contexts: Vec<Context>,
    /// Contas do Claude, uso ao vivo, fila, menus e janelas do Início (`agentico.rs`).
    ag: agentico::Agentic,
    /// Anexos, rascunho por conversa e faixa do compositor (`compositor/mod.rs`).
    comp: compositor::Estado,
    /// Títulos por IA, commit e PR, histórico em matriz e o Claude pré-aquecido (`extras.rs`).
    ex: extras::Extras,
    /// Índice de relevância, notas relacionadas e captura para a memória (`cerebro.rs`).
    cb: cerebro::Cerebro,
    /// Configuração por projeto, prévia do site e GitHub depois do PR (`oficina.rs`).
    of: oficina::Oficina,
    /// v0.1.0: pedidos agendados nas conversas (`agenda_view.rs`).
    agenda: agenda_view::AgendaUi,
    /// O motor de rotinas (bots e automações), na pasta de dados.
    pub(in crate::desktop) rotinas: Option<crate::rotinas::Motor>,
    target: Option<Target>,
    edit: bool,
    /// `read`, `edit` ou `full`.
    access: String,
    cwd: String,
    runs: HashMap<String, Run>,
    /// O estado da interface do Início (barra lateral, diff, terminal, paleta).
    t3: t3::T3State,
    sent_at: Option<f64>,
    // Movimento e estado geral.
    motion_on: bool,
    shown_page: Page,
    forja: paineis::Forja, // ENCAIXE v021-bugs: telas de pull requests e issues
    page_at: f64,
    nav_from: f32,
    nav_pos: f32,
    hits_at: f64,
    feedback_at: f64,
    feedback_fresh: bool,
    phase: f32,
    last_frame: f64,
    draft: Option<Draft>,
    saving: bool,
    feedback: String,
    /// Aviso de queda ou travamento da última vez: frase curta e o registro a abrir. Fica até "Dispensar".
    incident: Option<(String, std::path::PathBuf)>,
    failed: bool,
    vault_ready: bool,
    engine_version: Option<String>,
    pending: Option<mpsc::Receiver<Result<Outcome>>>,
    /// `RIZOMA_SESSOES_ISOLADAS=1`: as sessões dos CLIs não carregam hooks, MCP nem instruções globais.
    isolated: bool,
    /// A abertura animada, enquanto está na tela (`entrada.rs`).
    entrada: Option<entrada::Entrada>,
    #[cfg(feature = "preview")]
    screenshot: Option<captura_previa::Captura>,
    #[cfg(feature = "preview")]
    preview_send: Option<(String, String)>,
    /// v0.2.1: a métrica da Uso pedida pela captura, aplicada no primeiro quadro.
    #[cfg(feature = "preview")]
    preview_ctx_uso: Option<usize>,
}

/// A janela: título, tamanho e o ícone da logo (barra de título e de tarefas), que vem de `crate::marca`.
fn janela(width: f32, height: f32) -> egui::ViewportBuilder {
    let viewport = egui::ViewportBuilder::default()
        .with_title(format!("Rizoma v{}", env!("CARGO_PKG_VERSION")))
        .with_inner_size([width, height])
        .with_min_inner_size([860.0, 620.0]);
    // Prévia de capturas (`--features preview`): a janela abre fora da tela e sem tomar o foco de quem usa o PC.
    #[cfg(feature = "preview")]
    let viewport = if std::env::var_os("RIZOMA_PREVIEW").is_some() { viewport.with_position([-6000.0, -6000.0]).with_active(false) } else { viewport };
    match crate::marca::icone_janela() {
        Some(icone) => viewport.with_icon(icone),
        None => viewport,
    }
}

pub fn launch(local: Result<Local>, pass_note: Option<String>, start: &str) -> eframe::Result {
    #[cfg(feature = "preview")]
    let height: f32 = std::env::var("RIZOMA_PREVIEW_HEIGHT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(850.0);
    #[cfg(not(feature = "preview"))]
    let height = 850.0;
    #[cfg(feature = "preview")]
    let width: f32 = std::env::var("RIZOMA_PREVIEW_WIDTH")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1280.0);
    #[cfg(not(feature = "preview"))]
    let width = 1280.0;
    entrada::tempos::marcar("launch");
    let options = eframe::NativeOptions {
        viewport: janela(width, height),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let start = start.to_owned();
    eframe::run_native(
        "Rizoma",
        options,
        Box::new(move |cc| {
            entrada::tempos::marcar("janela e GL prontos");
            let mut app = Desktop::new(cc, local, pass_note);
            entrada::tempos::marcar("Desktop::new");
            match start.as_str() {
                "graph" => app.page = Page::Graph,
                "projects" => app.page = Page::Memory,
                // Aberto pelo Agendador do Windows: dispara o pendente sem tomar a tela.
                "agendado" => cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                _ => {}
            }
            app.abrir_entrada(&cc.egui_ctx); // ENCAIXE abertura v0.1.9: sempre, em toda abertura do app.
            Ok(Box::new(app))
        }),
    )
}

/// Space Grotesk nos títulos e DM Sans no texto, com as famílias `space`, `dm` e `dm-bold`.
fn install_fonts(context: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        ("space", include_bytes!("../assets/space-grotesk-700.ttf").as_slice()),
        ("dm", include_bytes!("../assets/inter-400.ttf").as_slice()), // ENCAIXE o-voz-ui: Inter, a fonte do T3 (texto suave).
        ("dm-bold", include_bytes!("../assets/inter-600.ttf").as_slice()), // ENCAIXE o-voz-ui: Inter semibold (o "font-semibold" do T3).
    ] {
        fonts.font_data.insert(name.into(), FontData::from_static(bytes).into());
        let mut fallback = fonts.families[&FontFamily::Proportional].clone();
        fallback.insert(0, name.into());
        fonts.families.insert(FontFamily::Name(name.into()), fallback);
    }
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, "dm".into());
    }
    entrada::instalar_fontes(&mut fonts);
    context.set_fonts(fonts);
}

fn env_path(name: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).unwrap_or_default()
}

/// Junta os resultados das duas memórias alternando as fontes, para nenhuma esconder a outra.
fn merge_hits(hits: Vec<(Source, Hit)>) -> Vec<(Source, Hit)> {
    let (mut vault, mut memory): (Vec<_>, Vec<_>) = hits.into_iter().partition(|(s, _)| matches!(s, Source::Vault));
    vault.reverse();
    memory.reverse();
    let mut out = Vec::new();
    while !vault.is_empty() || !memory.is_empty() {
        out.extend(memory.pop());
        out.extend(vault.pop());
    }
    out
}

/// Nome curto de um arquivo vigiado, para o aviso de atualização.
fn describe_path(path: &str) -> String {
    let rules = [
        (".codex/config.toml", "config do Codex"),
        (".codex/sessions", "sessões do Codex"),
        (".claude/settings.json", "config do Claude Code"),
        (".claude.json", "conta do Claude Code"),
        ("opencode.json", "config do OpenCode"),
        ("opencode.db", "uso do OpenCode"),
        ("hermes/config.yaml", "config do Hermes"),
        ("hermes/state.db", "uso do Hermes"),
        ("Codex/bin", "instalação do Codex"),
        ("/Programs", "programas instalados"),
        ("hermes/bin", "instalação do Hermes"),
        ("claude.exe", "instalação do Claude Code"),
    ];
    rules
        .iter()
        .find(|(needle, _)| path.contains(needle))
        .map(|(_, name)| (*name).to_owned())
        .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).to_owned())
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // v0.1.0: o vigia registra em `travamentos.log` a etapa em que a janela ficar parada mais de 2 s.
        crate::vigia::frame_begin();
        self.frame(ctx);
        crate::vigia::frame_end();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.compositor_gravar_agora(); // ENCAIXE interface: o rascunho pendente sai antes de fechar
        if self.threads_dirty_at.is_some() {
            self.save_threads();
        }
        // A gravação já saiu desta thread; espera a última versão antes do processo acabar.
        crate::threads::flush_saves();
    }
}

impl Desktop {
    /// Relê em segundo plano o modelo padrão de cada CLI; a Uso e o grafo usam a cópia em memória.
    fn refresh_cli_models(&self, ctx: &egui::Context) {
        self.background(ctx, || crate::grok::uso(&env_path("USERPROFILE"), std::time::SystemTime::now()), |d, uso| d.grok_uso = Some(uso));
        self.background(ctx, || ecosystem::cli_models(&env_path("USERPROFILE"), &env_path("LOCALAPPDATA")), |d, found| {
            d.cli_models = found;
            if d.fontes.is_some() {
                d.eco = Some(d.build_eco());
            }
        });
    }

}

/// Visual do egui para o tema: o claro de sempre ou o escuro, ambos com cartões, bordas e cantos do Rizoma.
fn visuals_for(escuro: bool) -> egui::Visuals {
    let mut visuals = if escuro { egui::Visuals::dark() } else { egui::Visuals::light() };
    let paleta = if escuro { crate::tema::ESCURA } else { crate::tema::CLARA };
    visuals.panel_fill = paleta.paper;
    // Sem `override_text_color`: com ele, a dica de todo campo vazio (`hint_text`) saía na cor do texto e parecia um
    // valor preenchido (branca no escuro). A tinta vai para o texto de cada estado dos controles e a dica fica cinza.
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(paleta.muted);
    for w in [&mut visuals.widgets.noninteractive, &mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active, &mut visuals.widgets.open] {
        w.fg_stroke.color = paleta.ink;
    }
    visuals.extreme_bg_color = paleta.card;
    // Seleção (texto, item escolhido de menu) no papel `selecao` (menta suave): o destaque cheio fica para o botão principal.
    visuals.selection.bg_fill = crate::tema::papeis(escuro).selecao;
    visuals.selection.stroke = Stroke::new(1.0_f32, paleta.ink);
    visuals.window_fill = paleta.paper;
    visuals.window_stroke = Stroke::new(1.0_f32, paleta.line);
    visuals.faint_bg_color = paleta.card;
    // Botões comuns do egui no desenho do t3code: fundo de cartão, borda fina neutra, raio de 8 px
    // (`--control-radius`). O hover escurece a borda; a cor de destaque fica para o botão principal.
    visuals.widgets.inactive.weak_bg_fill = paleta.card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, paleta.line);
    visuals.widgets.hovered.weak_bg_fill = paleta.bright;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, mix(paleta.line, paleta.ink, 0.35));
    for w in [&mut visuals.widgets.noninteractive, &mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active, &mut visuals.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);
    }
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, paleta.line);
    // Menus e janelas: raio de 8/12 px e sombra curta, como `menu.tsx` e `dialog.tsx` do t3code.
    let sombra = if escuro { Color32::BLACK } else { paleta.ink };
    visuals.menu_corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);
    visuals.window_corner_radius = egui::CornerRadius::same(raio::CARTAO);
    // v0.2.2: janelas e diálogos no cartão do vídeo (fundo `#0e0e0e`, contorno finíssimo, raio 18); menus com raio 12;
    // campos de texto no `#151515` do vídeo.
    let v = crate::tema::visual(escuro);
    visuals.window_fill = v.cartao;
    visuals.window_stroke = Stroke::new(1.0_f32, v.cartao_contorno);
    visuals.window_corner_radius = egui::CornerRadius::same(visual::medida::CARTAO_RAIO);
    visuals.menu_corner_radius = egui::CornerRadius::same(raio::CARTAO);
    visuals.extreme_bg_color = v.campo;
    visuals.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: sombra.gamma_multiply(if escuro { 0.45 } else { 0.14 }) };
    visuals.window_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: sombra.gamma_multiply(if escuro { 0.55 } else { 0.18 }) };
    visuals
}

#[cfg(test)]
#[path = "../tests/regression/logo-antiga-em-algum-lugar.rs"]
mod logo_antiga_em_algum_lugar;
#[cfg(test)]
#[path = "../tests/regression/paridade_d_desktop.rs"]
mod paridade_d_desktop; // ENCAIXE paridade-d: regressões da v0.1.9
