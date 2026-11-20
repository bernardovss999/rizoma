//! As telas do Rizoma Desktop. Este arquivo tem a janela, a navegação, os dados vivos e os componentes
//! visuais comuns; cada página grande fica num submódulo de `desktop/`.

mod memoria;
mod esteiras_view;
mod icones;
mod inicio;
mod mapa;
mod paineis;
mod t3;
mod barra_lateral;
pub(crate) mod barra_logica;
mod agentico;
mod extras;
mod cerebro;
mod segundo_plano;
mod oficina;
mod agenda_view;
mod atalhos;
mod pergunta_view;
mod ditado;
mod recursos;
mod padroes_view;
mod subagentes_view;
mod varias_ias_view;
mod editar_view;
mod ajustes;
#[cfg(test)]
pub(crate) mod testes_cartoes;
mod terminal_abas;
mod commits;
mod foco;
#[cfg(test)]
mod ui_tests;

use crate::acervo::{Doc, Filter, Group};
use crate::ecosystem::{self, Ecosystem, Logos, Pick};
use crate::fontes::{self, Fontes};
use crate::harness::{self, Harness};
use crate::local::{Hit, Inventory, Local, Note, Project, Result, slugify};
use crate::motion::{self, Motion, ease_out_back, ease_out_cubic, mix, progress};
use crate::threads::{Context, Target, Thread};
use self::icones::{Icon, icon};
use crate::tema::{c_bright, c_card, c_ink, c_line, c_muted, c_paper};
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

const NAVY: Color32 = Color32::from_rgb(4, 44, 62);
/// Azul-escuro fixo: texto sobre menta, olhos e fundos que não mudam com o tema (o texto do tema é `c_ink()`).
const DEEP: Color32 = Color32::from_rgb(7, 28, 45);
const MINT: Color32 = Color32::from_rgb(98, 242, 221);
const PAPER: Color32 = Color32::from_rgb(248, 244, 237);
const PALE: Color32 = Color32::from_rgb(195, 225, 224);
const TEAL: Color32 = Color32::from_rgb(38, 170, 152);
const MINT_LIGHT: Color32 = Color32::from_rgb(158, 250, 236);
/// Separador “de → para” das esteiras, num caractere que as fontes do app têm.
const ARROW: &str = "  ›  ";
const CORAL: Color32 = Color32::from_rgb(214, 92, 70);
const AMBER: Color32 = Color32::from_rgb(214, 160, 40);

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
    /// Texto do registro diário, lido uma vez até o próximo turno.
    atividade_cache: String,
    atividade_pronta: bool,
    /// Agentes criados no Rizoma (`agentes.json`), separados dos bots do OpenBot.
    agents: Vec<crate::agentes::Agent>,
    current: Option<String>,
    composer: String,
    /// O que vai com a próxima mensagem: notas, arquivos (o envelope do t3code).
    contexts: Vec<Context>,
    /// Contas do Claude, uso ao vivo, fila, menus e janelas do Início (`agentico.rs`).
    ag: agentico::Agentic,
    /// Títulos por IA, commit e PR, histórico em matriz e o Claude pré-aquecido (`extras.rs`).
    ex: extras::Extras,
    /// Índice de relevância, notas relacionadas e captura para a memória (`cerebro.rs`).
    cb: cerebro::Cerebro,
    /// Configuração por projeto, prévia do site e GitHub depois do PR (`oficina.rs`).
    of: oficina::Oficina,
    /// v0.1.0: pedidos agendados nas conversas (`agenda_view.rs`).
    agenda: agenda_view::AgendaUi,
    target: Option<Target>,
    edit: bool,
    /// `read`, `edit` ou `full`.
    access: String,
    cwd: String,
    runs: HashMap<String, Run>,
    /// O estado da interface do Início (barra lateral, diff, terminal, paleta).
    t3: t3::T3State,
    sent_at: Option<f64>,
    auto_filter: u8,
    // Edição das esteiras.
    editor: Option<esteiras_view::Editor>,
    linker: Option<esteiras_view::Linker>,
    confirm: Option<esteiras_view::Confirm>,
    changes: Vec<esteiras_view::Change>,
    creator: Option<esteiras_view::Creator>,
    /// O bot escolhido no mapa de esteiras e o que está sendo editado nele.
    map_pick: Option<String>,
    bot_cfg: Option<mapa::BotCfg>,
    // Movimento e estado geral.
    motion_on: bool,
    shown_page: Page,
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
    #[cfg(feature = "preview")]
    screenshot: Option<(std::path::PathBuf, bool)>,
    #[cfg(feature = "preview")]
    preview_send: Option<(String, String)>,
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("Rizoma v{}", env!("CARGO_PKG_VERSION")))
            .with_inner_size([width, height])
            .with_min_inner_size([860.0, 620.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let start = start.to_owned();
    eframe::run_native(
        "Rizoma",
        options,
        Box::new(move |cc| {
            let mut app = Desktop::new(cc, local, pass_note);
            match start.as_str() {
                "graph" => app.page = Page::Graph,
                "projects" => app.page = Page::Memory,
                // Aberto pelo Agendador do Windows: dispara o pendente sem tomar a tela.
                "agendado" => cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                _ => {}
            }
            Ok(Box::new(app))
        }),
    )
}

/// Space Grotesk nos títulos e DM Sans no texto, com as famílias `space`, `dm` e `dm-bold`.
fn install_fonts(context: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        ("space", include_bytes!("../assets/space-grotesk-700.ttf").as_slice()),
        ("dm", include_bytes!("../assets/dm-sans-400.ttf").as_slice()),
        ("dm-bold", include_bytes!("../assets/dm-sans-700.ttf").as_slice()),
    ] {
        fonts.font_data.insert(name.into(), FontData::from_static(bytes).into());
        let mut fallback = fonts.families[&FontFamily::Proportional].clone();
        fallback.insert(0, name.into());
        fonts.families.insert(FontFamily::Name(name.into()), fallback);
    }
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, "dm".into());
    }
    context.set_fonts(fonts);
}

fn env_path(name: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).unwrap_or_default()
}

impl Desktop {
    fn new(cc: &eframe::CreationContext<'_>, local: Result<Local>, pass_note: Option<String>) -> Self {
        let context = &cc.egui_ctx;
        install_fonts(context);
        context.set_theme(egui::ThemePreference::Light);
        // O tema salvo já na primeira pintura (o padrão agora é o escuro): sem piscar claro ao abrir.
        let tema_inicial = local.as_ref().ok().map(|l| crate::padroes::load(&l.data_path("padroes.json")).theme).unwrap_or_else(|| crate::tema::PADRAO.into());
        let escuro_inicial = crate::tema::escuro_para(&tema_inicial, context.system_theme() == Some(egui::Theme::Dark));
        crate::tema::definir_escuro(escuro_inicial);
        context.set_visuals(visuals_for(escuro_inicial));
        let mut style = (*context.style()).clone();
        // Densidade do t3code: controles de 28 px, texto de 14 px, 8×6 px entre itens.
        style.spacing.interact_size.y = 28.0;
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(10.0, 4.0);
        style.spacing.menu_margin = Margin::same(6);
        style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.0));
        style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.5));
        style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(11.5));
        style.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(15.5));
        // Painéis, menus e recolhíveis do egui no ritmo do t3code (`duration-200`); sem animação, na hora.
        style.animation_time = if std::env::var_os("RIZOMA_SEM_ANIMACAO").is_some() { 0.0 } else { 0.2 };
        context.set_style(style);
        let feedback = local.as_ref().err().map(ToString::to_string).unwrap_or_default();
        let failed = local.is_err();
        let local = local.ok();
        // v0.1.0: se a janela travou ou caiu desde a última abertura, avisa onde (registro do vigia).
        let incident = local.as_ref().and_then(|l| crate::vigia::unseen_incident_parts(&l.data_path("")));
        let inventory = local.as_ref().and_then(|l| l.inventory().ok()).unwrap_or_default();
        let projects = local.as_ref().map(Local::projects).unwrap_or_default();
        let logos = ecosystem::load_logos(context);
        let harnesses = {
            let mut list = harness::catalog(&harness::Roots::from_env(), Local::openbot_exe().is_some());
            if let Some(l) = &local {
                harness::apply_overrides(&mut list, &crate::padroes::load(&l.data_path("padroes.json")).exe_paths);
            }
            list
        };
        let mut threads = local
            .as_ref()
            .map(|l| crate::orquestracao::ponte::carregar(&l.data_path("harness-threads.json")))
            .unwrap_or_default();
        let keys = local.as_ref().and_then(|l| std::fs::read_to_string(l.data_path("atalhos.json")).ok()).map(|raw| crate::t3::atalhos::Custom::parse(&raw)).unwrap_or_default();
        for thread in &mut threads {
            thread.recover_interrupted();
        }
        let agents = local
            .as_ref()
            .map(|l| crate::agentes::load(&l.data_path("agentes.json")))
            .unwrap_or_default();
        let cwd = local.as_ref().map(|l| l.vault().display().to_string()).unwrap_or_default();
        let target = harnesses
            .iter()
            .find(|h| inicio::provider_of(&h.label).is_some())
            .map(|h| Target::Cli { label: h.label.clone() });
        let mut app = Self {
            local,
            inventory,
            page: Page::Home,
            query: String::new(),
            project: "rizoma".into(),
            projects,
            new_project: None,
            eco: None,
            eco_at: 0.0,
            eco_pick: None,
            logos,
            hits: None,
            mem_scope: 0,
            selected: None,
            harnesses,
            cli_models: Default::default(),
            grok_uso: None,
            avisos_vistos: Default::default(),
            provedores_versao: None,
            provedores_lendo: false,
            fontes: None,
            fontes_rx: None,
            fontes_wanted: true,
            fontes_last: -100.0,
            fontes_error: String::new(),
            codex_live: None,
            codex_rx: None,
            codex_at: -1000.0,
            codex_note: String::new(),
            usage_force: false,
            live_rx: None,
            live_note: String::new(),
            live_at: 0.0,
            acervo: None,
            acervo_rx: None,
            acervo_wanted: true,
            acervo_error: String::new(),
            acervo_filter: Filter { only_notes: true, ..Default::default() },
            acervo_group: Group::Folder,
            acervo_show: 40,
            threads,
            threads_dirty_at: None,
            atividade_cache: String::new(),
            atividade_pronta: false,
            agents,
            current: None,
            composer: String::new(),
            contexts: Vec::new(),
            ag: Default::default(),
            target,
            edit: false,
            access: "read".into(),
            cwd,
            runs: HashMap::new(),
            t3: t3::T3State::with_keys(keys),
            ex: Default::default(),
            cb: Default::default(),
            of: Default::default(),
            agenda: Default::default(),
            sent_at: None,
            auto_filter: 0,
            editor: None,
            linker: None,
            confirm: None,
            changes: Vec::new(),
            creator: None,
            map_pick: None,
            bot_cfg: None,
            motion_on: std::env::var_os("RIZOMA_SEM_ANIMACAO").is_none(),
            shown_page: Page::Home,
            page_at: 0.0,
            nav_from: 0.0,
            nav_pos: 0.0,
            hits_at: 0.0,
            feedback_at: 0.0,
            feedback_fresh: true,
            phase: 0.0,
            last_frame: 0.0,
            draft: None,
            feedback,
            incident,
            failed,
            vault_ready: false,
            engine_version: None,
            pending: None,
            saving: false,
            isolated: std::env::var_os("RIZOMA_SESSOES_ISOLADAS").is_some(),
            #[cfg(feature = "preview")]
            screenshot: std::env::var_os("RIZOMA_PREVIEW").map(|path| (path.into(), false)),
            #[cfg(feature = "preview")]
            preview_send: std::env::var("RIZOMA_PREVIEW_SEND")
                .ok()
                .map(|text| (text, std::env::var("RIZOMA_PREVIEW_CWD").unwrap_or_default())),
        };
        app.start_watch(context);
        app.refresh_cli_models(context);
        app.reattach_runs(context);
        #[cfg(feature = "preview")]
        app.preview_setup();
        app.start(context, move |local| {
            let vault = local.vault_status().is_ok();
            let selected = pass_note
                .map(|path| -> Result<_> {
                    let mut note = local.vault_read(&path, 1)?;
                    note.title = note
                        .text
                        .lines()
                        .find_map(|line| line.trim().strip_prefix("# "))
                        .filter(|title| !title.is_empty())
                        .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(&path).trim_end_matches(".md"))
                        .to_owned();
                    Ok(Selected { source: Source::Vault, note })
                })
                .transpose()?;
            let version = local
                .memory_status()
                .ok()
                .and_then(|status| status["version"].as_str().map(str::to_owned));
            Ok(Outcome::Status(vault, version, selected))
        });
        app
    }

    /// Cenas fixas para as capturas de tela da documentação (`--features preview`).
    #[cfg(feature = "preview")]
    fn preview_setup(&mut self) {
        let var = |name: &str| std::env::var(name).ok();
        match var("RIZOMA_PREVIEW_PAGE").as_deref() {
            Some("inicio") => self.page = Page::Home,
            Some("acervo") | Some("memoria") => self.page = Page::Memory,
            Some("grafo") | Some("modelos") => self.page = Page::Graph,
            Some("automacoes") => self.page = Page::Auto,
            Some("ias") | Some("uso") => self.page = Page::Apps,
            Some("configuracoes") => self.page = Page::Settings,
            // Configurações já rolada até a seção Voz (capturas do ditado).
            Some("voz") => self.abrir_secao_voz(),
            _ => {}
        }
        if let Some(label) = var("RIZOMA_PREVIEW_PICK") {
            self.eco_pick = Some(Pick::Harness(label));
        }
        if let Some(id) = var("RIZOMA_PREVIEW_THREAD") {
            self.open_thread(&id);
        }
        if let Some(flags) = var("RIZOMA_PREVIEW_T3") {
            self.t3.diff_open = flags.contains("diff");
            self.t3.term_open = flags.contains("term");
            if flags.contains("paleta") {
                self.t3.open_palette();
            }
            self.ag.pending_open = if flags.contains("uso") {
                Some(agentico::Overlay::Uso)
            } else if flags.contains("auto") {
                Some(agentico::Overlay::Automacao)
            } else if flags.contains("anexo") {
                Some(agentico::Overlay::Anexo)
            } else {
                None
            };
        }
        if let Some(text) = var("RIZOMA_PREVIEW_COMPOSER") {
            self.ag.pending_text = Some(text);
        }
        if let Some(model) = var("RIZOMA_PREVIEW_MODEL") {
            self.t3.model = model;
        }
        if let Some(access) = var("RIZOMA_PREVIEW_ACCESS") {
            self.access = access;
        }
    }

    /// Uma thread confere a cada 1,5 s os arquivos de configuração, os bancos e as pastas de instalação.
    /// Quando algo muda, a tela se atualiza na hora, mesmo com a janela em segundo plano.
    fn start_watch(&mut self, ctx: &egui::Context) {
        let (home, local, roaming) = (env_path("USERPROFILE"), env_path("LOCALAPPDATA"), env_path("APPDATA"));
        let mut paths = fontes::watched_paths(&home, &local, &roaming);
        if let Some(index) = Local::acervo_index() {
            paths.push(index.with_extension("sqlite-wal"));
            paths.push(index);
        }
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let mut watch = fontes::Watch::new(paths);
            loop {
                thread::sleep(Duration::from_millis(1500));
                let changed = watch.changed();
                if !changed.is_empty() {
                    if sender.send(changed).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            }
        });
        self.live_rx = Some(receiver);
    }

    fn poll_live(&mut self, ctx: &egui::Context, now: f64) {
        let mut changed = Vec::new();
        if let Some(receiver) = &self.live_rx {
            while let Ok(list) = receiver.try_recv() {
                changed.extend(list);
            }
        }
        if !changed.is_empty() {
            let mut names = Vec::new();
            let mut install = false;
            for path in &changed {
                let text = path.to_string_lossy().replace('\\', "/");
                if text.contains("Rizoma/knowledge") {
                    self.acervo_wanted = true;
                    names.push("índice do vault".to_owned());
                    continue;
                }
                if text.contains("/Programs") || text.contains("Codex/bin") || text.contains("hermes/bin") || text.ends_with("claude.exe") {
                    install = true;
                }
                self.fontes_wanted = true;
                names.push(describe_path(&text));
            }
            if install {
                // A busca dos executáveis varre o PATH (pode ter pasta de rede ou do Drive): fora da thread da janela.
                let overrides = self.t3.padroes.as_ref().map(|p| p.exe_paths.clone()).unwrap_or_default();
                self.background(ctx, move || {
                    let mut list = harness::catalog(&harness::Roots::from_env(), Local::openbot_exe().is_some());
                    harness::apply_overrides(&mut list, &overrides);
                    list
                }, |d, list| d.harnesses = list);
            }
            names.dedup();
            self.live_note = format!("{} mudou", names.join(", "));
            self.live_at = now;
        }
        // Sem mudança, uma releitura por minuto mantém relógios e próximos horários em dia.
        if now - self.fontes_last > 60.0 {
            self.fontes_wanted = true;
        }
        if self.fontes_wanted && self.fontes_rx.is_none() && now - self.fontes_last > 2.0
            && let Some(local) = self.local.clone()
        {
            self.fontes_wanted = false;
            self.fontes_last = now;
            let (sender, receiver) = mpsc::channel();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = sender.send(local.fontes());
                ctx.request_repaint();
            });
            self.fontes_rx = Some(receiver);
        }
        if let Some(receiver) = &self.fontes_rx
            && let Ok(answer) = receiver.try_recv()
        {
            self.fontes_rx = None;
            match answer {
                Ok(mut fontes) => {
                    if let Some(live) = &self.codex_live {
                        fontes.subs.codex = Some(live.clone());
                    }
                    self.fontes = Some(fontes);
                    self.fontes_error.clear();
                    self.refresh_cli_models(ctx);
                    let first = self.eco.is_none();
                    self.eco = Some(self.build_eco());
                    if first {
                        self.eco_at = now;
                    }
                }
                Err(error) => self.fontes_error = format!("Não li as fontes agora: {error}"),
            }
        }
        // Uso do ChatGPT / Codex direto da conta: ao pedir, e a cada dois minutos enquanto uma tela que o mostra
        // está aberta. Não abre conversa nem gasta cota.
        if let Some(receiver) = &self.codex_rx
            && let Ok(answer) = receiver.try_recv()
        {
            self.codex_rx = None;
            match answer {
                Ok(codex) => {
                    self.codex_note.clear();
                    if let Some(fontes) = &mut self.fontes {
                        fontes.subs.codex = Some(codex.clone());
                    }
                    self.codex_live = Some(codex);
                }
                Err(error) => self.codex_note = error,
            }
        }
        let shows_usage = matches!(self.page, Page::Apps | Page::Home | Page::Graph);
        if (self.usage_force || (shows_usage && now - self.codex_at > 120.0))
            && self.codex_rx.is_none()
            && let Some(Harness { delivery: harness::Delivery::Cli { exe, .. }, .. }) = self.harnesses.iter().find(|h| h.label == "Codex CLI").cloned()
        {
            self.usage_force = false;
            self.codex_at = now;
            let (sender, receiver) = mpsc::channel();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = sender.send(crate::uso::codex_rate_limits(&exe).map_err(|error| error.to_string()));
                ctx.request_repaint();
            });
            self.codex_rx = Some(receiver);
        }
        if self.acervo_wanted && self.acervo_rx.is_none()
            && let Some(local) = self.local.clone()
        {
            self.acervo_wanted = false;
            let (sender, receiver) = mpsc::channel();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = sender.send(local.acervo());
                ctx.request_repaint();
            });
            self.acervo_rx = Some(receiver);
        }
        if let Some(receiver) = &self.acervo_rx
            && let Ok(answer) = receiver.try_recv()
        {
            self.acervo_rx = None;
            match answer {
                Ok(docs) => {
                    self.acervo = Some(docs);
                    self.acervo_error.clear();
                }
                Err(error) => self.acervo_error = format!("Não li o índice do vault: {error}"),
            }
        }
    }

    /// O grafo de ferramentas a partir dos dados vivos e do modelo fixado em cada CLI.
    fn build_eco(&self) -> Ecosystem {
        let bots: Vec<ecosystem::Bot> = match &self.fontes {
            Some(fontes) if !fontes.bots.is_empty() => fontes
                .bots
                .iter()
                .map(|bot| ecosystem::Bot {
                    name: bot.name.clone(),
                    provider: bot.provider.clone(),
                    model: bot.model.clone(),
                    effort: bot.effort.clone(),
                })
                .collect(),
            _ => self
                .inventory
                .bots
                .iter()
                .map(|bot| ecosystem::Bot {
                    name: bot.name.clone(),
                    provider: String::new(),
                    model: bot.model.clone(),
                    effort: String::new(),
                })
                .collect(),
        };
        let mut eco = ecosystem::build(&self.harnesses, &bots, &self.cli_models);
        if self.fontes.as_ref().is_none_or(|f| f.bots.is_empty()) {
            eco.warning = Some(format!(
                "Não li os bots do OpenBot agora. Eles vêm do inventário de {}.",
                self.inventory.checked
            ));
        }
        eco
    }

    fn start(&mut self, ctx: &egui::Context, work: impl FnOnce(Local) -> Result<Outcome> + Send + 'static) -> bool {
        if self.pending.is_some() {
            self.notice("Aguarde a operação em andamento.", false);
            return false;
        }
        let Some(local) = self.local.clone() else {
            self.notice("A configuração local do Rizoma está indisponível.", true);
            return false;
        };
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(work(local));
            ctx.request_repaint();
        });
        self.pending = Some(receiver);
        true
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        let Some(receiver) = &self.pending else {
            return;
        };
        let answer = match receiver.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("A operação local foi interrompida.".into()),
        };
        self.pending = None;
        match answer {
            Ok(Outcome::Status(vault, version, selected)) => {
                self.vault_ready = vault;
                self.engine_version = version;
                if let Some(selected) = selected {
                    self.take_note(selected);
                }
            }
            Ok(Outcome::Search(hits)) => {
                self.hits = Some(hits);
                self.hits_at = now;
                self.selected = None;
                self.notice("", false);
            }
            Ok(Outcome::Read(note)) => {
                if self.t3.clip {
                    self.t3.clip = false;
                    self.take_note(note);
                } else {
                    self.selected = Some(note);
                    self.notice("", false);
                }
            }
            Ok(Outcome::Saved(text)) => {
                self.saving = false;
                self.draft = None;
                self.notice(text, false);
            }
            Ok(Outcome::ProjectCreated(project)) => {
                self.saving = false;
                self.new_project = None;
                self.projects = self.local.as_ref().map(Local::projects).unwrap_or_default();
                self.apply_project_titles();
                self.project = project.id.clone();
                self.hits = None;
                self.selected = None;
                self.notice(
                    format!(
                        "Projeto {} criado. A ficha está em AI Memory / local/{}/notes/projeto.md.",
                        project.title, project.id
                    ),
                    false,
                );
                if self.page == Page::Memory {
                    self.read(
                        ctx,
                        Source::Memory(project.id),
                        Hit {
                            title: project.title,
                            path: "notes/projeto.md".into(),
                            kind: String::new(),
                            start: None,
                            end: None,
                            text: String::new(),
                        },
                    );
                }
            }
            Err(error) => {
                self.saving = false;
                self.notice(error.to_string(), true);
            }
        }
    }

    fn notice(&mut self, text: impl Into<String>, failed: bool) {
        self.feedback = text.into();
        self.failed = failed;
        self.feedback_fresh = true;
    }

    /// Leva uma nota do Acervo ou do AI Memory para o compositor do Início.
    fn take_note(&mut self, selected: Selected) {
        if let Source::Memory(project) = &selected.source {
            self.project = project.clone();
        }
        self.push_context(Context {
            title: selected.note.title.clone(),
            source: selected.source.link(&selected.note),
            text: selected.note.text.clone(),
        });
        self.page = Page::Home;
        self.notice(format!("“{}” está no compositor do Início como contexto.", selected.note.title), false);
    }

    /// Busca nas duas memórias de uma vez: o texto das notas do Obsidian e o projeto escolhido do AI Memory.
    /// Se uma das duas falhar, a outra ainda responde.
    fn search(&mut self, ctx: &egui::Context, query: String) {
        self.search_scoped(ctx, query, self.mem_scope);
    }

    /// Busca no Obsidian, no AI Memory ou nos dois, sem mudar o filtro da página Memória.
    fn search_scoped(&mut self, ctx: &egui::Context, query: String, scope: u8) {
        if query.trim().is_empty() {
            return;
        }
        let (scope, project) = (scope, self.project.clone());
        self.start(ctx, move |local| {
            let mut hits = Vec::new();
            let mut errors = Vec::new();
            if scope != 2 {
                match local.vault_search(&query) {
                    Ok(list) => hits.extend(list.into_iter().map(|h| (Source::Vault, h))),
                    Err(error) => errors.push(format!("Obsidian: {error}")),
                }
            }
            if scope != 1 {
                match local.memory_search(&project, &query) {
                    Ok(list) => hits.extend(list.into_iter().map(|h| (Source::Memory(project.clone()), h))),
                    Err(error) => errors.push(format!("AI Memory: {error}")),
                }
            }
            if hits.is_empty() && !errors.is_empty() {
                return Err(errors.join(" · ").into());
            }
            Ok(Outcome::Search(merge_hits(hits)))
        });
    }

    fn read(&mut self, ctx: &egui::Context, source: Source, hit: Hit) {
        self.start(ctx, move |local| {
            let mut note = match &source {
                Source::Vault => local.vault_read(&hit.path, hit.start.unwrap_or(1))?,
                Source::Memory(project) => local.memory_read(project, &hit.path)?,
            };
            if note.title.is_empty() {
                note.title = hit.title;
            }
            Ok(Outcome::Read(Selected { source, note }))
        });
    }

    fn read_vault_path(&mut self, ctx: &egui::Context, path: String) {
        let title = path.rsplit('/').next().unwrap_or(&path).trim_end_matches(".md").to_owned();
        self.read(
            ctx,
            Source::Vault,
            Hit { title, path, kind: String::new(), start: None, end: None, text: String::new() },
        );
    }

    /// Barra de cima no ritmo do t3code (`--workspace-topbar-height`, controles de 28 px): marca pequena à esquerda,
    /// abas num grupo segmentado neutro no centro. Sem pílulas em menta nem anel pulsando.
    fn header(&mut self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        let painter = ui.painter();
        painter.text(pos2(rect.left() + 24.0, rect.center().y - 1.0), Align2::LEFT_CENTER, "rizoma", font(20.0, "space"), c_ink());
        let word_width = painter.layout_no_wrap("rizoma".into(), font(20.0, "space"), c_ink()).size().x;
        // O ponto menta é a assinatura da marca: fica, parado e pequeno.
        painter.circle_filled(pos2(rect.left() + 28.0 + word_width, rect.center().y + 5.0), 3.0, MINT);
        let wide = rect.width() >= 1040.0;
        let text_font = font(13.0, "dm-bold");
        let widths: Vec<f32> = NAV.iter().map(|(_, label)| painter.layout_no_wrap((*label).to_owned(), text_font.clone(), c_ink()).size().x + if wide { 28.0 } else { 20.0 }).collect();
        let gap = 2.0;
        let total: f32 = widths.iter().sum::<f32>() + gap * (NAV.len() as f32 - 1.0);
        let mut x = (rect.center().x - total / 2.0).max(rect.left() + 48.0 + word_width);
        let group = Rect::from_min_size(pos2(x - 3.0, rect.center().y - 16.0), vec2(total + 6.0, 32.0));
        ui.painter().rect_filled(group, CONTROL_RADIUS + 1, mix(c_paper(), c_ink(), 0.05));
        let mut clicked = None;
        for (index, (page, label)) in NAV.into_iter().enumerate() {
            let pill = Rect::from_min_size(pos2(x, rect.center().y - 13.0), vec2(widths[index], 26.0));
            x += widths[index] + gap;
            let response = ui.interact(pill, ui.id().with(("nav", index)), Sense::click());
            let on = motion::toggle(ui.ctx(), ui.id().with(("nav-on", index)), nav_page(self.page) == page, 0.22);
            let hover = motion::toggle(ui.ctx(), ui.id().with(("nav-hover", index)), response.hovered() && nav_page(self.page) != page, 0.14);
            ui.painter().rect_filled(pill, CONTROL_RADIUS - 2, c_card().gamma_multiply(on.max(hover * 0.5)));
            if on > 0.01 {
                ui.painter().rect_stroke(pill, CONTROL_RADIUS - 2, Stroke::new(1.0_f32, c_line().gamma_multiply(on)), StrokeKind::Inside);
            }
            ui.painter().text(pill.center(), Align2::CENTER_CENTER, label, text_font.clone(), mix(c_muted(), c_ink(), on.max(hover)));
            if response.clicked() {
                clicked = Some(page);
            }
        }
        let gear = Rect::from_center_size(pos2(rect.right() - 40.0, rect.center().y), Vec2::splat(36.0));
        let gear_response = ui.interact(gear, ui.id().with("ajustes"), Sense::click()).on_hover_text("Configurações (Ctrl+,)");
        let on = self.page == Page::Settings;
        ui.painter().rect_filled(gear, 18, if on { MINT } else if gear_response.hovered() { c_bright() } else { c_paper() });
        ui.painter().rect_stroke(gear, 18, Stroke::new(1.0_f32, if on { MINT } else { c_line() }), StrokeKind::Inside);
        icon(ui.painter(), gear.shrink(8.0), Icon::Gear, if on { DEEP } else { c_ink() });
        if gear_response.clicked() {
            clicked = Some(Page::Settings);
        }
        self.nav_pos = NAV.iter().position(|(page, _)| *page == nav_page(self.page)).unwrap_or(0) as f32;
        if let Some(page) = clicked {
            self.page = page;
        }
    }

    fn project_picker(&mut self, ui: &mut Ui) {
        let selected = self
            .projects
            .iter()
            .find(|p| p.id == self.project)
            .map(|p| p.title.as_str())
            .unwrap_or(&self.project)
            .to_owned();
        egui::ComboBox::from_id_salt("project-list").selected_text(selected).width(225.0).show_ui(ui, |ui| {
            for entry in &self.projects {
                let label = format!("{} · {}", entry.title, entry.origins.join(" / "));
                ui.selectable_value(&mut self.project, entry.id.clone(), label);
            }
        });
    }

    fn preview(&mut self, ui: &mut Ui, selected: Selected) {
        card(ui, |ui| {
            ui.label(bold(&selected.note.title, 20.0, c_ink()));
            ui.label(RichText::new(selected.source.link(&selected.note)).size(13.0).color(c_muted()));
            ui.separator();
            egui::ScrollArea::vertical().id_salt(("preview", &selected.note.path)).max_height(385.0).show(ui, |ui| {
                ui.label(RichText::new(&selected.note.text).size(15.0));
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if primary(ui, "Levar para o Início  ↗").clicked() {
                self.take_note(selected.clone());
            }
            match selected.source {
                Source::Vault => {
                    if secondary(ui, "Abrir no Obsidian").clicked() {
                        // `open_note` confere o caminho no cofre (Drive): fora da thread da janela.
                        match self.local.clone() {
                            Some(local) => {
                                let path = selected.note.path.clone();
                                self.background(ui.ctx(), move || local.open_note(&path).map_err(|e| e.to_string()), |d, result| {
                                    if let Err(error) = result {
                                        d.notice(error, true);
                                    }
                                });
                            }
                            None => self.notice("Rizoma indisponível.", true),
                        }
                    }
                }
                Source::Memory(_) => {
                    if secondary(ui, "Criar rascunho no vault").clicked() {
                        self.draft = Some(Draft {
                            memory: false,
                            memory_project: None,
                            title: selected.note.title.clone(),
                            body: selected.note.text.clone(),
                            source: selected.source.link(&selected.note),
                        });
                    }
                }
            }
        });
    }

    fn graph_page(&mut self, ui: &mut Ui) {
        masthead(ui, "Bots e", "automações", "Clique numa ferramenta ou num modelo: conta, uso e os bots ligados a ele.", 2);
        content(ui, |ui| {
            self.bots_sections(ui);
            ui.horizontal_wrapped(|ui| live_badge(ui, self));
            ui.add_space(8.0);
            self.ecosystem_view(ui);
        });
    }

    fn ecosystem_view(&mut self, ui: &mut Ui) {
        let Some(eco) = self.eco.clone() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Lendo ferramentas, modelos e bots…");
            });
            return;
        };
        if let Some(warning) = &eco.warning {
            ui.label(RichText::new(warning).size(13.0).color(c_muted()));
        }
        let width = ui.available_width();
        let side = if self.eco_pick.is_some() { (width * 0.36).clamp(340.0, 470.0) } else { 0.0 };
        let mut picked = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(width - side - if side > 0.0 { 14.0 } else { 0.0 });
                if !eco.harnesses.is_empty() {
                    picked = ecosystem::show(ui, &eco, &self.logos, self.eco_at, self.eco_pick.as_ref());
                }
            });
            if side > 0.0 {
                ui.vertical(|ui| {
                    ui.set_width(side);
                    self.pick_panel(ui, &eco);
                });
            }
        });
        if let Some(pick) = picked {
            self.eco_pick = if self.eco_pick.as_ref() == Some(&pick) { None } else { Some(pick) };
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Fontes, lidas ao vivo e só para leitura: bots, rotinas e uso do openbot.db · modelo dos CLIs do arquivo de configuração de cada um · plano e uso do Claude e do Codex dos arquivos que eles mesmos guardam · “padrão da conta” = sem modelo fixado no arquivo.",
            )
            .size(12.5)
            .color(c_muted()),
        );
    }

    fn project_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.new_project.take() else {
            return;
        };
        let choices: Vec<String> =
            std::iter::once("Obsidian".to_owned()).chain(self.harnesses.iter().map(|h| h.label.clone())).collect();
        let mut open = true;
        let mut submit = false;
        egui::Window::new("Novo projeto")
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(580.0)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label("Nome");
                let named = ui
                    .add(egui::TextEdit::singleline(&mut draft.title).hint_text("Ex.: Sabor na Brasa").desired_width(f32::INFINITY))
                    .changed();
                if named && !draft.id_touched {
                    draft.id = slugify(&draft.title);
                }
                ui.label("Identificador no AI Memory");
                if ui.add(egui::TextEdit::singleline(&mut draft.id).desired_width(f32::INFINITY)).changed() {
                    draft.id_touched = true;
                }
                ui.label(
                    RichText::new(format!(
                        "As memórias ficam em local/{}. Letras, números, hífen ou sublinhado.",
                        if draft.id.is_empty() { "…" } else { &draft.id }
                    ))
                    .size(12.5)
                    .color(c_muted()),
                );
                ui.add_space(4.0);
                ui.label("Onde o trabalho acontece");
                ui.horizontal_wrapped(|ui| {
                    for choice in &choices {
                        let on = draft.origins.contains(choice);
                        if chip(ui, choice, on).clicked() {
                            if on {
                                draft.origins.retain(|o| o != choice);
                            } else {
                                draft.origins.push(choice.clone());
                            }
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label("Descrição (opcional)");
                ui.add(
                    egui::TextEdit::multiline(&mut draft.description)
                        .hint_text("De onde vem o projeto e o que ele cobre.")
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                let ready = !self.saving && !draft.title.trim().is_empty() && !draft.id.trim().is_empty();
                ui.horizontal(|ui| {
                    submit = ui.add_enabled_ui(ready, |ui| primary(ui, "Criar projeto")).inner.clicked();
                    if self.saving {
                        ui.spinner();
                    }
                });
            });
        if submit {
            let (title, id, origins, description) =
                (draft.title.trim().to_owned(), draft.id.trim().to_owned(), draft.origins.clone(), draft.description.clone());
            if self.start(ctx, move |local| Ok(Outcome::ProjectCreated(local.create_project(&title, &id, &origins, &description)?))) {
                self.saving = true;
            }
        }
        if open {
            self.new_project = Some(draft);
        }
    }

    fn write_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let mut open = true;
        let mut submit = false;
        egui::Window::new(if draft.memory { "Guardar no AI Memory" } else { "Nova nota no Rizoma" })
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(550.0)
            .collapsible(false)
            .show(ctx, |ui| {
                if draft.memory {
                    ui.horizontal(|ui| {
                        ui.label("Projeto");
                        if let Some(project) = &draft.memory_project {
                            ui.strong(project);
                        } else {
                            self.project_picker(ui);
                            ui.text_edit_singleline(&mut self.project);
                        }
                    });
                }
                ui.label("Título");
                ui.add(egui::TextEdit::singleline(&mut draft.title).desired_width(f32::INFINITY));
                ui.label("Conteúdo em Markdown");
                ui.add(egui::TextEdit::multiline(&mut draft.body).desired_rows(9).desired_width(f32::INFINITY));
                ui.label("Origem");
                ui.add(egui::TextEdit::singleline(&mut draft.source).desired_width(f32::INFINITY));
                let label = if draft.memory { "Guardar memória" } else { "Salvar rascunho" };
                submit = ui
                    .add_enabled_ui(!self.saving && !draft.title.trim().is_empty() && !draft.body.trim().is_empty(), |ui| {
                        primary(ui, label).clicked()
                    })
                    .inner;
            });
        if submit {
            let project = draft.memory_project.clone().unwrap_or_else(|| self.project.clone());
            let memory = draft.memory;
            let title = draft.title.clone();
            let mut body = draft.body.clone();
            let source = draft.source.clone();
            if self.start(ctx, move |local| {
                let path = if memory {
                    if !source.trim().is_empty() {
                        body.push_str(&format!("\n\nOrigem: {source}"));
                    }
                    local.memory_write(&project, &title, &body, "fact")?
                } else {
                    local.capture(&title, &body, &source)?
                };
                Ok(Outcome::Saved(format!(
                    "Salvo em {}",
                    if memory { format!("AI Memory / {project} / {path}") } else { path }
                )))
            }) {
                self.saving = true;
            }
        }
        if open {
            self.draft = Some(draft);
        }
    }

    /// Selo de confirmação: o círculo cresce passando um pouco do tamanho e o visto se desenha.
    fn sent_badge(&mut self, ui: &mut Ui) {
        let Some(at) = self.sent_at else {
            return;
        };
        let m = motion::get(ui.ctx());
        if m.now - at > 6.0 {
            self.sent_at = None;
            return;
        }
        let (grow, draw, text) = if m.on {
            (
                ease_out_back(progress(m.now, at, 0.5)),
                ease_out_cubic(progress(m.now, at + 0.18, 0.35)),
                ease_out_cubic(progress(m.now, at + 0.25, 0.4)),
            )
        } else {
            (1.0, 1.0, 1.0)
        };
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
        let center = rect.center();
        let painter = ui.painter();
        painter.circle_filled(center, 13.0 * grow, MINT);
        let points = [vec2(-5.5, 0.5), vec2(-1.5, 4.5), vec2(6.0, -4.0)].map(|p| center + p);
        let first = (draw * 2.0).min(1.0);
        let second = (draw * 2.0 - 1.0).max(0.0);
        let stroke = Stroke::new(2.6_f32, c_ink());
        if first > 0.0 {
            painter.line_segment([points[0], points[0] + (points[1] - points[0]) * first], stroke);
        }
        if second > 0.0 {
            painter.line_segment([points[1], points[1] + (points[2] - points[1]) * second], stroke);
        }
        ui.scope(|ui| {
            ui.multiply_opacity(text);
            ui.label(bold("Enviado", 14.0, c_ink()));
        });
    }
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
        ("openbot.db", "OpenBot"),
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
        if self.threads_dirty_at.is_some() {
            self.save_threads();
        }
        // A gravação já saiu desta thread; espera a última versão antes do processo acabar.
        crate::threads::flush_saves();
    }
}

impl Desktop {
    fn frame(&mut self, ctx: &egui::Context) {
        use crate::vigia::stage;
        let now = ctx.input(|input| input.time);
        let focused = ctx.input(|input| input.focused);
        self.apply_theme(ctx);
        self.poll_avisos(ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
            self.page = Page::Settings;
        }
        self.report_thread_save_error();
        if self.page != self.shown_page {
            self.nav_from = self.nav_pos;
            self.page_at = now;
            self.shown_page = self.page;
        }
        if self.feedback_fresh {
            self.feedback_at = now;
            self.feedback_fresh = false;
        }
        // Animações de transição continuam em todos os painéis. O efeito decorativo contínuo
        // só roda no Início sem conversa, para não renderizar a aplicação inteira em repouso.
        let ambient = self.motion_on && focused && self.page == Page::Home && self.current.is_none();
        if ambient {
            self.phase += (now - self.last_frame).clamp(0.0, 0.1) as f32;
        }
        self.last_frame = now;
        motion::store(
            ctx,
            Motion {
                on: self.motion_on,
                ambient,
                now,
                enter: if self.motion_on { ease_out_cubic(progress(now, self.page_at, 0.42)) } else { 1.0 },
                phase: self.phase,
            },
        );
        if self.motion_on {
            let latest = [self.page_at, self.feedback_at, self.hits_at, self.sent_at.unwrap_or(0.0), self.live_at]
                .into_iter()
                .fold(0.0, f64::max);
            if now - latest < 1.6 {
                ctx.request_repaint();
            } else if ambient {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
        // Sem foco e sem animação, ainda acorda a cada 5 s para os relógios e as sessões.
        ctx.request_repaint_after(Duration::from_secs(5));
        stage("poll");
        self.poll(ctx);
        stage("poll_live");
        self.poll_live(ctx, now);
        stage("poll_runs");
        self.poll_runs(ctx, now);
        stage("poll_agentic");
        self.poll_agentic(ctx, now);
        stage("poll_extras");
        self.poll_extras(ctx, now);
        stage("poll_cerebro");
        self.poll_cerebro(ctx, now);
        stage("poll_oficina");
        self.poll_oficina(ctx, now);
        self.poll_project_titles(ctx);
        stage("poll_agenda");
        self.poll_agenda(ctx);
        stage("poll_changes");
        self.poll_changes();
        #[cfg(feature = "preview")]
        if self.fontes.is_some()
            && let Some((text, cwd)) = self.preview_send.take()
        {
            self.cwd = cwd;
            self.composer = text;
            self.target = Some(Target::Cli { label: "Claude Code".into() });
            self.send(ctx);
        }
        #[cfg(feature = "preview")]
        if let Some(fontes) = self.fontes.clone()
            && self.map_pick.is_none()
            && let Ok(name) = std::env::var("RIZOMA_PREVIEW_BOT")
            && let Some(bot) = fontes.bots.iter().find(|b| b.name == name)
        {
            // SAFETY: lida e apagada uma vez, na thread da interface.
            unsafe { std::env::remove_var("RIZOMA_PREVIEW_BOT") };
            self.map_pick = Some(bot.id.clone());
            self.bot_cfg = Some(mapa::BotCfg { id: bot.id.clone(), model: bot.model.clone(), effort: bot.effort.clone() });
        }
        #[cfg(feature = "preview")]
        if let Some(fontes) = self.fontes.clone()
            && self.editor.is_none()
            && let Ok(name) = std::env::var("RIZOMA_PREVIEW_EDIT")
            && let Some(routine) = fontes.routines.iter().find(|r| r.name.contains(&name))
        {
            // SAFETY: lida e apagada uma vez, na thread da interface. A captura só abre o formulário; nada é enviado.
            unsafe { std::env::remove_var("RIZOMA_PREVIEW_EDIT") };
            self.open_editor(&fontes, routine);
        }
        stage("cabecalho");
        egui::TopBottomPanel::top("header").show_separator_line(false).frame(Frame::new().fill(c_paper())).show(ctx, |ui| self.header(ui));
        stage("rodape");
        // Barra de estado discreta (o t3code não tem faixa escura embaixo): 11,5 px, cinza, borda fina em cima.
        egui::TopBottomPanel::bottom("footer")
            .frame(Frame::new().fill(c_paper()).inner_margin(Margin::symmetric(16, 4)))
            .show(ctx, |ui| self.footer(ui));
        stage("pagina");
        egui::CentralPanel::default().frame(Frame::new().fill(c_paper())).show(ctx, |ui| {
            let scroll = egui::ScrollArea::vertical().id_salt(self.page as u8).auto_shrink([false, false]);
            #[cfg(feature = "preview")]
            let scroll = match std::env::var("RIZOMA_PREVIEW_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
                Some(offset) => scroll.vertical_scroll_offset(offset),
                None => scroll,
            };
            if self.page == Page::Home {
                // O Início ocupa a tela inteira, com painéis próprios, sem a rolagem da página.
                stage("inicio");
                self.home(ui);
                return;
            }
            scroll.show(ui, |ui| match self.page {
                Page::Home => {}
                Page::Graph => { stage("grafo"); self.graph_page(ui) }
                Page::Memory => { stage("memoria"); self.memoria_page(ui) }
                Page::Auto => { stage("automacoes"); self.automations(ui) }
                Page::Apps => { stage("apps"); self.apps(ui) }
                Page::Settings => { stage("configuracoes"); self.settings_page(ui) }
            });
        });
        stage("dialogos");
        self.write_dialog(ctx);
        self.project_dialog(ctx);
        self.esteira_dialogs(ctx);
        #[cfg(feature = "preview")]
        if let Some((path, requested)) = &mut self.screenshot {
            if let Some(screen) = ctx.input(|input| {
                input.events.iter().find_map(|event| {
                    if let egui::Event::Screenshot { image, .. } = event { Some(image.clone()) } else { None }
                })
            }) {
                image::save_buffer(path, screen.as_raw(), screen.width() as u32, screen.height() as u32, image::ColorType::Rgba8)
                    .expect("save inspection preview");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if !*requested {
                let wait: f64 = std::env::var("RIZOMA_PREVIEW_WAIT").ok().and_then(|value| value.parse().ok()).unwrap_or(1.8);
                let ready = self.pending.is_none()
                    && self.fontes.is_some()
                    && self.fontes_rx.is_none()
                    && self.runs.is_empty()
                    && self.preview_send.is_none()
                    && self.ag.pending_open.is_none()
                    && self.ag.idle()
                    && (self.page != Page::Memory || self.acervo.is_some());
                if ready && now >= wait {
                    *requested = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                } else {
                    ctx.request_repaint();
                }
            }
        }
    }
}

impl Desktop {
    /// Rodapé: à direita ficam versão e hora (largura fixa); o que sobra à esquerda é do Vault, do aviso de queda e
    /// do retorno da última ação, sempre elidido com reticências, nunca por cima da direita.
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

    fn footer(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = self
                    .engine_version
                    .as_ref()
                    .map(|version| format!("AI Memory {version}  ·  local"))
                    .unwrap_or_else(|| "AI Memory · local".into());
                let text = format!("Rizoma v{}  ·  {text}", env!("CARGO_PKG_VERSION"));
                ui.label(RichText::new(text).size(11.5).color(c_muted()));
                if let Some(fontes) = &self.fontes {
                    ui.label(RichText::new(format!("ao vivo · {}", fontes.read_at)).size(11.5).color(c_muted()));
                }
                ui.add_space(8.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3.0, if self.vault_ready { TEAL } else { c_line() });
                    ui.add(egui::Label::new(RichText::new(if self.vault_ready { "Vault conectado" } else { "Vault a verificar" }).size(11.5).color(c_muted())).truncate());
                    let mut dismiss = false;
                    if let Some((text, log)) = &self.incident {
                        // Botões primeiro (largura certa), depois a frase ocupa só o que sobrou.
                        let open = ui.add(egui::Button::new(RichText::new("Abrir log").size(12.0).color(c_ink())).small().fill(Color32::TRANSPARENT).stroke(egui::Stroke::new(1.0_f32, c_line())));
                        if open.on_hover_text(log.display().to_string()).clicked() {
                            let log = log.clone();
                            std::thread::spawn(move || {
                                let _ = std::process::Command::new("explorer.exe").arg(&log).spawn();
                            });
                        }
                        dismiss = ui.add(egui::Button::new(RichText::new("Dispensar").size(12.0).color(c_ink())).small().fill(Color32::TRANSPARENT).stroke(egui::Stroke::new(1.0_f32, c_line()))).clicked();
                        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(CORAL)).truncate());
                    } else if self.pending.is_some() {
                        ui.spinner();
                    } else if !self.feedback.is_empty() {
                        let m = motion::get(ui.ctx());
                        let shown = if m.on { ease_out_cubic(progress(m.now, self.feedback_at, 0.4)) } else { 1.0 };
                        ui.add_space(12.0 * (1.0 - shown));
                        let color = if self.failed { CORAL } else { c_muted() };
                        ui.add(egui::Label::new(RichText::new(&self.feedback).size(12.0).color(color.gamma_multiply(shown))).truncate());
                    }
                    if dismiss {
                        self.incident = None;
                    }
                });
            });
        });
    }
}

/// Dá nome de botão a um controle desenhado à mão: leitores de tela e os testes de clique (`egui_kittest`) o acham
/// pelo rótulo.
fn labeled(response: egui::Response, label: &str) -> egui::Response {
    let enabled = response.sense.senses_click();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    response
}

fn font(size: f32, name: &str) -> FontId {
    FontId::new(size, FontFamily::Name(name.into()))
}

/// Título de seção. As chamadas antigas pedem 18–30 px em Space Grotesk; no ritmo do t3code (títulos de 14–18 px,
/// peso médio) a escala é comprimida aqui, num lugar só: 18 → 16 px, 25 → 17 px, 30 → 17,6 px; até 15 px fica igual.
pub(super) fn display_size(size: f32) -> f32 {
    size.min(14.0 + size * 0.12)
}

fn display(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font(display_size(size), "dm-bold")).color(color)
}

fn bold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font(size, "dm-bold")).color(color)
}

/// Selo “ao vivo”: pisca quando um arquivo vigiado acabou de mudar.
fn live_badge(ui: &mut Ui, app: &Desktop) {
    let m = motion::get(ui.ctx());
    let fresh = (m.now - app.live_at) < 4.0 && !app.live_note.is_empty();
    let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    let glow = if fresh { 0.5 + 0.5 * ((m.now * 6.0) as f32).sin() } else { 0.0 };
    ui.painter().circle_filled(dot.center(), 4.5 + glow * 1.5, if app.fontes.is_some() { TEAL } else { c_line() });
    let text = match (&app.fontes, fresh) {
        (Some(_), true) => format!("ao vivo · {}", app.live_note),
        (Some(fontes), false) => format!("ao vivo · lido às {}", fontes.read_at.rsplit(' ').next().unwrap_or("")),
        (None, _) => "lendo as fontes…".into(),
    };
    ui.label(RichText::new(text).size(13.0).color(if fresh { TEAL } else { c_muted() }));
    if fresh {
        ui.ctx().request_repaint();
    }
}

/// Botão do egui com hover que muda de cor aos poucos. A cor usa o hover do quadro anterior.
fn animated_button(ui: &mut Ui, text: RichText, fill: (Color32, Color32), stroke: Option<(Color32, Color32)>, radius: u8) -> egui::Response {
    let id = ui.next_auto_id().with("animated-button");
    let ctx = ui.ctx().clone();
    let hover = motion::toggle(&ctx, id, motion::hovered_before(&ctx, id), 0.15);
    let stroke = stroke.map(|(rest, hovered)| Stroke::new(1.0_f32, mix(rest, hovered, hover))).unwrap_or(Stroke::NONE);
    let response = ui.add(egui::Button::new(text).fill(mix(fill.0, fill.1, hover)).stroke(stroke).corner_radius(radius));
    motion::remember_hover(&ctx, id, response.hovered());
    response
}

/// Raio dos controles (`--control-radius` do t3code: 0.5rem).
pub(super) const CONTROL_RADIUS: u8 = 8;
/// Borda de um controle sob o mouse: a linha neutra escurece um pouco, sem trocar de cor.
fn hover_line(hover: f32) -> Color32 {
    mix(c_line(), mix(c_line(), c_ink(), 0.35), hover)
}

/// Botão principal: a única superfície com a cor de destaque cheia (como `variant="default"` do t3code).
fn primary(ui: &mut Ui, label: impl Into<String>) -> egui::Response {
    // Texto que se lê sobre a menta nos dois temas (no escuro a tinta é clara e sumia na menta).
    animated_button(ui, bold(label, 13.5, crate::tema::texto_legivel(c_ink(), MINT)), (MINT, MINT_LIGHT), None, CONTROL_RADIUS)
}

/// Botão contornado neutro (`variant="outline"`).
fn secondary(ui: &mut Ui, label: impl Into<String>) -> egui::Response {
    animated_button(ui, bold(label, 13.0, c_ink()), (c_card(), c_bright()), Some((c_line(), mix(c_line(), c_ink(), 0.35))), CONTROL_RADIUS)
}

/// Botão pequeno no mesmo desenho do `secondary` (fundo de cartão, borda fina, cantos redondos), com 28 px de altura.
/// Substitui o `small_button` do egui, que saía chapado, cinza e com 17 px, diferente dos demais botões da linha.
pub(super) fn small_btn(ui: &mut Ui, label: impl Into<String>) -> egui::Response {
    // Sem `ui.scope`: dentro de uma linha que quebra, o escopo encolheria o botão para a largura que sobrou.
    let id = ui.next_auto_id().with("botao-pequeno");
    let ctx = ui.ctx().clone();
    let hover = motion::toggle(&ctx, id, motion::hovered_before(&ctx, id), 0.15);
    let response = ui.add(
        egui::Button::new(bold(label, 12.5, c_ink()))
            .fill(mix(c_card(), c_bright(), hover))
            .stroke(Stroke::new(1.0_f32, hover_line(hover)))
            .corner_radius(CONTROL_RADIUS - 2)
            .min_size(vec2(0.0, SMALL_BUTTON_HEIGHT)),
    );
    motion::remember_hover(&ctx, id, response.hovered());
    response
}

/// Altura dos botões pequenos.
pub(super) const SMALL_BUTTON_HEIGHT: f32 = 28.0;

/// Opção: a seleção acende em menta e o hover clareia, os dois com transição.
/// Trilho único de esforço, no estilo do seletor do Claude: o trecho escolhido inverte a cor.
/// Devolve o id clicado. `""` é o padrão do CLI.
pub(super) fn effort_track(ui: &mut Ui, current: &str, efforts: &[String]) -> Option<String> {
    let mut options = vec![("".to_owned(), "Padrão".to_owned())];
    for effort in efforts {
        options.push((effort.clone(), crate::t3::models::effort_label(effort)));
    }
    let font_id = font(12.5, "dm-bold");
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, label)| ui.painter().layout_no_wrap(label.clone(), font_id.clone(), c_ink()).size().x + 20.0)
        .collect();
    let height = 28.0;
    let total = widths.iter().copied().sum::<f32>().max(40.0);
    let (rect, response) = ui.allocate_exact_size(vec2(total, height), Sense::click());
    let r = CONTROL_RADIUS;
    ui.painter().rect_filled(rect, r, c_bright());
    ui.painter().rect_stroke(rect, r, Stroke::new(1.0_f32, c_line()), StrokeKind::Inside);
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let mut x = rect.left();
    let mut chosen = None;
    for (index, ((id, label), width)) in options.iter().zip(widths).enumerate() {
        let piece = Rect::from_min_size(pos2(x, rect.top()), vec2(width, height));
        let on = current == id;
        if on {
            let radius = if options.len() == 1 {
                egui::CornerRadius::same(r)
            } else if index == 0 {
                egui::CornerRadius { nw: r, ne: 0, sw: r, se: 0 }
            } else if index + 1 == options.len() {
                egui::CornerRadius { nw: 0, ne: r, sw: 0, se: r }
            } else {
                egui::CornerRadius::ZERO
            };
            // No escuro o azul-marinho sumia no fundo quase preto: o escolhido ganha o neutro claro do t3code.
            ui.painter().rect_filled(piece, radius, if crate::tema::escuro() { mix(c_bright(), c_ink(), 0.16) } else { NAVY });
        }
        ui.painter().text(piece.center(), Align2::CENTER_CENTER, label, font_id.clone(), if on { PAPER } else { c_ink() });
        if response.clicked() && pointer.is_some_and(|p| piece.contains(p)) {
            chosen = Some(id.clone());
        }
        x += width;
    }
    chosen
}

/// Uma linha sobre o custo de tokens de cada esforço.
pub(super) fn effort_hint(id: &str) -> &'static str {
    match id {
        "" => "O CLI escolhe. Serve para o dia a dia.",
        "minimal" | "low" => "Respostas curtas. Gasta menos tokens.",
        "medium" => "Equilíbrio entre a resposta e o custo.",
        "high" => "Mais raciocínio. Gasta mais.",
        "xhigh" => "Problema difícil. Gasta bem mais.",
        "max" => "Teto do modelo. É o que mais gasta.",
        _ => "Nível deste CLI.",
    }
}

fn chip(ui: &mut Ui, label: &str, selected: bool) -> egui::Response {
    let id = ui.next_auto_id().with("chip");
    let ctx = ui.ctx().clone();
    let on = motion::toggle(&ctx, id.with("selected"), selected, 0.24);
    let hover = motion::toggle(&ctx, id, motion::hovered_before(&ctx, id), 0.14);
    // Como o `toggle` do t3code: o selecionado ganha fundo neutro e borda tinta, sem cor de destaque.
    let rest = mix(c_card(), c_bright(), hover);
    let response = ui.add(
        egui::Button::new(bold(label, 12.5, mix(c_muted(), c_ink(), on.max(hover))))
            .fill(mix(rest, mix(c_card(), c_ink(), 0.07), on))
            .stroke(Stroke::new(1.0_f32, mix(hover_line(hover), mix(c_line(), c_ink(), 0.55), on)))
            .corner_radius(CONTROL_RADIUS - 2)
            .min_size(vec2(0.0, 26.0)),
    );
    motion::remember_hover(&ctx, id, response.hovered());
    response
}

/// Selo pequeno colorido: estado de rotina, de execução ou de plano.
fn tag(ui: &mut Ui, text: &str, fill: Color32, color: Color32) {
    // `badge` do t3code: 11 px, 4 px de raio, baixo.
    // As cores de selo são pensadas para o claro (texto `DEEP` sobre menta translúcida); no escuro o texto troca
    // para a cor que se lê sobre o fundo que de fato aparece.
    let (fill, color) = crate::tema::selo(fill, color, c_card());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font(11.0, "dm-bold"), color);
    let (rect, _) = ui.allocate_exact_size(galley.size() + vec2(10.0, 3.0), Sense::hover());
    ui.painter().rect_filled(rect, 4, fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
}

/// Barra de uso de 0 a 100 %, com a cor subindo de menta para âmbar e coral.
fn usage_bar(ui: &mut Ui, pct: f64, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3, c_line().gamma_multiply(0.6));
    let fraction = (pct / 100.0).clamp(0.0, 1.0) as f32;
    let color = if pct >= 85.0 { CORAL } else if pct >= 60.0 { AMBER } else { TEAL };
    let m = motion::get(ui.ctx());
    let shown = if m.on { ease_out_cubic(progress(m.now, m.now - 10.0, 0.6)) } else { 1.0 };
    let filled = Rect::from_min_size(rect.min, vec2(rect.width() * fraction * shown, rect.height()));
    ui.painter().rect_filled(filled, 3, color);
}

fn content(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let enter = motion::get(ui.ctx()).enter;
    Frame::new().fill(c_paper()).inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.multiply_opacity(enter);
        ui.add_space(8.0 * (1.0 - enter));
        add(ui);
    });
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    card_with(ui, None, add);
}

/// Cartão que acompanha a altura do maior cartão do mesmo `group` (colunas lado a lado ficam em esquadro).
/// A altura vem do quadro anterior; se mudou, pede mais um quadro.
fn card_equal(ui: &mut Ui, group: &str, add: impl FnOnce(&mut Ui)) {
    card_with(ui, Some(group), add);
}

/// Memória por grupo: (passada, maior altura nesta passada, maior altura da passada anterior).
fn equal_height(ctx: &egui::Context, group: &str, natural: f32) -> f32 {
    let id = egui::Id::new(("card-igual", group));
    let pass = ctx.cumulative_pass_nr();
    let (mut at, mut now, mut before) = ctx.data(|d| d.get_temp::<(u64, f32, f32)>(id)).unwrap_or((pass, 0.0, 0.0));
    if at != pass {
        before = now;
        now = 0.0;
        at = pass;
    }
    now = now.max(natural);
    ctx.data_mut(|d| d.insert_temp(id, (at, now, before)));
    if (before - now).abs() > 0.5 && before > 0.0 {
        ctx.request_repaint();
    }
    before.max(natural)
}

fn card_with(ui: &mut Ui, group: Option<&str>, add: impl FnOnce(&mut Ui)) {
    let id = ui.next_auto_id().with("card");
    let ctx = ui.ctx().clone();
    let hover = motion::toggle(&ctx, id, motion::hovered_before(&ctx, id), 0.18);
    // Cartão do t3code: borda de 1 px, raio de 8 px, sem sombra; o hover só escurece a borda.
    let response = Frame::new()
        .fill(c_card())
        .stroke(Stroke::new(1.0_f32, hover_line(hover * 0.6)))
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            // Dentro de `ui.columns` o layout é justificado e o egui espaçaria as letras do texto quebrado.
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                let top = ui.cursor().top();
                add(ui);
                if let Some(group) = group {
                    let natural = (ui.cursor().top() - top - ui.spacing().item_spacing.y).max(0.0);
                    let best = equal_height(ui.ctx(), group, natural);
                    // O `add_space` também pede o espaçamento entre itens antes de si.
                    let extra = best - natural - ui.spacing().item_spacing.y;
                    if extra > 0.0 {
                        ui.add_space(extra);
                    }
                }
            });
        })
        .response;
    motion::remember_hover(&ctx, id, response.contains_pointer());
}

/// Cartão de largura fixa, para ficar lado a lado numa linha que quebra.
fn fixed_card(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) -> egui::Response {
    ui.scope(|ui| {
        ui.set_max_width(width);
        card(ui, add);
    })
    .response
}

/// Entrada em cascata de uma lista: cada item aparece 45 ms depois do anterior, vindo da esquerda.
fn reveal(ui: &mut Ui, index: usize, since: f64, add: impl FnOnce(&mut Ui)) {
    let m = motion::get(ui.ctx());
    let shown = if m.on { ease_out_cubic(progress(m.now, since + index.min(12) as f64 * 0.045, 0.35)) } else { 1.0 };
    ui.scope(|ui| {
        ui.multiply_opacity(shown);
        Frame::new()
            .outer_margin(Margin { left: (16.0 * (1.0 - shown)).round() as i8, ..Margin::ZERO })
            .show(ui, add);
    });
}

/// Título de uma linha do cabeçalho: "Bots e" + "automações" vira "Bots e automações"; nos demais, o complemento
/// vem depois, em cinza ("Uso  contas, bots e ferramentas").
pub(super) fn masthead_title(title: &str, accent: &str) -> (String, String) {
    if title.ends_with(" e") || title.ends_with(" de") {
        (format!("{title} {accent}"), String::new())
    } else {
        (title.to_owned(), accent.to_owned())
    }
}

/// Cabeçalho de página no desenho do t3code (`WorkspacePageHeader`): título de 17 px, complemento e subtítulo em
/// cinza, linha fina embaixo. Sem faixa escura, onda pontilhada nem pictograma (era o "herói" de 160 px).
fn masthead(ui: &mut Ui, title: &str, accent: &str, subtitle: &str, _icon: usize) {
    let width = ui.available_width();
    let (title, accent) = masthead_title(title, accent);
    let response = Frame::new().fill(c_paper()).inner_margin(Margin { left: 24, right: 24, top: 14, bottom: 10 }).show(ui, |ui| {
        ui.set_min_width((width - 48.0).max(0.0));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(bold(title, 17.0, c_ink()));
            if !accent.is_empty() {
                ui.label(RichText::new(accent).size(14.0).color(c_muted()));
            }
        });
        if !subtitle.is_empty() {
            ui.add_space(-2.0);
            ui.label(RichText::new(subtitle).size(12.5).color(c_muted()));
        }
    });
    let r = response.response.rect;
    ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0_f32, c_line()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aviso_ao_vivo_nomeia_o_arquivo_que_mudou() {
        assert_eq!(describe_path("C:/Users/x/.codex/config.toml"), "config do Codex");
        assert_eq!(describe_path("C:/Users/x/AppData/Roaming/OpenBot/openbot.db-wal"), "OpenBot");
        assert_eq!(describe_path("C:/Users/x/AppData/Local/hermes/config.yaml"), "config do Hermes");
        assert_eq!(describe_path("C:/x/outro.txt"), "outro.txt");
    }

    /// Bug da v0.0.3 em teste: dentro de `ui.columns` o texto quebrado dos cartões saía justificado, com letras espaçadas.
    #[test]
    fn texto_dos_cartoes_nao_fica_justificado() {
        let ctx = egui::Context::default();
        let mut checked = 0;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.columns(2, |columns| {
                    assert!(columns[0].layout().horizontal_justify(), "as colunas do egui são justificadas");
                    card(&mut columns[0], |ui| {
                        assert!(!ui.layout().horizontal_justify(), "dentro do cartão o texto não é justificado");
                        checked += 1;
                    });
                });
            });
        });
        assert_eq!(checked, 1);
    }

    /// Bug visto nas capturas: um cartão numa linha que quebra ocupava a linha toda e empurrava a página para
    /// fora da janela.
    #[test]
    fn cartoes_lado_a_lado_nao_estouram_a_largura() {
        let ctx = egui::Context::default();
        let mut widths = Vec::new();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui(vec2(900.0, 400.0), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for _ in 0..3 {
                            widths.push(
                                fixed_card(ui, 196.0, |ui| {
                                    ui.label("antigravity");
                                    ui.label("versão 1.5.9");
                                })
                                .rect
                                .size(),
                            );
                        }
                    });
                });
            });
        });
        assert_eq!(widths.len(), 3);
        assert!(widths.iter().all(|s| s.x <= 197.0), "largura {widths:?}");
        assert!(widths.iter().all(|s| s.y <= 120.0), "altura só do conteúdo {widths:?}");
    }

    /// Bug visto nas capturas: a seta “→” das esteiras virava um quadrado, porque a fonte não tem o caractere.
    /// Todo símbolo usado na interface precisa existir nas fontes do app.
    #[test]
    fn simbolos_da_interface_existem_nas_fontes() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let symbols = ARROW.chars().chain("↗↑−○…—–·“”•›×".chars()).filter(|c| !c.is_whitespace());
        let mut missing = Vec::new();
        for symbol in symbols {
            for family in [font(14.0, "dm-bold"), font(14.0, "dm"), FontId::proportional(14.0)] {
                if !ctx.fonts(|fonts| fonts.has_glyph(&family, symbol)) {
                    missing.push((symbol, family.family.to_string()));
                }
            }
        }
        assert!(missing.is_empty(), "sem glifo: {missing:?}");
    }

    /// A aba Passagens saiu na v0.0.3: o envio passou para o Início.
    #[test]
    fn navegacao_tem_automacoes_e_nao_tem_passagens() {
        let labels: Vec<_> = NAV.iter().map(|(_, label)| *label).collect();
        assert_eq!(labels, ["Início", "Memória", "Bots e automações", "Uso"]);
    }

    /// Defeito de layout visto nas capturas: `small_button` saía cinza, chapado e com 17 px, e dentro de uma linha que
    /// quebra o botão encolhia para a sobra da linha (letras empilhadas). Agora tem 28 px e a largura do texto.
    #[test]
    fn botoes_pequenos_tem_a_mesma_altura_e_nao_encolhem_na_linha_que_quebra() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut sizes = Vec::new();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui(vec2(280.0, 300.0), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for label in ["Ficha do projeto", "+ Memória", "+ Projeto", "+ Nota no Obsidian"] {
                            sizes.push(small_btn(ui, label).rect.size());
                        }
                    });
                });
            });
        });
        assert_eq!(sizes.len(), 4);
        assert!(sizes.iter().all(|s| (s.y - SMALL_BUTTON_HEIGHT).abs() < 1.0), "alturas {sizes:?}");
        assert!(sizes.iter().all(|s| s.x > 60.0 && s.x <= 280.0), "larguras {sizes:?}");
    }

    /// Defeito: cartões lado a lado ficavam de alturas diferentes (Início e Automações). Depois de dois quadros, todos
    /// os cartões do mesmo grupo têm a altura do maior.
    #[test]
    fn cartoes_do_mesmo_grupo_ficam_com_a_mesma_altura() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut heights = Vec::new();
        for _ in 0..3 {
            heights.clear();
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.columns(3, |cols| {
                        for (i, lines) in [1, 4, 2].into_iter().enumerate() {
                            let before = cols[i].cursor().top();
                            card_equal(&mut cols[i], "teste-altura", |ui| {
                                for n in 0..lines {
                                    ui.label(format!("linha {n}"));
                                }
                            });
                            heights.push(cols[i].cursor().top() - before);
                        }
                    });
                });
            });
        }
        assert!(heights.iter().all(|h| (h - heights[0]).abs() < 0.5), "alturas {heights:?}");
        assert!(heights[0] > 80.0, "pelo menos a altura do maior {heights:?}");
    }

    /// Defeito: com o diff aberto numa janela de 860 px a conversa ficava com ~100 px. A conversa nunca cai de
    /// `CHAT_MIN_WIDTH` quando cabe, e a barra lateral recua nas janelas estreitas.
    #[test]
    fn diff_aberto_deixa_largura_para_a_conversa() {
        for window in [860.0_f32, 1000.0, 1280.0, 1920.0] {
            let side = if t3::sidebar_yields_to_diff(window, true) { 0.0 } else { 284.0 };
            let (min, max) = t3::diff_width_range(window - side);
            assert!(min <= max, "faixa invertida em {window}");
            assert!(window - side - max >= t3::CHAT_MIN_WIDTH - 0.5, "conversa só com {} px em {window}", window - side - max);
        }
        assert!(!t3::sidebar_yields_to_diff(860.0, false), "sem diff a barra fica");
        assert!(!t3::sidebar_yields_to_diff(1280.0, true), "em janela larga a barra fica");
    }

    /// Defeitos antigos: em 860 px o pictograma e a onda do topo ficavam por cima do título, e a onda atravessava o
    /// título da página Uso em 1280 e 1024 px. Na v0.1.2 (D1, visual do t3code) o cabeçalho deixou de ter enfeite:
    /// agora é uma faixa compacta de título + subtítulo que cabe sem cortar em qualquer largura do app.
    #[test]
    fn cabecalho_da_pagina_e_compacto_e_sem_enfeite() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut seen = Vec::new();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for window in [780.0_f32, 1200.0, 1840.0] {
                    ui.allocate_ui(vec2(window, 400.0), |ui| {
                        let top = ui.cursor().top();
                        masthead(ui, "Uso", "contas, bots e ferramentas", "Contas, bots e ferramentas lidos ao vivo.", 2);
                        seen.push((window, ui.cursor().top() - top, ui.min_rect().width()));
                    });
                }
            });
        });
        for (window, height, used) in &seen {
            assert!(*height <= 72.0, "cabeçalho alto demais em {window}: {height}");
            assert!(*used <= window + 0.5, "cabeçalho saiu da largura em {window}: {used}");
        }
        assert_eq!(masthead_title("Bots e", "automações").0, "Bots e automações");
        assert_eq!(masthead_title("Uso", "contas, bots e ferramentas"), ("Uso".into(), "contas, bots e ferramentas".into()));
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
    // Seleção (texto, item escolhido de menu) em menta suave: o destaque cheio fica para o botão principal.
    visuals.selection.bg_fill = mix(paleta.card, MINT, if escuro { 0.30 } else { 0.45 });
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
    visuals.window_corner_radius = egui::CornerRadius::same(12);
    visuals.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: sombra.gamma_multiply(if escuro { 0.45 } else { 0.14 }) };
    visuals.window_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: sombra.gamma_multiply(if escuro { 0.55 } else { 0.18 }) };
    visuals
}
