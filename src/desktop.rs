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
    c_perigo, c_selecao, c_sobre_destaque, c_sucesso,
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
    /// Texto do registro diário, lido uma vez até o próximo turno.
    atividade_cache: String,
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
        // Densidade do t3code, pelos papéis da biblioteca (`estilo.rs`): controles de 28 px, texto de 14 px e 8×6 px
        // entre itens.
        style.spacing.interact_size.y = altura::CONTROLE;
        style.spacing.item_spacing = vec2(espaco::S, espaco::LINHA);
        style.spacing.button_padding = vec2(espaco::M - espaco::XXS, espaco::XS);
        style.spacing.menu_margin = Margin::same(espaco::LINHA as i8);
        style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(tipo::CORPO));
        style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(tipo::CONTROLE));
        style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(tipo::META));
        style.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(tipo::TITULO_SECAO));
        // Painéis, menus e recolhíveis do egui no ritmo do t3code (`duration-200`); sem animação, na hora.
        style.animation_time = if std::env::var_os("RIZOMA_SEM_ANIMACAO").is_some() { 0.0 } else { 0.2 };
        context.set_style(style);
        estilo::casca_do_t3(context); // ENCAIXE o-voz-ui: barras de rolagem finas e flutuantes, como as do T3.
        let feedback = local.as_ref().err().map(ToString::to_string).unwrap_or_default();
        let failed = local.is_err();
        let local = local.ok();
        if let Some(l) = &local { estado_da_interface::definir_base(l.data_path("")); } // ENCAIXE interface: estado de interface na pasta de dados
        // v0.1.0: se a janela travou ou caiu desde a última abertura, avisa onde (registro do vigia).
        let incident = local.as_ref().and_then(|l| crate::vigia::unseen_incident_parts(&l.data_path("")));
        let inventory = local.as_ref().and_then(|l| l.inventory().ok()).unwrap_or_default();
        let projects = local.as_ref().map(Local::projects).unwrap_or_default();
        let logos = ecosystem::load_logos(context);
        let harnesses = {
            let mut list = harness::catalog(&harness::Roots::from_env());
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
            comp: Default::default(),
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
            rotinas: None,
            sent_at: None,
            motion_on: std::env::var_os("RIZOMA_SEM_ANIMACAO").is_none(),
            shown_page: Page::Home,
            forja: Default::default(), // ENCAIXE v021-bugs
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
            entrada: None,
            #[cfg(feature = "preview")]
            screenshot: std::env::var_os("RIZOMA_PREVIEW").map(|path| captura_previa::Captura::new(path.into())),
            #[cfg(feature = "preview")]
            preview_send: std::env::var("RIZOMA_PREVIEW_SEND")
                .ok()
                .map(|text| (text, std::env::var("RIZOMA_PREVIEW_CWD").unwrap_or_default())),
            #[cfg(feature = "preview")]
            preview_ctx_uso: None,
        };
        app.motor_de_rotinas();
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
        // v0.2.1: a métrica da página Uso nas capturas (custo, tokens ou limites).
        if let Some(m) = var("RIZOMA_PREVIEW_USO") {
            let i = match m.as_str() { "custo" => 0usize, "tokens" => 1, _ => 2 };
            self.preview_ctx_uso = Some(i);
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
            // v0.2.2 (Opus B): capturas da conversa com os passos abertos e com a pílula do ditado.
            if flags.contains("passos") && let Some(i) = self.current.as_ref().and_then(|id| self.thread_index(id)) {
                let id = self.threads[i].id.clone();
                for at in 0..self.threads[i].messages.len() {
                    self.t3.open_groups.insert(format!("{id}#{at}"));
                }
            }
            if flags.contains("ditado") {
                self.ditado_de_previa();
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
        // v0.2.2: um aviso (toast) na captura, para conferir o desenho.
        if let Some(texto) = var("RIZOMA_PREVIEW_AVISO") {
            self.notice(texto, false);
        }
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
    fn frame(&mut self, ctx: &egui::Context) {
        use crate::vigia::stage;
        self.comp.consumiu = false;
        let now = ctx.input(|input| input.time);
        self.apply_theme(ctx);
        // A abertura fica por cima de tudo e segura teclado e cliques; o resto do quadro (dados, Início) segue por baixo.
        self.quadro_entrada(ctx, now);
        self.poll_avisos(ctx);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
            self.page = Page::Settings;
        }
        self.report_thread_save_error();
        if self.page != self.shown_page {
            // v0.1.6: trocar de tela vira a página na direção do capítulo (`movimento::folha`).
            movimento::virar(ctx, movimento::capitulo(self.shown_page), movimento::capitulo(self.page));
            self.nav_from = self.nav_pos;
            self.page_at = now;
            self.shown_page = self.page;
            if self.page != Page::Home {
                self.forja.fechar(); // ENCAIXE v021-bugs: trocar de aba sai das telas de PRs e issues.
            }
        }
        if self.feedback_fresh {
            self.feedback_at = now;
            self.feedback_fresh = false;
            // v0.2.2: o retorno de uma ação vira o aviso do vídeo (pílula branca no pé da janela).
            visual::avisar(ctx, &self.feedback, self.failed, now);
        }
        // Capturas: o aviso de `RIZOMA_PREVIEW_AVISO` fica inteiro na tela até a foto (a página demora a assentar).
        #[cfg(feature = "preview")]
        if let Ok(texto) = std::env::var("RIZOMA_PREVIEW_AVISO") {
            visual::avisar(ctx, &texto, false, now - 1.0);
        }
        visual::mostrar_aviso_do_app(ctx);
        // v0.1.6: o movimento liga ou não neste quadro: a variável de ambiente (ou os testes), o Windows pedindo menos
        // movimento e a chave "Reduzir movimento" (`movimento::preferencia`).
        let mexe = movimento::preferencia(ctx, self.motion_on, self.t3.padroes.as_ref().is_some_and(|p| p.reduzir_movimento));
        // Nenhum efeito decorativo contínuo: o do Início sem conversa pedia um quadro a cada 50 ms sem desenhar nada
        // (sobra da onda do cabeçalho). Os sinais vivos de `movimento` pedem os próprios quadros só enquanto aparecem.
        let ambient = false;
        if ambient {
            self.phase += (now - self.last_frame).clamp(0.0, 0.1) as f32;
        }
        self.last_frame = now;
        motion::store(
            ctx,
            Motion {
                on: mexe,
                ambient,
                now,
                enter: if mexe { ease_out_cubic(progress(now, self.page_at, 0.42)) } else { 1.0 },
                phase: self.phase,
            },
        );
        if mexe {
            // Sem o `live_at`: cada arquivo vigiado que mudava forçava 1,6 s de quadros no app inteiro (com um CLI
            // rodando por fora, sem parar). O selo "ao vivo" pede os próprios quadros quando está na tela.
            let latest = [self.page_at, self.feedback_at, self.hits_at, self.sent_at.unwrap_or(0.0)].into_iter().fold(0.0, f64::max);
            if now - latest < 1.6 {
                ctx.request_repaint();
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
        self.soltar_gravacao(ctx); // ENCAIXE interface: o rascunho pendente grava mesmo com o compositor fora da tela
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
        #[cfg(feature = "preview")]
        if let Some(i) = self.preview_ctx_uso.take() {
            ctx.data_mut(|d| d.insert_persisted(egui::Id::new("uso-metrica"), i));
        }
        // v0.2.1: as telas de PRs e Issues nas capturas (`RIZOMA_PREVIEW_FORJA=prs|issues`), uma vez.
        if let Ok(qual) = std::env::var("RIZOMA_PREVIEW_FORJA") {
            // SAFETY: lida e apagada uma vez, na thread da interface.
            unsafe { std::env::remove_var("RIZOMA_PREVIEW_FORJA") };
            let tela = if qual == "issues" { paineis::Tela::Issues } else { paineis::Tela::Prs };
            self.abrir_forja(ctx, tela);
        }
        #[cfg(feature = "preview")]
        if self.fontes.is_some()
            && let Some((text, cwd)) = self.preview_send.take()
        {
            self.cwd = cwd;
            self.composer = text;
            self.target = Some(Target::Cli { label: "Claude Code".into() });
            self.send(ctx);
        }
        // v0.1.6: cada tela é uma folha do ateliê (`atelier.rs`). O papel com grão vai uma vez para a janela inteira, no
        // fundo; cabeçalho, rodapé, faixa e página ficam sobre ele, sem fundo próprio.
        if self.entrada.as_ref().is_some_and(|e| e.cobre_o_app()) { return; } // ENCAIXE abertura v0.1.9: nada do app por baixo.
        if self.page == Page::Home { entrada::papel_do_inicio(ctx) } else { atelier::folha(ctx) } // ENCAIXE abertura v0.1.9: Início sem o grão da abertura.
        stage("cabecalho");
        egui::TopBottomPanel::top("header").show_separator_line(false).frame(atelier::sobre_o_papel()).show(ctx, |ui| self.header(ui));
        // A história (`../HISTORIA.md`): depois do cabeçalho, onde a aba pode ter mudado, o livro escolhe o capítulo da
        // folha; o título da página e a legenda do rodapé leem dele.
        let conversa = self.current.as_deref();
        // A busca (paleta) e as janelas de Uso, Automações, Git e projeto só abrem por cima do Início.
        let por_cima = match self.page {
            Page::Home if self.t3.palette.is_some() => Some(atelier::Capitulo::Olhar),
            Page::Home => self.ag.overlay.and_then(atelier::capitulo_da_janela),
            _ => None,
        };
        atelier::virar_pagina(
            ctx,
            atelier::Momento {
                agora: now,
                pagina: atelier::capitulo_da_pagina(self.page, conversa.is_some()),
                por_cima,
                conversa: conversa.map(egui::Id::new),
                trabalhando: conversa.is_some_and(|id| self.runs.contains_key(id)),
                rodando: !self.runs.is_empty(),
                gesto: ctx.input(|i| !i.events.is_empty()),
            },
        );
        stage("rodape");
        // Barra de estado discreta (o t3code não tem faixa escura embaixo): 11,5 px, cinza, borda fina em cima.
        egui::TopBottomPanel::bottom("footer")
            .frame(atelier::sobre_o_papel().inner_margin(Margin::symmetric(20, 4))) // v0.2.1: o ponto do Vault na linha da marca.
            .show(ctx, |ui| self.footer(ui));
        // A faixa de gravura na base de toda folha, entre a página e o rodapé; respira só no Início em repouso, e a raiz
        // dela cresce com as conversas guardadas.
        let respiro = atelier::respiro(&motion::get(ctx));
        let conversas = self.threads.len();
        egui::TopBottomPanel::bottom("gravura")
            .exact_height(atelier::altura_da_faixa(ctx.screen_rect().height()))
            .resizable(false)
            .show_separator_line(false)
            .frame(atelier::sobre_o_papel())
            .show(ctx, |ui| if self.page != Page::Home { atelier::faixa(ui, respiro, conversas) }); // ENCAIXE abertura v0.1.9: sem a oficina da abertura no Início.
        stage("pagina");
        egui::CentralPanel::default().frame(atelier::sobre_o_papel()).show(ctx, |ui| {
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
            if self.page == Page::Auto {
                // v0.2.1: Bots e automações tem lista e detalhe, cada um com a sua rolagem (a página Workflows do T3).
                stage("automacoes");
                self.cabecalho_da_pagina(ui);
                self.automations(ui);
                return;
            }
            // v0.2.1: a barra da página (migalha e controles) fica presa no alto, fora da rolagem, como no T3.
            self.cabecalho_da_pagina(ui);
            scroll.suave(ui, self.page as u8).show(ui, |ui| {
                match self.page {
                    Page::Home => {}
                    Page::Graph => { stage("grafo"); self.graph_page(ui) }
                    Page::Memory => { stage("memoria"); self.memoria_page(ui) }
                    Page::Auto => { stage("automacoes"); self.automations(ui) }
                    Page::Apps => { stage("apps"); self.apps(ui) }
                    Page::Settings => { stage("configuracoes"); self.settings_page(ui) }
                }
                // O `pb-12` do WorkspacePageContainer e a gravura no espaço que sobrou.
                ui.add_space(espaco::XXL + espaco::L);
                pagina::gravura_do_fim(ui);
            });
        });
        stage("dialogos");
        self.write_dialog(ctx);
        self.project_dialog(ctx);
        self.janelas_da_agenda(ctx); // ENCAIXE automacoes: editor e confirmação das tarefas agendadas.
        self.ditado_quadro(ctx); // ENCAIXE o-voz-ui: ditado a cada quadro (atalho, Esc, captura, indicador global).
        #[cfg(feature = "preview")]
        if let Some(captura) = &mut self.screenshot {
            let env = |name: &str| std::env::var(name).ok().and_then(|value| value.parse::<f64>().ok());
            if let Some(screen) = ctx.input(|input| {
                input.events.iter().find_map(|event| {
                    if let egui::Event::Screenshot { image, .. } = event { Some(image.clone()) } else { None }
                })
            }) {
                if let Err(error) = captura_previa::salvar(&captura.destino, screen.width() as u32, screen.height() as u32, screen.as_raw()) {
                    eprintln!("Captura de tela: {error}");
                    std::process::exit(1);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                let ready = self.pending.is_none()
                    && self.fontes.is_some()
                    && self.fontes_rx.is_none()
                    && self.runs.is_empty()
                    && self.preview_send.is_none()
                    && self.ag.pending_open.is_none()
                    && self.ag.idle()
                    && (self.page != Page::Memory || self.acervo.is_some());
                let wait = env("RIZOMA_PREVIEW_WAIT").unwrap_or(1.8);
                let deadline = env("RIZOMA_PREVIEW_MAX").unwrap_or(captura_previa::PRAZO_PADRAO);
                match captura.decidir(now, ready, wait, deadline) {
                    captura_previa::Passo::Pedir => ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default())),
                    captura_previa::Passo::Esperar => ctx.request_repaint_after(Duration::from_millis(100)),
                    captura_previa::Passo::Desistir => {
                        eprintln!("Captura de tela: o quadro não chegou depois de {} pedidos.", captura_previa::PEDIDOS_MAX);
                        std::process::exit(2);
                    }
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

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aviso_ao_vivo_nomeia_o_arquivo_que_mudou() {
        assert_eq!(describe_path("C:/Users/x/.codex/config.toml"), "config do Codex");
        assert_eq!(describe_path("C:/Users/x/.local/share/opencode/opencode.db-wal"), "uso do OpenCode");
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

    /// Bug visto nas capturas: a seta “→” virava um quadrado, porque a fonte não tem o caractere.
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
