//! v0.0.12, a oficina do Início: configuração por projeto, prévia do site em celular, tablet e desktop, e o GitHub
//! depois do PR (acompanhar a CI acordando o agente quando falha, issues e guia de revisão).

use super::agentico::{Overlay, divider, mint_button, outline_button, section_title};
use super::icones::Icon;
use super::*;
use crate::gitops::{Check, Issue};
use crate::projetos::{Config, Configs};
use crate::threads::{Message, Role};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// A CI é conferida a cada 2 minutos, como no t3code.
const CHECK_EVERY: f64 = 120.0;

pub(super) enum Msg {
    Preview(String, std::result::Result<Vec<(String, PathBuf)>, String>),
    InteractivePreviewError(String, String),
    Checks(String, std::result::Result<(String, Vec<Check>), String>),
    FixLog(String, Vec<Check>, String),
    Issues(std::result::Result<Vec<Issue>, String>),
    Issue(std::result::Result<Issue, String>),
    Guide(std::result::Result<Vec<Stop>, String>),
    /// v0.1.0: revisão do PR (revisões e comentários) e o resultado de aprovar ou integrar.
    Review(std::result::Result<crate::gitops::PrReview, String>),
    ReviewAction(std::result::Result<String, String>),
}

#[derive(Clone, Debug, Default)]
pub(super) struct Stop {
    title: String,
    summary: String,
    attention: String,
    files: Vec<String>,
}

#[derive(Default)]
struct Preview {
    thread: String,
    url: String,
    shots: Vec<(String, PathBuf)>,
    textures: Vec<egui::TextureHandle>,
    busy: bool,
    note: String,
}

pub(super) struct Oficina {
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    pub configs: Option<Configs>,
    editing: Option<(String, Config, String)>,
    preview: Preview,
    checking: HashSet<String>,
    next_check: HashMap<String, f64>,
    issues: Option<Vec<Issue>>,
    issues_busy: bool,
    guide: Vec<Stop>,
    guide_busy: bool,
    note: String,
    review: Option<crate::gitops::PrReview>,
    review_busy: bool,
    /// Integrar pede um segundo clique: guarda até quando o botão de confirmar vale.
    merge_armed_until: f64,
}

impl Default for Oficina {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            configs: None,
            editing: None,
            preview: Preview::default(),
            checking: HashSet::new(),
            next_check: HashMap::new(),
            issues: None,
            issues_busy: false,
            guide: Vec::new(),
            guide_busy: false,
            note: String::new(),
            review: None,
            review_busy: false,
            merge_armed_until: 0.0,
        }
    }
}

/// O que fazer com o resultado de uma conferência da CI.
#[derive(Debug, PartialEq)]
pub(super) enum CiOutcome {
    /// O PR fechou ou foi integrado: para de acompanhar.
    Stop(String),
    /// Falhas novas (nomes), para avisar e, se pedido, corrigir.
    Failed(Vec<Check>),
    /// Tudo passou (uma vez por PR).
    Passed,
    Nothing,
}

pub(super) fn ci_outcome(state: &str, checks: &[Check], seen: &[String]) -> CiOutcome {
    if matches!(state, "MERGED" | "CLOSED") {
        return CiOutcome::Stop(if state == "MERGED" { "integrado".into() } else { "fechado".into() });
    }
    let fresh: Vec<Check> = checks.iter().filter(|c| c.bucket == "fail" && !seen.contains(&c.name)).cloned().collect();
    if !fresh.is_empty() {
        return CiOutcome::Failed(fresh);
    }
    let finished = !checks.is_empty() && checks.iter().all(|c| matches!(c.bucket.as_str(), "pass" | "skipping"));
    if finished && !seen.iter().any(|s| s == "__passou__") {
        return CiOutcome::Passed;
    }
    CiOutcome::Nothing
}

fn load_texture(ctx: &egui::Context, name: &str, path: &Path) -> Option<egui::TextureHandle> {
    let img = image::open(path).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(format!("previa-{name}"), color, egui::TextureOptions::LINEAR))
}

impl Desktop {
    fn configs_path(&self) -> Option<PathBuf> {
        self.local.as_ref().map(|l| l.data_path("projetos-config.json"))
    }

    pub(super) fn project_config(&self, id: &str) -> Config {
        self.of.configs.as_ref().and_then(|c| c.get(id)).cloned().unwrap_or_default()
    }

    /// As configurações do projeto escolhido passam para a tela da conversa nova.
    pub(super) fn apply_project_defaults(&mut self) {
        if self.current.is_some() {
            return;
        }
        let cfg = self.project_config(&self.project);
        if !cfg.cwd.is_empty() && Path::new(&cfg.cwd).is_dir() {
            self.cwd = cfg.cwd.clone();
        }
        if !cfg.target.is_empty() && self.harnesses.iter().any(|h| h.label == cfg.target) {
            self.target = Some(Target::Cli { label: cfg.target.clone() });
        }
        if !cfg.model.is_empty() {
            self.t3.model = cfg.model.clone();
        }
        if !cfg.effort.is_empty() {
            self.t3.effort = cfg.effort.clone();
        }
        if !cfg.account.is_empty() {
            self.ag.account = cfg.account.clone();
        }
        if let Some(mcp) = cfg.mcp {
            self.t3.mcp = mcp;
        }
        if !cfg.verify_command.is_empty() {
            self.t3.new_verify_command = cfg.verify_command.clone();
        }
    }

    pub(super) fn poll_oficina(&mut self, ctx: &egui::Context, now: f64) {
        if self.of.configs.is_none() {
            self.of.configs = Some(self.configs_path().map(|p| crate::projetos::load(&p)).unwrap_or_default());
            self.apply_project_defaults();
        }
        while let Ok(msg) = self.of.rx.try_recv() {
            match msg {
                Msg::Preview(thread, result) => {
                    if self.of.preview.thread != thread {
                        continue;
                    }
                    self.of.preview.busy = false;
                    match result {
                        Ok(shots) => {
                            self.of.preview.textures = shots.iter().filter_map(|(name, path)| load_texture(ctx, name, path)).collect();
                            self.of.preview.note = format!("Atualizado às {}.", crate::local::now_stamp().rsplit(' ').next().unwrap_or(""));
                            self.of.preview.shots = shots;
                        }
                        Err(error) => self.of.preview.note = error,
                    }
                }
                Msg::InteractivePreviewError(thread, error) => {
                    if self.of.preview.thread != thread {
                        self.of.preview = Preview { thread, ..Default::default() };
                    }
                    self.of.preview.note = error;
                    if self.ag.overlay != Some(Overlay::Previa) {
                        self.open_overlay(ctx, Overlay::Previa);
                    }
                }
                Msg::Checks(id, result) => {
                    self.of.checking.remove(&id);
                    self.of.next_check.insert(id.clone(), now + CHECK_EVERY);
                    let Ok((state, checks)) = result else { continue };
                    let Some(index) = self.thread_index(&id) else { continue };
                    let pr = self.threads[index].watch_pr.clone();
                    match ci_outcome(&state, &checks, &self.threads[index].watch_seen) {
                        CiOutcome::Stop(why) => {
                            self.threads[index].watch_pr.clear();
                            self.threads[index].watch_seen.clear();
                            self.note_thread(index, format!("PR {why}: parei de acompanhar a CI ({pr})."));
                        }
                        CiOutcome::Failed(failed) => {
                            let names: Vec<String> = failed.iter().map(|c| c.name.clone()).collect();
                            self.threads[index].watch_seen.extend(names.iter().cloned());
                            self.note_thread(index, format!("A CI falhou em {} ({pr}).", names.join(", ")));
                            if self.threads[index].watch_fix && !self.runs.contains_key(&id) {
                                let (tx, wake, cwd) = (self.of.tx.clone(), ctx.clone(), self.threads[index].cwd.clone());
                                thread::spawn(move || {
                                    let logs = failed.iter().map(|c| crate::gitops::failed_log(Path::new(&cwd), &c.link)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n---\n");
                                    let _ = tx.send(Msg::FixLog(id, failed, logs));
                                    wake.request_repaint();
                                });
                            }
                        }
                        CiOutcome::Passed => {
                            self.threads[index].watch_seen.push("__passou__".into());
                            self.note_thread(index, format!("A CI passou em todas as checagens ({pr})."));
                        }
                        CiOutcome::Nothing => {}
                    }
                }
                Msg::FixLog(id, failed, logs) => {
                    if let Some(index) = self.thread_index(&id)
                        && !self.runs.contains_key(&id)
                    {
                        let prompt = crate::gitops::ci_fix_prompt(&self.threads[index].watch_pr, &failed, &logs);
                        self.note_thread(index, "O Rizoma pediu ao agente a correção da CI.".into());
                        self.dispatch_turn(ctx, index, prompt, Vec::new(), Vec::new());
                    }
                }
                Msg::Issues(result) => {
                    self.of.issues_busy = false;
                    match result {
                        Ok(list) => self.of.issues = Some(list),
                        Err(error) => self.of.note = error,
                    }
                }
                Msg::Issue(result) => {
                    self.of.issues_busy = false;
                    match result {
                        Ok(issue) => {
                            self.close_overlay(ctx);
                            self.new_thread();
                            self.composer = crate::gitops::issue_prompt(&issue);
                            self.notice(format!("Issue #{} no compositor de uma conversa nova. Revise e envie.", issue.number), false);
                        }
                        Err(error) => self.of.note = error,
                    }
                }
                Msg::Review(result) => {
                    self.of.review_busy = false;
                    match result {
                        Ok(review) => self.of.review = Some(review),
                        Err(error) => self.of.note = error,
                    }
                }
                Msg::ReviewAction(result) => {
                    self.of.review_busy = false;
                    self.of.review = None;
                    match result {
                        Ok(text) => self.notice(text, false),
                        Err(error) => self.of.note = error,
                    }
                }
                Msg::Guide(result) => {
                    self.of.guide_busy = false;
                    match result {
                        Ok(stops) => self.of.guide = stops,
                        Err(error) => self.of.note = error,
                    }
                }
            }
            ctx.request_repaint();
        }
        // Acompanhamento da CI das conversas com PR acompanhado.
        let watched: Vec<(String, String, String)> = self.threads.iter().filter(|t| !t.watch_pr.is_empty()).map(|t| (t.id.clone(), t.watch_pr.clone(), t.cwd.clone())).collect();
        for (id, pr, cwd) in watched {
            if self.of.checking.contains(&id) || self.of.next_check.get(&id).is_some_and(|at| now < *at) {
                continue;
            }
            self.of.checking.insert(id.clone());
            let (tx, wake) = (self.of.tx.clone(), ctx.clone());
            thread::spawn(move || {
                let dir = Path::new(&cwd);
                let result = crate::gitops::pr_view(dir, &pr).and_then(|(state, _)| crate::gitops::pr_checks(dir, &pr).map(|checks| (state, checks)));
                let _ = tx.send(Msg::Checks(id, result));
                wake.request_repaint();
            });
        }
        if !self.threads.iter().any(|t| !t.watch_pr.is_empty()) {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(30));
    }

    pub(super) fn note_thread(&mut self, index: usize, text: String) {
        self.threads[index].messages.push(Message { role: Role::Note, text, ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
        self.save_threads();
    }

    // ------------------------------------------------------------------------------------------------------------
    // Configuração por projeto
    // ------------------------------------------------------------------------------------------------------------

    pub(super) fn open_project_settings(&mut self, ctx: &egui::Context, id: &str) {
        let cfg = self.project_config(id);
        let draft = if cfg.verify_command.is_empty() { String::new() } else { serde_json::to_string(&cfg.verify_command).unwrap_or_default() };
        self.of.editing = Some((id.to_owned(), cfg, draft));
        self.of.note.clear();
        self.open_overlay(ctx, Overlay::Projeto);
    }

    pub(super) fn project_body(&mut self, ui: &mut Ui) {
        let Some((id, mut cfg, mut draft)) = self.of.editing.take() else {
            ui.label("Escolha um projeto.");
            return;
        };
        let title = self.projects.iter().find(|p| p.id == id).map(|p| p.title.clone()).unwrap_or_else(|| id.clone());
        ui.label(RichText::new(format!("Vale para as conversas novas de “{title}”. As instruções valem em todo turno das conversas do projeto.")).size(12.5).color(MUTED));
        divider(ui);
        section_title(ui, "Instruções fixas para o agente");
        ui.add(egui::TextEdit::multiline(&mut cfg.instructions).hint_text("Ex.: Use Tailwind e HTML semântico. Textos em pt-BR. Não mexa em /legado.").desired_rows(5).desired_width(f32::INFINITY));
        section_title(ui, "Verificação padrão (array JSON)");
        ui.add(egui::TextEdit::singleline(&mut draft).hint_text("[\"npm\",\"test\"]").desired_width(f32::INFINITY));
        let parsed = crate::verify::parse_command(&draft);
        if let Err(error) = &parsed {
            ui.label(RichText::new(error).size(12.0).color(CORAL));
        }
        divider(ui);
        egui::Grid::new("projeto-grade").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
            ui.label("Destino");
            let clis: Vec<String> = self.harnesses.iter().filter(|h| super::inicio::provider_of(&h.label).is_some()).map(|h| h.label.clone()).collect();
            egui::ComboBox::from_id_salt("projeto-destino").selected_text(if cfg.target.is_empty() { "Sem padrão".to_owned() } else { cfg.target.clone() }).show_ui(ui, |ui| {
                ui.selectable_value(&mut cfg.target, String::new(), "Sem padrão");
                for cli in clis {
                    ui.selectable_value(&mut cfg.target, cli.clone(), cli);
                }
            });
            ui.end_row();
            ui.label("Modelo");
            ui.add(egui::TextEdit::singleline(&mut cfg.model).hint_text("vazio = padrão do CLI (ex.: claude-sonnet-5-5)").desired_width(320.0));
            ui.end_row();
            ui.label("Esforço");
            egui::ComboBox::from_id_salt("projeto-esforco").selected_text(if cfg.effort.is_empty() { "Padrão".to_owned() } else { cfg.effort.clone() }).show_ui(ui, |ui| {
                for e in ["", "low", "medium", "high", "xhigh", "max"] {
                    ui.selectable_value(&mut cfg.effort, e.to_owned(), if e.is_empty() { "Padrão" } else { e });
                }
            });
            ui.end_row();
            ui.label("Conta do Claude");
            egui::ComboBox::from_id_salt("projeto-conta").selected_text(self.ag.accounts.iter().find(|a| a.id == cfg.account).map(|a| a.name.clone()).unwrap_or_else(|| "A escolhida na tela".into())).show_ui(ui, |ui| {
                ui.selectable_value(&mut cfg.account, String::new(), "A escolhida na tela");
                for a in self.ag.accounts.clone() {
                    ui.selectable_value(&mut cfg.account, a.id.clone(), a.name);
                }
            });
            ui.end_row();
            ui.label("MCP do Claude");
            let mut mcp = cfg.mcp.unwrap_or(false);
            if ui.checkbox(&mut mcp, "Carregar os MCP do usuário").changed() {
                cfg.mcp = Some(mcp);
            }
            ui.end_row();
            ui.label("Pasta de trabalho");
            ui.add(egui::TextEdit::singleline(&mut cfg.cwd).hint_text("C:\\caminho\\do\\projeto").desired_width(320.0));
            ui.end_row();
            ui.label("Prévia do site");
            ui.add(egui::TextEdit::singleline(&mut cfg.preview_url).hint_text("vazio = index.html da pasta; ou http://localhost:3000").desired_width(320.0));
            ui.end_row();
        });
        ui.add_space(8.0);
        let mut close = false;
        ui.horizontal(|ui| {
            if parsed.is_ok() && mint_button(ui, Icon::Check, "Salvar").clicked() {
                cfg.verify_command = parsed.clone().unwrap_or_default();
                let path = self.configs_path();
                let configs = self.of.configs.get_or_insert_with(Configs::new);
                configs.insert(id.clone(), cfg.clone());
                match path.map(|p| crate::projetos::save(&p, configs)) {
                    Some(Ok(())) | None => {
                        self.notice(format!("Configuração de “{title}” salva."), false);
                        self.apply_project_defaults();
                        close = true;
                    }
                    Some(Err(error)) => self.of.note = error,
                }
            }
            if !cfg.cwd.is_empty() && !Path::new(&cfg.cwd).is_dir() {
                ui.label(RichText::new("Essa pasta não existe.").size(12.0).color(CORAL));
            }
        });
        if !self.of.note.is_empty() {
            ui.label(RichText::new(&self.of.note).size(12.5).color(CORAL));
        }
        if close {
            self.close_overlay(ui.ctx());
        } else {
            self.of.editing = Some((id, cfg, draft));
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // Prévia do site
    // ------------------------------------------------------------------------------------------------------------

    pub(super) fn open_preview(&mut self, ctx: &egui::Context, index: usize) {
        let thread = self.threads[index].clone();
        let cfg = self.project_config(&thread.project);
        if self.of.preview.thread != thread.id {
            self.of.preview = Preview { thread: thread.id.clone(), ..Default::default() };
        }
        self.open_overlay(ctx, Overlay::Previa);
        let Some(url) = crate::previa::target(Path::new(&thread.cwd), &cfg.preview_url) else {
            self.of.preview.note = crate::previa::MISSING_TARGET.into();
            return;
        };
        let Some(edge) = crate::previa::edge() else {
            self.of.preview.note = "O Microsoft Edge não está instalado; a prévia usa o Edge sem janela.".into();
            return;
        };
        let Some(out) = self.local.as_ref().map(|l| l.data_path("previas").join(&thread.id)) else { return };
        self.of.preview.url = url.clone();
        self.of.preview.busy = true;
        self.of.preview.note.clear();
        let (tx, wake, id) = (self.of.tx.clone(), ctx.clone(), thread.id.clone());
        thread::spawn(move || {
            let result = crate::previa::capture(&edge, &url, &out);
            let _ = tx.send(Msg::Preview(id, result));
            wake.request_repaint();
        });
    }

    pub(super) fn open_interactive_preview(&self, ctx: &egui::Context, index: usize) {
        let thread = &self.threads[index];
        let url = self.project_config(&thread.project).preview_url;
        let (id, cwd) = (thread.id.clone(), thread.cwd.clone());
        let (tx, wake) = (self.of.tx.clone(), ctx.clone());
        thread::spawn(move || {
            if let Err(error) = crate::previa::open_interactive(Path::new(&cwd), &url) {
                let _ = tx.send(Msg::InteractivePreviewError(id, error));
                wake.request_repaint();
            }
        });
    }

    pub(super) fn preview_body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&self.of.preview.url).size(12.5).color(MUTED));
            if !self.of.preview.busy && outline_button(ui, Some(Icon::Refresh), "Atualizar", false).clicked()
                && let Some(index) = self.thread_index(&self.of.preview.thread)
            {
                self.open_preview(&ctx, index);
            }
            if !self.of.preview.url.is_empty() && outline_button(ui, Some(Icon::External), "Abrir no navegador", false).clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(&self.of.preview.url).spawn();
            }
            if !self.of.preview.shots.is_empty() && mint_button(ui, Icon::Clip, "Anexar ao próximo pedido").on_hover_text("As três capturas vão como imagens: o agente vê o layout.").clicked() {
                for (_, path) in &self.of.preview.shots {
                    let p = path.to_string_lossy().into_owned();
                    if !self.ag.images.contains(&p) {
                        self.ag.images.push(p);
                    }
                }
                self.close_overlay(&ctx);
                self.t3.focus_composer = true;
            }
        });
        if self.of.preview.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("O Edge está desenhando a página em celular, tablet e desktop…").size(13.0).color(MUTED));
            });
        }
        if !self.of.preview.note.is_empty() {
            ui.label(RichText::new(&self.of.preview.note).size(12.5).color(if self.of.preview.shots.is_empty() { CORAL } else { TEAL }));
        }
        if self.of.preview.textures.is_empty() {
            return;
        }
        let width = ui.available_width();
        let gap = 12.0;
        let total: f32 = self.of.preview.textures.iter().map(|t| t.size_vec2().x).sum();
        let scale = ((width - gap * 2.0) / total).min(1.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (texture, (name, _)) in self.of.preview.textures.iter().zip(&self.of.preview.shots) {
                ui.vertical(|ui| {
                    ui.label(bold(name, 13.0, INK));
                    let size = texture.size_vec2() * scale;
                    ui.add(egui::Image::new(texture).fit_to_exact_size(size).corner_radius(6));
                });
            }
        });
    }

    // ------------------------------------------------------------------------------------------------------------
    // GitHub depois do PR: acompanhar a CI, issues e guia de revisão (no painel Commit e PR)
    // ------------------------------------------------------------------------------------------------------------

    /// v0.1.0: revisão do PR dentro do app (como o painel de PR do t3code): ler revisões e comentários, aprovar,
    /// integrar (com confirmação) e pedir ao agente que resolva os comentários. Todo `gh` roda fora da janela.
    fn pr_review_section(&mut self, ui: &mut Ui, cwd: &str, index: usize) {
        let ctx = ui.ctx().clone();
        let now = ui.input(|i| i.time);
        let pr = self.ex.git.pr_url.clone();
        divider(ui);
        section_title(ui, "Revisão do PR");
        ui.horizontal(|ui| {
            if !self.of.review_busy && outline_button(ui, Some(Icon::Refresh), "Ver revisão", false).on_hover_text("Lê as revisões e os comentários do PR deste ramo pelo gh.").clicked() {
                self.of.review_busy = true;
                self.of.note.clear();
                let (tx, wake, dir, pr) = (self.of.tx.clone(), ctx.clone(), cwd.to_owned(), pr.clone());
                thread::spawn(move || {
                    let _ = tx.send(Msg::Review(crate::gitops::pr_review(Path::new(&dir), &pr)));
                    wake.request_repaint();
                });
            }
            if self.of.review_busy {
                ui.spinner();
            }
        });
        let Some(review) = self.of.review.clone() else { return };
        let decision = match review.decision.as_str() {
            "APPROVED" => "aprovado",
            "CHANGES_REQUESTED" => "com mudanças pedidas",
            "REVIEW_REQUIRED" => "aguardando revisão",
            _ => "sem decisão",
        };
        let merge_note = match review.mergeable.as_str() {
            "CONFLICTING" => " · tem conflito com a base",
            "MERGEABLE" => " · pode integrar",
            _ => "",
        };
        ui.label(RichText::new(format!("#{} {} · {decision}{merge_note}", review.number, review.title)).size(13.0));
        egui::ScrollArea::vertical().id_salt("revisao-pr").max_height(180.0).show(ui, |ui| {
            if review.notes.is_empty() {
                ui.label(RichText::new("Nenhum comentário de revisão.").size(12.5).color(MUTED));
            }
            for note in &review.notes {
                let place = match (note.path.is_empty(), note.line) {
                    (false, Some(l)) => format!(" · {}:{l}", note.path),
                    (false, None) => format!(" · {}", note.path),
                    _ => String::new(),
                };
                let tag = match note.state.as_str() {
                    "CHANGES_REQUESTED" => " · pediu mudanças",
                    "APPROVED" => " · aprovou",
                    _ => "",
                };
                ui.label(RichText::new(format!("{}{tag}{place}", note.author)).size(12.0).color(TEAL));
                if !note.body.trim().is_empty() {
                    ui.label(RichText::new(note.body.trim().chars().take(600).collect::<String>()).size(12.5));
                }
                ui.add_space(3.0);
            }
        });
        if review.state != "OPEN" {
            return;
        }
        let pr_ref = review.number.to_string();
        ui.horizontal_wrapped(|ui| {
            let busy = self.of.review_busy || self.runs.contains_key(&self.threads[index].id);
            let points = review.open_points();
            if points > 0 && !busy && mint_button(ui, Icon::Bolt, &format!("Pedir ao agente: resolver {points} ponto(s)")).clicked() {
                let prompt = crate::gitops::review_fix_prompt(&review);
                self.note_thread(index, format!("O Rizoma pediu ao agente que resolva a revisão do PR #{}.", review.number));
                self.dispatch_turn(&ctx, index, prompt, Vec::new(), Vec::new());
            }
            if !busy && outline_button(ui, Some(Icon::Check), "Aprovar", false).clicked() {
                self.of.review_busy = true;
                let (tx, wake, dir, pr) = (self.of.tx.clone(), ctx.clone(), cwd.to_owned(), pr_ref.clone());
                thread::spawn(move || {
                    let _ = tx.send(Msg::ReviewAction(crate::gitops::approve_pr(Path::new(&dir), &pr, "")));
                    wake.request_repaint();
                });
            }
            let armed = now < self.of.merge_armed_until;
            let label = if armed { "Confirmar: integrar (squash)" } else { "Integrar" };
            if !busy && review.mergeable != "CONFLICTING" && outline_button(ui, Some(Icon::Branch), label, armed).on_hover_text("Integra o PR na base com squash, pelo gh. Pede um segundo clique em até 5 s.").clicked() {
                if armed {
                    self.of.merge_armed_until = 0.0;
                    self.of.review_busy = true;
                    let (tx, wake, dir, pr) = (self.of.tx.clone(), ctx.clone(), cwd.to_owned(), pr_ref.clone());
                    thread::spawn(move || {
                        let _ = tx.send(Msg::ReviewAction(crate::gitops::merge_pr(Path::new(&dir), &pr, "squash")));
                        wake.request_repaint();
                    });
                } else {
                    self.of.merge_armed_until = now + 5.0;
                    ctx.request_repaint_after(std::time::Duration::from_secs(5));
                }
            }
        });
    }

    pub(super) fn github_section(&mut self, ui: &mut Ui, has_gh: bool, base: &str) {
        let ctx = ui.ctx().clone();
        let Some(index) = self.thread_index(&self.ex.git.thread) else { return };
        if !has_gh {
            return;
        }
        let cwd = self.threads[index].cwd.clone();
        divider(ui);
        section_title(ui, "Acompanhar a CI");
        let watching = !self.threads[index].watch_pr.is_empty();
        if watching {
            ui.label(RichText::new(format!("Acompanhando {} a cada 2 minutos.", self.threads[index].watch_pr)).size(12.5).color(TEAL));
            let mut fix = self.threads[index].watch_fix;
            if ui.checkbox(&mut fix, "Quando falhar, pedir a correção ao agente sozinho").changed() {
                self.threads[index].watch_fix = fix;
                self.save_threads();
            }
            if ui.small_button("Parar de acompanhar").clicked() {
                self.threads[index].watch_pr.clear();
                self.threads[index].watch_seen.clear();
                self.save_threads();
            }
        } else {
            let pr = self.ex.git.pr_url.clone();
            ui.horizontal(|ui| {
                ui.label(RichText::new(if pr.is_empty() { "Usa o PR do ramo atual." } else { "Usa o PR que você acabou de abrir." }).size(12.5).color(MUTED));
                if outline_button(ui, Some(Icon::Eye), "Acompanhar o PR", false).on_hover_text("Confere a CI a cada 2 minutos e avisa na conversa quando falhar ou passar; para quando o PR fechar.").clicked() {
                    let pr = if pr.is_empty() { crate::gitops::pr_view(Path::new(&cwd), "").map(|(_, url)| url).unwrap_or_default() } else { pr };
                    if pr.is_empty() {
                        self.of.note = "Este ramo não tem PR aberto.".into();
                    } else {
                        self.threads[index].watch_pr = pr;
                        self.threads[index].watch_seen.clear();
                        self.of.next_check.remove(&self.threads[index].id);
                        self.save_threads();
                    }
                }
            });
        }
        self.pr_review_section(ui, &cwd, index);
        divider(ui);
        section_title(ui, "Issues abertas");
        ui.horizontal(|ui| {
            if !self.of.issues_busy && outline_button(ui, Some(Icon::Refresh), "Carregar issues", false).clicked() {
                self.of.issues_busy = true;
                let (tx, wake, dir) = (self.of.tx.clone(), ctx.clone(), cwd.clone());
                thread::spawn(move || {
                    let _ = tx.send(Msg::Issues(crate::gitops::issues(Path::new(&dir))));
                    wake.request_repaint();
                });
            }
            if self.of.issues_busy {
                ui.spinner();
            }
        });
        if let Some(list) = self.of.issues.clone() {
            if list.is_empty() {
                ui.label(RichText::new("Nenhuma issue aberta.").size(12.5).color(MUTED));
            }
            egui::ScrollArea::vertical().id_salt("issues").max_height(150.0).show(ui, |ui| {
                for issue in list {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("#{}", issue.number)).size(12.5).color(TEAL));
                        ui.label(RichText::new(&issue.title).size(13.0));
                        if ui.small_button("Trabalhar nesta").clicked() && !self.of.issues_busy {
                            self.of.issues_busy = true;
                            let (tx, wake, dir, n) = (self.of.tx.clone(), ctx.clone(), cwd.clone(), issue.number);
                            thread::spawn(move || {
                                let _ = tx.send(Msg::Issue(crate::gitops::issue(Path::new(&dir), n)));
                                wake.request_repaint();
                            });
                        }
                    });
                }
            });
        }
        divider(ui);
        section_title(ui, "Guia de revisão");
        ui.horizontal(|ui| {
            if !self.of.guide_busy && self.claude_exe().is_some() && outline_button(ui, Some(Icon::Bolt), "Montar o guia", false).on_hover_text(format!("O Haiku lê o diff contra {base} e monta paradas em ordem de leitura, com os pontos que pedem seu julgamento.")).clicked() {
                self.of.guide_busy = true;
                self.of.guide.clear();
                let Some(exe) = self.claude_exe() else { return };
                let env: Vec<(String, String)> = self.current_account().env().into_iter().collect();
                let title = self.threads[index].title.clone();
                let (tx, wake, dir, base) = (self.of.tx.clone(), ctx.clone(), cwd.clone(), base.to_owned());
                thread::spawn(move || {
                    let result = crate::gitops::pr_inputs(Path::new(&dir), &base).and_then(|(commits, stat, patch)| {
                        let prompt = crate::textgen::review_prompt(&title, &base, &commits, &stat, &patch);
                        let (value, _) = crate::textgen::run(&exe, &env, crate::textgen::MODEL, crate::textgen::REVIEW_SCHEMA, &prompt, None)?;
                        Ok(value["stops"].as_array().cloned().unwrap_or_default().iter().map(|s| Stop {
                            title: s["title"].as_str().unwrap_or_default().to_owned(),
                            summary: s["summary"].as_str().unwrap_or_default().to_owned(),
                            attention: s["attention"].as_str().unwrap_or_default().to_owned(),
                            files: s["files"].as_array().map(|f| f.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default(),
                        }).collect())
                    });
                    let _ = tx.send(Msg::Guide(result));
                    wake.request_repaint();
                });
            }
            if self.of.guide_busy {
                ui.spinner();
                ui.label(RichText::new("Montando o guia…").size(12.5).color(MUTED));
            }
        });
        for (i, stop) in self.of.guide.iter().enumerate() {
            ui.label(bold(format!("{}. {}", i + 1, stop.title), 14.0, INK));
            ui.label(RichText::new(&stop.summary).size(13.0));
            if !stop.attention.trim().is_empty() {
                ui.label(RichText::new(format!("Para você decidir: {}", stop.attention)).size(12.5).color(AMBER));
            }
            if !stop.files.is_empty() {
                ui.label(RichText::new(stop.files.join(" · ")).size(11.5).color(MUTED));
            }
            ui.add_space(4.0);
        }
        if !self.of.note.is_empty() {
            ui.label(RichText::new(&self.of.note).size(12.5).color(CORAL));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, bucket: &str) -> Check {
        Check { name: name.into(), bucket: bucket.into(), link: String::new() }
    }

    #[test]
    fn ci_avisa_cada_falha_uma_vez_e_para_quando_o_pr_fecha() {
        assert_eq!(ci_outcome("MERGED", &[], &[]), CiOutcome::Stop("integrado".into()));
        assert_eq!(ci_outcome("CLOSED", &[check("t", "fail")], &[]), CiOutcome::Stop("fechado".into()));
        let checks = [check("testes", "fail"), check("lint", "pass"), check("deploy", "pending")];
        assert_eq!(ci_outcome("OPEN", &checks, &[]), CiOutcome::Failed(vec![check("testes", "fail")]));
        assert_eq!(ci_outcome("OPEN", &checks, &["testes".into()]), CiOutcome::Nothing, "a mesma falha não avisa de novo");
        let ok = [check("testes", "pass"), check("lint", "skipping")];
        assert_eq!(ci_outcome("OPEN", &ok, &["testes".into()]), CiOutcome::Passed);
        assert_eq!(ci_outcome("OPEN", &ok, &["__passou__".into()]), CiOutcome::Nothing, "passou avisa uma vez");
        assert_eq!(ci_outcome("OPEN", &[check("x", "pending")], &[]), CiOutcome::Nothing);
        assert_eq!(ci_outcome("OPEN", &[], &[]), CiOutcome::Nothing, "sem checagens ainda");
    }
}
