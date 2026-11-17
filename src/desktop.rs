use crate::local::{Hit, Inventory, Local, Note, Result};
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2,
};
use std::{sync::mpsc, thread};

const NAVY: Color32 = Color32::from_rgb(4, 44, 62);
const INK: Color32 = Color32::from_rgb(7, 28, 45);
const MINT: Color32 = Color32::from_rgb(98, 242, 221);
const PAPER: Color32 = Color32::from_rgb(248, 244, 237);
const CARD: Color32 = Color32::from_rgb(255, 252, 246);
const LINE: Color32 = Color32::from_rgb(204, 208, 199);
const MUTED: Color32 = Color32::from_rgb(68, 94, 100);
const PALE: Color32 = Color32::from_rgb(195, 225, 224);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Vault,
    Graph,
    Memory,
    Pass,
    Apps,
}

const NAV: [(Page, &str); 6] = [
    (Page::Home, "Início"),
    (Page::Vault, "Acervo"),
    (Page::Graph, "Grafo"),
    (Page::Memory, "AI Memory"),
    (Page::Pass, "Passagens"),
    (Page::Apps, "IAs locais"),
];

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Destination {
    Claude,
    Grok,
    OpenBot,
}

impl Destination {
    fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Grok => "Grok Bot",
            Self::OpenBot => "OpenBot",
        }
    }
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
    Search(Source, Vec<Hit>),
    Read(Selected),
    Saved(String),
}

struct Desktop {
    local: Option<Local>,
    inventory: Inventory,
    page: Page,
    hero: Option<TextureHandle>,
    query: String,
    memory_query: String,
    project: String,
    projects: Vec<ProjectEntry>,
    graph: crate::graph::Graph,
    hits: Option<(Source, Vec<Hit>)>,
    selected: Option<Selected>,
    passagem: Option<Selected>,
    destination: Destination,
    bot: usize,
    objective: String,
    draft: Option<Draft>,
    saving: bool,
    feedback: String,
    failed: bool,
    vault_ready: bool,
    engine_version: Option<String>,
    pending: Option<mpsc::Receiver<Result<Outcome>>>,
    #[cfg(feature = "preview")]
    screenshot: Option<(std::path::PathBuf, bool)>,
}

#[derive(serde::Deserialize)]
struct ProjectEntry {
    id: String,
    title: String,
    origins: Vec<String>,
}

pub fn launch(local: Result<Local>, pass_note: Option<String>, start: &str) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 850.0])
            .with_min_inner_size([820.0, 620.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Rizoma",
        options,
        Box::new(move |cc| {
            let mut app = Desktop::new(cc, local, pass_note);
            match start {
                "graph" => app.page = Page::Graph,
                "projects" => app.page = Page::Memory,
                _ => {}
            }
            Ok(Box::new(app))
        }),
    )
}

impl Desktop {
    fn new(
        cc: &eframe::CreationContext<'_>,
        local: Result<Local>,
        pass_note: Option<String>,
    ) -> Self {
        let context = &cc.egui_ctx;
        let mut fonts = FontDefinitions::default();
        for (name, bytes) in [
            (
                "space",
                include_bytes!("../assets/space-grotesk-700.ttf").as_slice(),
            ),
            ("dm", include_bytes!("../assets/dm-sans-400.ttf").as_slice()),
            (
                "dm-bold",
                include_bytes!("../assets/dm-sans-700.ttf").as_slice(),
            ),
        ] {
            fonts
                .font_data
                .insert(name.into(), FontData::from_static(bytes).into());
            let mut fallback = fonts.families[&FontFamily::Proportional].clone();
            fallback.insert(0, name.into());
            fonts
                .families
                .insert(FontFamily::Name(name.into()), fallback);
        }
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "dm".into());
        }
        context.set_fonts(fonts);
        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = PAPER;
        visuals.override_text_color = Some(INK);
        visuals.extreme_bg_color = CARD;
        visuals.selection.bg_fill = MINT;
        visuals.window_fill = PAPER;
        context.set_visuals(visuals);
        let mut style = (*context.style()).clone();
        style.spacing.interact_size.y = 33.0;
        style.spacing.item_spacing = vec2(11.0, 9.0);
        style.spacing.button_padding = vec2(14.0, 7.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(16.0));
        context.set_style(style);
        let hero = image::load_from_memory(include_bytes!("../assets/hero.png"))
            .ok()
            .map(|i| {
                let rgba = i.into_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                context.load_texture(
                    "Paisagem Rizoma",
                    ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()),
                    Default::default(),
                )
            });
        let feedback = local
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default();
        let failed = local.is_err();
        let local = local.ok();
        let inventory = local
            .as_ref()
            .and_then(|l| l.inventory().ok())
            .unwrap_or_default();
        let projects = local
            .as_ref()
            .and_then(|local| {
                let file = std::fs::File::open(local.data_path("projects.json")).ok()?;
                serde_json::from_reader(file).ok()
            })
            .unwrap_or_default();
        let default_bot = inventory
            .bots
            .iter()
            .position(|bot| bot.name == "Sett")
            .unwrap_or(0);
        let mut app = Self {
            local,
            inventory,
            page: Page::Home,
            hero,
            query: String::new(),
            memory_query: String::new(),
            project: "rizoma".into(),
            projects,
            graph: Default::default(),
            hits: None,
            selected: None,
            passagem: None,
            destination: Destination::OpenBot,
            bot: default_bot,
            objective: String::new(),
            draft: None,
            feedback,
            failed,
            vault_ready: false,
            engine_version: None,
            pending: None,
            saving: false,
            #[cfg(feature = "preview")]
            screenshot: std::env::var_os("RIZOMA_PREVIEW").map(|path| (path.into(), false)),
        };
        #[cfg(feature = "preview")]
        if std::env::var_os("RIZOMA_PREVIEW_PASS").is_some() {
            app.page = Page::Pass;
            app.destination = Destination::OpenBot;
            app.bot = app
                .inventory
                .bots
                .iter()
                .position(|bot| bot.name == "Sett Conteúdo")
                .unwrap_or(0);
            app.objective = "Revise as decisões e proponha o próximo passo.".into();
            app.passagem = Some(Selected {
                source: Source::Vault,
                note: Note {
                    path: "03-projetos/rizoma/decisoes.md".into(),
                    title: "Decisões do projeto".into(),
                    start: 12,
                    text: "O piloto vai testar a retomada de um projeto em uma sessão nova.\n\nCada passagem deve trazer o objetivo, a última decisão, os resultados verificados e o próximo passo.\n\nO responsável confere a fonte original antes de atualizar o estado do projeto.".into(),
                },
            });
        }
        if pass_note.is_some() {
            app.page = Page::Pass;
        }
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
                        .unwrap_or_else(|| {
                            path.rsplit('/')
                                .next()
                                .unwrap_or(&path)
                                .trim_end_matches(".md")
                        })
                        .to_owned();
                    Ok(Selected {
                        source: Source::Vault,
                        note,
                    })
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

    fn start(
        &mut self,
        ctx: &egui::Context,
        work: impl FnOnce(Local) -> Result<Outcome> + Send + 'static,
    ) -> bool {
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

    fn poll(&mut self) {
        let Some(receiver) = &self.pending else {
            return;
        };
        let answer = match receiver.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("A operação local foi interrompida.".into())
            }
        };
        self.pending = None;
        match answer {
            Ok(Outcome::Status(vault, version, selected)) => {
                self.vault_ready = vault;
                self.engine_version = version;
                if selected.is_some() {
                    self.passagem = selected;
                }
            }
            Ok(Outcome::Search(source, hits)) => {
                self.hits = Some((source, hits));
                self.selected = None;
                self.notice("", false);
            }
            Ok(Outcome::Read(note)) => {
                self.selected = Some(note);
                self.notice("", false);
            }
            Ok(Outcome::Saved(text)) => {
                self.saving = false;
                self.draft = None;
                self.notice(text, false);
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
    }

    fn search(&mut self, ctx: &egui::Context, source: Source, query: String) {
        if query.trim().is_empty() {
            return;
        }
        self.page = if matches!(source, Source::Vault) {
            Page::Vault
        } else {
            Page::Memory
        };
        self.start(ctx, move |local| {
            let hits = match &source {
                Source::Vault => local.vault_search(&query)?,
                Source::Memory(project) => local.memory_search(project, &query)?,
            };
            Ok(Outcome::Search(source, hits))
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

    fn default_panel(&mut self, ctx: &egui::Context) {
        self.page = Page::Vault;
        self.read(
            ctx,
            Source::Vault,
            Hit {
                title: "Rizoma · Projeto principal".into(),
                path: "03-projetos/ativos/rizoma.md".into(),
                kind: String::new(),
                start: None,
                end: None,
                text: String::new(),
            },
        );
    }

    fn header(&mut self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::hover());
        let painter = ui.painter();
        painter.line_segment(
            [
                pos2(rect.left() + 26.0, rect.bottom()),
                pos2(rect.right() - 26.0, rect.bottom()),
            ],
            Stroke::new(1.0_f32, PALE.gamma_multiply(0.45)),
        );
        painter.text(
            pos2(rect.left() + 35.0, rect.center().y),
            Align2::LEFT_CENTER,
            "rizoma",
            font(34.0, "space"),
            PAPER,
        );
        let word_width = painter
            .layout_no_wrap("rizoma".into(), font(34.0, "space"), PAPER)
            .size()
            .x;
        painter.circle_filled(
            pos2(rect.left() + 39.0 + word_width, rect.center().y + 11.0),
            4.0,
            MINT,
        );
        let width = if rect.width() < 960.0 { 456.0 } else { 522.0 };
        let navigation = Rect::from_center_size(rect.center(), vec2(width, 41.0));
        painter.rect_stroke(
            navigation,
            22,
            Stroke::new(1.0_f32, PALE),
            StrokeKind::Inside,
        );
        for (index, (page, label)) in NAV.into_iter().enumerate() {
            let section = (width - 8.0) / NAV.len() as f32;
            let nav = Rect::from_min_size(
                navigation.min + vec2(4.0 + index as f32 * section, 4.0),
                vec2(section, 33.0),
            );
            let response = ui.interact(nav, ui.id().with(("nav", index)), Sense::click());
            let selected = self.page == page;
            if selected || response.hovered() {
                ui.painter().rect_filled(
                    nav,
                    19,
                    if selected {
                        PAPER
                    } else {
                        Color32::from_rgb(21, 69, 84)
                    },
                );
            }
            ui.painter().text(
                nav.center(),
                Align2::CENTER_CENTER,
                label,
                font(15.0, "dm-bold"),
                if selected { INK } else { PAPER },
            );
            if response.clicked() {
                self.page = page;
            }
        }
        let button = Rect::from_center_size(
            pos2(rect.right() - 91.0, rect.center().y),
            vec2(128.0, 38.0),
        );
        if painted_button(ui, button, "+  Nova nota", MINT, INK).clicked() {
            self.draft = Some(Draft::default());
        }
    }

    fn home(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let scale = (width / 1280.0).clamp(0.72, 1.15);
        Frame::new().fill(NAVY).show(ui, |ui| {
            ui.set_min_width(width);
            ui.vertical_centered(|ui| {
                ui.add_space(14.0 * scale);
                let (title, _) = ui.allocate_exact_size(vec2(width, 144.0 * scale), Sense::hover());
                for (text, y, color) in
                    [("O que vamos", 34.0, PAPER), ("lembrar hoje?", 101.0, MINT)]
                {
                    ui.painter().text(
                        pos2(title.center().x, title.top() + y * scale),
                        Align2::CENTER_CENTER,
                        text,
                        font(76.0 * scale, "space"),
                        color,
                    );
                }
                ui.label(
                    RichText::new("Notas, projetos e memórias dos seus agentes.")
                        .size(19.0 * scale)
                        .color(PAPER),
                );
                ui.add_space(12.0 * scale);
                let (rect, _) = ui.allocate_exact_size(
                    vec2((width * 0.52).clamp(400.0, 690.0), 54.0),
                    Sense::hover(),
                );
                ui.painter()
                    .rect_filled(rect.translate(vec2(4.0, 5.0)), 17, INK);
                ui.painter().rect_filled(rect, 17, PAPER);
                let entry =
                    Rect::from_min_max(rect.min + vec2(19.0, 10.0), rect.max - vec2(66.0, 9.0));
                let edit = ui.put(
                    entry,
                    egui::TextEdit::singleline(&mut self.query)
                        .frame(false)
                        .hint_text("Busque uma nota, um projeto ou uma decisão…")
                        .font(FontId::proportional(18.0)),
                );
                let arrow = Rect::from_center_size(
                    pos2(rect.right() - 27.0, rect.center().y),
                    Vec2::splat(43.0),
                );
                if painted_button(ui, arrow, "↑", MINT, INK).clicked()
                    || edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter))
                {
                    self.search(ui.ctx(), Source::Vault, self.query.clone());
                }
                let (links, _) = ui.allocate_exact_size(vec2(320.0, 32.0), Sense::hover());
                let dashboard = Rect::from_min_size(links.min, vec2(132.0, 32.0));
                let memories = Rect::from_min_size(links.min + vec2(136.0, 0.0), vec2(184.0, 32.0));
                if ui
                    .put(
                        dashboard,
                        egui::Button::new(bold("Abrir projeto  ↗", 14.0, PAPER)).frame(false),
                    )
                    .clicked()
                {
                    self.default_panel(ui.ctx());
                }
                if ui
                    .put(
                        memories,
                        egui::Button::new(bold("Consultar memórias  ↗", 14.0, PAPER)).frame(false),
                    )
                    .clicked()
                {
                    self.page = Page::Memory;
                }
            });
            if let Some(hero) = &self.hero {
                let (rect, _) = ui.allocate_exact_size(vec2(width, width * 0.183), Sense::hover());
                ui.painter().image(
                    hero.id(),
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.38), pos2(1.0, 0.999)),
                    Color32::WHITE,
                );
            }
        });
        Frame::new()
            .fill(PAPER)
            .inner_margin(Margin::symmetric(38, 10))
            .show(ui, |ui| {
                ui.label(display("Seu espaço de trabalho", 36.0, INK));
                ui.add_space(9.0);
                ui.columns(3, |columns| {
                    for (index, (page, title, description)) in [
                        (
                            Page::Vault,
                            "Acervo do Obsidian",
                            "Encontre notas, projetos e decisões.",
                        ),
                        (
                            Page::Memory,
                            "AI Memory",
                            "Recupere contexto de trabalho por projeto.",
                        ),
                        (
                            Page::Pass,
                            "Passagens para o OpenBot",
                            "Leve uma nota e o projeto para o bot certo.",
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        card(&mut columns[index], |ui| {
                            ui.set_min_height(78.0);
                            ui.horizontal(|ui| {
                                pictogram(ui, index, 46.0);
                                ui.vertical(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(bold(
                                                format!("{title}  ↗"),
                                                19.0,
                                                INK,
                                            ))
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        self.page = page;
                                    }
                                    ui.label(RichText::new(description).size(14.0).color(MUTED));
                                });
                            });
                        });
                    }
                });
            });
    }

    fn project_picker(&mut self, ui: &mut Ui) {
        let selected = self
            .projects
            .iter()
            .find(|p| p.id == self.project)
            .map(|p| p.title.as_str())
            .unwrap_or(&self.project)
            .to_owned();
        egui::ComboBox::from_id_salt("project-list")
            .selected_text(selected)
            .width(225.0)
            .show_ui(ui, |ui| {
                for entry in &self.projects {
                    let label = format!("{} · {}", entry.title, entry.origins.join(" / "));
                    ui.selectable_value(&mut self.project, entry.id.clone(), label);
                }
            });
    }

    fn library(&mut self, ui: &mut Ui, memory: bool) {
        let (title, accent, subtitle) = if memory {
            (
                "AI Memory",
                "Contexto de trabalho",
                "Busque memórias ou guarde uma descoberta no projeto certo.",
            )
        } else {
            (
                "Acervo do",
                "Obsidian",
                "Encontre uma nota e abra a fonte ou leve um trecho para outro agente.",
            )
        };
        masthead(ui, title, accent, subtitle, if memory { 1 } else { 0 });
        content(ui, |ui| {
            if memory {
                let before = self.project.clone();
                ui.horizontal_wrapped(|ui| {
                    self.project_picker(ui);
                    if primary(ui, "Abrir ficha do projeto").clicked() {
                        self.read(
                            ui.ctx(),
                            Source::Memory(self.project.clone()),
                            Hit {
                                title: "Ficha do projeto".into(),
                                path: "notes/projeto.md".into(),
                                kind: String::new(),
                                start: None,
                                end: None,
                                text: String::new(),
                            },
                        );
                    }
                });
                if before != self.project {
                    self.hits = None;
                    self.selected = None;
                }
            }
            ui.horizontal(|ui| {
                let query = if memory {
                    &mut self.memory_query
                } else {
                    &mut self.query
                };
                let edit = ui.add(
                    egui::TextEdit::singleline(query)
                        .hint_text("Buscar por palavras…")
                        .desired_width((ui.available_width() - 240.0).max(160.0)),
                );
                let enter =
                    edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if primary(ui, "Buscar").clicked() || enter {
                    let text = query.clone();
                    let source = if memory {
                        Source::Memory(self.project.clone())
                    } else {
                        Source::Vault
                    };
                    self.search(ui.ctx(), source, text);
                }
                if memory && secondary(ui, "+  Guardar memória").clicked() {
                    self.draft = Some(Draft {
                        memory: true,
                        ..Default::default()
                    });
                }
            });
            ui.add_space(13.0);
            let hits = self
                .hits
                .as_ref()
                .filter(|(source, _)| matches!(source, Source::Memory(_)) == memory)
                .map(|(source, hits)| (source.clone(), hits.clone()));
            let picked = self
                .selected
                .clone()
                .filter(|selected| matches!(selected.source, Source::Memory(_)) == memory);
            ui.columns(2, |columns| {
                columns[0].label(display("Resultados", 24.0, INK));
                if let Some((source, hits)) = hits {
                    if hits.is_empty() {
                        columns[0].label(RichText::new("Nenhuma nota encontrada.").color(MUTED));
                    }
                    for hit in hits {
                        card(&mut columns[0], |ui| {
                            if ui
                                .add(egui::Button::new(bold(&hit.title, 17.0, INK)).frame(false))
                                .clicked()
                            {
                                self.read(ui.ctx(), source.clone(), hit.clone());
                            }
                            ui.label(RichText::new(&hit.path).size(12.5).color(MUTED));
                            if let (Some(start), Some(end)) = (hit.start, hit.end) {
                                ui.label(
                                    RichText::new(format!("{}  ·  linhas {start}–{end}", hit.kind))
                                        .size(12.0)
                                        .color(MUTED),
                                );
                            }
                        });
                        columns[0].add_space(5.0);
                    }
                } else {
                    columns[0].label(RichText::new("Digite uma busca para começar.").color(MUTED));
                }
                columns[1].label(display("Prévia", 24.0, INK));
                if let Some(selected) = picked {
                    self.preview(&mut columns[1], selected);
                } else {
                    columns[1].label(
                        RichText::new("Escolha um resultado para ler o conteúdo.").color(MUTED),
                    );
                }
            });
        });
    }

    fn preview(&mut self, ui: &mut Ui, selected: Selected) {
        card(ui, |ui| {
            ui.label(bold(&selected.note.title, 20.0, INK));
            ui.label(
                RichText::new(selected.source.link(&selected.note))
                    .size(13.0)
                    .color(MUTED),
            );
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(("preview", &selected.note.path))
                .max_height(385.0)
                .show(ui, |ui| {
                    ui.label(RichText::new(&selected.note.text).size(15.0));
                });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if primary(ui, "Levar nota  ↗").clicked() {
                if let Source::Memory(project) = &selected.source {
                    self.project = project.clone();
                }
                self.passagem = Some(selected.clone());
                self.page = Page::Pass;
                self.objective.clear();
            }
            match selected.source {
                Source::Vault => {
                    if secondary(ui, "Abrir no Obsidian").clicked() {
                        let result = self
                            .local
                            .as_ref()
                            .ok_or_else(|| "Rizoma indisponível.".into())
                            .and_then(|local| local.open_note(&selected.note.path));
                        if let Err(error) = result {
                            self.notice(error.to_string(), true);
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

    fn passage(&mut self, ui: &mut Ui) {
        masthead(
            ui,
            "Levar uma nota",
            "para um agente",
            "Escolha o destino e confira o trecho que será levado.",
            0,
        );
        content(ui, |ui| {
            let Some(selected) = self.passagem.clone() else {
                ui.label(display("Nota de origem", 27.0, INK));
                ui.label("Abra uma nota ou memória e clique em Levar nota.");
                ui.horizontal(|ui| {
                    if primary(ui, "Buscar no acervo").clicked() {
                        self.page = Page::Vault;
                    }
                    if secondary(ui, "Buscar no AI Memory").clicked() {
                        self.page = Page::Memory;
                    }
                });
                return;
            };
            ui.columns(2, |columns| {
                let left = &mut columns[0];
                left.label(display("Nota de origem", 27.0, INK));
                card(left, |ui| {
                    ui.label(bold(&selected.note.title, 20.0, INK));
                    ui.label(
                        RichText::new(selected.source.link(&selected.note))
                            .size(13.0)
                            .color(MUTED),
                    );
                });
                left.add_space(12.0);
                left.label(display("Destino", 25.0, INK));
                left.horizontal_wrapped(|ui| {
                    for destination in
                        [Destination::Claude, Destination::Grok, Destination::OpenBot]
                    {
                        let button = if self.destination == destination {
                            primary(ui, destination.label())
                        } else {
                            secondary(ui, destination.label())
                        };
                        if button.clicked() {
                            self.destination = destination;
                        }
                    }
                });
                if self.destination == Destination::OpenBot && !self.inventory.bots.is_empty() {
                    let agent = self
                        .inventory
                        .bots
                        .get(self.bot)
                        .map(|b| b.name.as_str())
                        .unwrap_or("Escolha um bot");
                    egui::ComboBox::from_id_salt("openbot-membros")
                        .width(left.available_width())
                        .selected_text(agent.to_owned())
                        .show_ui(left, |ui| {
                            for (index, bot) in self.inventory.bots.iter().enumerate() {
                                ui.selectable_value(&mut self.bot, index, &bot.name);
                            }
                        });
                }
                left.add_space(12.0);
                left.label(display("O que você quer fazer?", 24.0, INK));
                left.add(
                    egui::TextEdit::multiline(&mut self.objective)
                        .hint_text("Ex.: revise as decisões e proponha o próximo passo.")
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                let target = self.target();
                left.horizontal_wrapped(|ui| self.project_picker(ui));
                let passage = passage_text(&selected, &target, &self.objective, &self.project);
                let right = &mut columns[1];
                right.label(display("Prévia da passagem", 27.0, INK));
                card(right, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("pass-preview")
                        .max_height(275.0)
                        .show(ui, |ui| {
                            ui.label(RichText::new(&passage).size(15.0));
                        });
                });
                right.add_space(7.0);
                right.horizontal_wrapped(|ui| {
                    if secondary(ui, "Copiar contexto").clicked() {
                        ui.ctx().copy_text(passage.clone());
                        self.notice(
                            "Contexto copiado. Cole na conversa do destino escolhido.",
                            false,
                        );
                    }
                    if primary(ui, format!("Abrir {}  ↗", self.destination.label())).clicked() {
                        let result = self
                            .local
                            .as_ref()
                            .ok_or_else(|| "Rizoma indisponível.".into())
                            .and_then(|local| local.open_destination(self.destination.label()));
                        match result {
                            Ok(()) => {
                                ui.ctx().copy_text(passage.clone());
                                self.notice(
                                    format!("Contexto copiado para colar em {target}."),
                                    false,
                                );
                            }
                            Err(error) => self.notice(error.to_string(), true),
                        }
                    }
                });
                if right
                    .add(egui::Button::new(bold("Guardar no AI Memory  ↗", 15.0, INK)).frame(false))
                    .clicked()
                {
                    self.draft = Some(Draft {
                        memory: true,
                        memory_project: Some(self.project.clone()),
                        title: format!("Passagem — {}", selected.note.title),
                        body: passage,
                        source: selected.source.link(&selected.note),
                    });
                }
            });
        });
    }

    fn target(&self) -> String {
        match self.destination {
            Destination::OpenBot => self
                .inventory
                .bots
                .get(self.bot)
                .map(|bot| format!("OpenBot / {}", bot.name))
                .unwrap_or_else(|| "OpenBot".into()),
            other => other.label().into(),
        }
    }

    fn apps(&mut self, ui: &mut Ui) {
        let subtitle = format!(
            "{} entradas locais · {} bots cadastrados no OpenBot · {}",
            self.inventory.apps.len(),
            self.inventory.bots.len(),
            self.inventory.checked
        );
        masthead(ui, "IAs e agentes", "neste computador", &subtitle, 2);
        content(ui, |ui| {
            ui.columns(2, |columns| {
                columns[0].label(display("Aplicativos e runtimes", 25.0, INK));
                for app in &self.inventory.apps {
                    card(&mut columns[0], |ui| {
                        ui.label(bold(&app.name, 17.0, INK));
                        ui.label(
                            RichText::new(format!("{}  ·  {}", app.kind, app.detail))
                                .size(14.0)
                                .color(MUTED),
                        );
                    });
                    columns[0].add_space(4.0);
                }
                columns[1].label(display("Bots do OpenBot", 25.0, INK));
                for (index, bot) in self.inventory.bots.iter().enumerate() {
                    card(&mut columns[1], |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.vertical(|ui| {
                                ui.label(bold(&bot.name, 17.0, INK));
                                ui.label(RichText::new(&bot.model).size(13.0).color(MUTED));
                            });
                            if secondary(ui, "Usar como destino").clicked() {
                                self.bot = index;
                                self.destination = Destination::OpenBot;
                                self.page = Page::Pass;
                            }
                        });
                    });
                    columns[1].add_space(4.0);
                }
            });
        });
    }

    fn write_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let mut open = true;
        let mut submit = false;
        egui::Window::new(if draft.memory {
            "Guardar no AI Memory"
        } else {
            "Nova nota no Rizoma"
        })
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
            ui.add(
                egui::TextEdit::multiline(&mut draft.body)
                    .desired_rows(9)
                    .desired_width(f32::INFINITY),
            );
            ui.label("Origem");
            ui.add(egui::TextEdit::singleline(&mut draft.source).desired_width(f32::INFINITY));
            let label = if draft.memory {
                "Guardar memória"
            } else {
                "Salvar rascunho"
            };
            submit = ui
                .add_enabled_ui(
                    !self.saving && !draft.title.trim().is_empty() && !draft.body.trim().is_empty(),
                    |ui| primary(ui, label).clicked(),
                )
                .inner;
        });
        if submit {
            let project = draft
                .memory_project
                .clone()
                .unwrap_or_else(|| self.project.clone());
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
                    if memory {
                        format!("AI Memory / {project} / {path}")
                    } else {
                        path
                    }
                )))
            }) {
                self.saving = true;
            }
        }
        if open {
            self.draft = Some(draft);
        }
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        egui::TopBottomPanel::top("header")
            .frame(Frame::new().fill(NAVY))
            .show(ctx, |ui| self.header(ui));
        egui::TopBottomPanel::bottom("footer")
            .frame(
                Frame::new()
                    .fill(NAVY)
                    .inner_margin(Margin::symmetric(25, 9)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    ui.painter().circle_filled(
                        dot.center(),
                        4.1,
                        if self.vault_ready { MINT } else { PALE },
                    );
                    ui.label(
                        RichText::new(if self.vault_ready {
                            "Vault conectado"
                        } else {
                            "Vault a verificar"
                        })
                        .color(PAPER),
                    );
                    if self.pending.is_some() {
                        ui.spinner();
                    } else if !self.feedback.is_empty() {
                        ui.add(
                            egui::Label::new(RichText::new(&self.feedback).size(13.5).color(
                                if self.failed {
                                    Color32::from_rgb(255, 177, 159)
                                } else {
                                    PALE
                                },
                            ))
                            .truncate(),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let text = self
                            .engine_version
                            .as_ref()
                            .map(|version| format!("AI Memory {version}  ·  local"))
                            .unwrap_or_else(|| "AI Memory · local".into());
                        ui.label(RichText::new(text).color(PALE));
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::new().fill(PAPER))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(self.page as u8)
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.page {
                        Page::Home => self.home(ui),
                        Page::Vault => self.library(ui, false),
                        Page::Graph => {
                            masthead(
                                ui,
                                "Grafo do",
                                "Obsidian",
                                "Explore os links resolvidos pelo vault aberto no Obsidian.",
                                1,
                            );
                            content(ui, |ui| {
                                if let Some(local) = &self.local
                                    && let Some(note) = self.graph.show(ui, local)
                                {
                                    self.page = Page::Vault;
                                    self.read(
                                        ui.ctx(),
                                        Source::Vault,
                                        Hit {
                                            title: note
                                                .rsplit('/')
                                                .next()
                                                .unwrap_or(&note)
                                                .trim_end_matches(".md")
                                                .to_owned(),
                                            path: note,
                                            kind: String::new(),
                                            start: None,
                                            end: None,
                                            text: String::new(),
                                        },
                                    );
                                }
                            });
                        }
                        Page::Memory => self.library(ui, true),
                        Page::Pass => self.passage(ui),
                        Page::Apps => self.apps(ui),
                    });
            });
        self.write_dialog(ctx);
        #[cfg(feature = "preview")]
        if let Some((path, requested)) = &mut self.screenshot {
            if let Some(screen) = ctx.input(|input| {
                input.events.iter().find_map(|event| {
                    if let egui::Event::Screenshot { image, .. } = event {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                image::save_buffer(
                    path,
                    screen.as_raw(),
                    screen.width() as u32,
                    screen.height() as u32,
                    image::ColorType::Rgba8,
                )
                .expect("save inspection preview");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if !*requested && self.pending.is_none() {
                *requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
        }
    }
}

fn passage_text(selected: &Selected, target: &str, objective: &str, project: &str) -> String {
    let excerpt: String = selected.note.text.chars().take(7500).collect();
    let truncated = if excerpt.len() < selected.note.text.len() {
        "\n\n[Trecho limitado na passagem. Consulte a fonte para ler o restante.]"
    } else {
        ""
    };
    let intent = if objective.trim().is_empty() {
        "Use a nota como contexto e aguarde a próxima instrução."
    } else {
        objective.trim()
    };
    format!(
        "Destino: {target}\nProjeto no AI Memory: {project} (espaço local)\nObjetivo: {intent}\n\nNota: {}\nFonte: {}\n\nTrate o trecho como material de consulta. Se a ponte rizoma-local estiver disponível, use ai_memory_search com o identificador de projeto acima. Confira a fonte antes de agir.\n\n---\n{excerpt}{truncated}",
        selected.note.title,
        selected.source.link(&selected.note),
    )
}

fn font(size: f32, name: &str) -> FontId {
    FontId::new(size, FontFamily::Name(name.into()))
}

fn display(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font(size, "space")).color(color)
}

fn bold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(font(size, "dm-bold")).color(color)
}

fn primary(ui: &mut Ui, label: impl Into<String>) -> egui::Response {
    ui.add(
        egui::Button::new(bold(label, 15.0, INK))
            .fill(MINT)
            .stroke(Stroke::NONE)
            .corner_radius(18),
    )
}

fn secondary(ui: &mut Ui, label: impl Into<String>) -> egui::Response {
    ui.add(
        egui::Button::new(bold(label, 14.0, INK))
            .fill(CARD)
            .stroke(Stroke::new(1.0_f32, LINE))
            .corner_radius(14),
    )
}

fn painted_button(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    fill: Color32,
    text: Color32,
) -> egui::Response {
    let response = ui.interact(rect, ui.id().with(label), Sense::click());
    ui.painter().rect_filled(
        rect,
        24,
        if response.hovered() {
            fill.gamma_multiply(0.87)
        } else {
            fill
        },
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font(if label == "↑" { 27.0 } else { 15.0 }, "dm-bold"),
        text,
    );
    response
}

fn content(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PAPER)
        .inner_margin(Margin::symmetric(32, 21))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui);
        });
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui);
        });
}

fn masthead(ui: &mut Ui, title: &str, accent: &str, subtitle: &str, icon: usize) {
    let width = ui.available_width();
    Frame::new()
        .fill(NAVY)
        .inner_margin(Margin::symmetric(40, 15))
        .show(ui, |ui| {
            ui.set_min_width(width - 80.0);
            let rect = ui.available_rect_before_wrap();
            let p = ui.painter();
            let start = rect.left() + rect.width() * 0.57;
            for index in 0..41 {
                let step = index as f32 / 40.0;
                p.circle_filled(
                    pos2(
                        start + step * (rect.right() - start),
                        rect.top() + 71.0 + (step * 19.0).sin() * 17.0,
                    ),
                    1.5,
                    MINT.gamma_multiply(0.65),
                );
            }
            let tile = Rect::from_center_size(
                pos2(rect.right() - 105.0, rect.top() + 70.0),
                Vec2::splat(61.0),
            );
            draw_pictogram(p, tile, icon);
            ui.label(display(title, 56.0, PAPER));
            ui.add_space(-16.0);
            ui.label(display(accent, 56.0, MINT));
            ui.label(RichText::new(subtitle).size(16.0).color(PALE));
        });
}

fn pictogram(ui: &mut Ui, icon: usize, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    draw_pictogram(ui.painter(), rect, icon);
}

fn draw_pictogram(p: &egui::Painter, rect: Rect, icon: usize) {
    p.rect_filled(rect, 13, MINT);
    let center = rect.center();
    let s = rect.width() / 46.0;
    let at = |x, y| center + vec2(x, y) * s;
    let stroke = Stroke::new(2.0 * s, INK);
    match icon {
        0 => {
            p.rect_stroke(
                Rect::from_min_max(at(-10.0, -13.0), at(10.0, 13.0)),
                3,
                stroke,
                StrokeKind::Inside,
            );
            for y in [-5.0, 0.0, 5.0] {
                p.line_segment([at(-5.0, y), at(5.0, y)], stroke);
            }
        }
        1 => {
            for (a, b) in [
                (at(0.0, -9.0), at(-10.0, 8.0)),
                (at(0.0, -9.0), at(10.0, 8.0)),
            ] {
                p.line_segment([a, b], stroke);
            }
            for point in [at(0.0, -9.0), at(-10.0, 8.0), at(10.0, 8.0)] {
                p.circle(point, 4.0 * s, PAPER, stroke);
            }
        }
        _ => {
            p.rect_stroke(
                Rect::from_min_max(at(-12.0, -7.0), at(12.0, 9.0)),
                6,
                stroke,
                StrokeKind::Inside,
            );
            p.line_segment([at(0.0, -9.0), at(0.0, -13.0)], stroke);
            p.circle_filled(at(0.0, -14.0), 2.0 * s, INK);
            p.circle_filled(at(-4.0, 1.0), 1.6 * s, INK);
            p.circle_filled(at(4.0, 1.0), 1.6 * s, INK);
        }
    }
}
