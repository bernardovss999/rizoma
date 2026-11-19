//! v0.0.10: títulos de conversa por IA, commit e PR pelo painel, histórico de uso em matriz (conta × modelo ×
//! máquina × entrada) e o Claude pré-aquecido enquanto a pessoa digita.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (https://github.com/pingdotgg/t3code): a ideia
//! do título gerado depois do primeiro pedido (`textGeneration`), as ações de Git da conversa (`GitManager.ts`,
//! `docs/user/source-control.md`) e a tela de uso com períodos, máquinas, quebra por modelo, tipo de token, economia
//! de cache e custo por milhão (`docs/user/usage.md`). A lógica sem interface fica em `textgen`, `gitops` e `ledger`.

use super::agentico::{Overlay, ago, divider, mint_button, outline_button, section_title};
use super::icones::Icon;
use super::*;
use crate::ledger::{self, Prices, Row};
use crate::threads::{self, Message, Role};
use crate::t3::limits::{self, Window};
use crate::{gitops, textgen};
use eframe::egui::{Id, Popup, RectAlign};

/// Os períodos da matriz, como no t3code (24 h, 7, 30 e 90 dias).
/// Largura útil dos cartões de totais do Uso.
const STAT_CARD_WIDTH: f32 = 168.0;

pub(super) const PERIODS: [(i64, &str); 4] = [(1, "24 h"), (7, "7 dias"), (30, "30 dias"), (90, "90 dias")];

pub(super) enum Job {
    GitStatus(String, std::result::Result<gitops::Status, String>),
    GitMessage(std::result::Result<textgen::Commit, String>),
    GitPr(std::result::Result<(String, String), String>),
    GitDone(&'static str, std::result::Result<String, String>),
    History(std::result::Result<(Vec<Row>, u64), String>, Prices, f64),
}

#[derive(Default)]
pub(super) struct GitPanel {
    pub cwd: String,
    pub thread: String,
    status: Option<gitops::Status>,
    subject: String,
    body: String,
    branch: String,
    pr_title: String,
    pr_body: String,
    busy: Option<&'static str>,
    note: String,
    error: bool,
    pub(super) pr_url: String,
}

pub(super) struct Extras {
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<Job>,
    pub git: GitPanel,
    rows: Vec<Row>,
    prices: Prices,
    loading: bool,
    loaded_at: Option<f64>,
    note: String,
    read: u64,
    scan_secs: f64,
    pub period: usize,
    pub host: String,
    picked: Option<String>,
    share_edit: Option<String>,
    /// Versão dos dados (linhas e preços): sobe a cada leitura nova; chave da memória da matriz.
    data_gen: u64,
    /// Matrizes já calculadas por (período, máquina, versão dos dados, dia): o Uso não varre o histórico por quadro.
    matrices: std::cell::RefCell<Vec<((usize, String, u64, String), ledger::Matrix)>>,
    /// Quantas vezes a matriz foi mesmo calculada (os testes conferem).
    pub matrix_runs: std::cell::Cell<usize>,
}

impl Default for Extras {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            git: GitPanel::default(),
            rows: Vec::new(),
            prices: Prices::default(),
            loading: false,
            loaded_at: None,
            note: String::new(),
            read: 0,
            scan_secs: 0.0,
            period: 1,
            host: String::new(),
            picked: None,
            share_edit: None,
            data_gen: 0,
            matrices: Default::default(),
            matrix_runs: Default::default(),
        }
    }
}

fn money(v: f64) -> String {
    if v >= 100.0 { format!("US$ {v:.0}") } else if v >= 1.0 { format!("US$ {v:.2}") } else { format!("US$ {v:.3}") }
}

/// O primeiro pedido de uma thread, sem os contextos anexados.
pub(super) fn first_request(thread: &threads::Thread) -> Option<String> {
    let text = &thread.messages.iter().find(|m| m.role == Role::User)?.text;
    Some(text.split("\n\n[Contexto:").next().unwrap_or(text).split("\n\n[Imagem:").next().unwrap_or(text).to_owned())
}

/// O título gerado só substitui o título automático: se a pessoa renomeou, fica o dela.
pub(super) fn accept_title(thread: &threads::Thread, generated: &str) -> bool {
    if thread.titled || generated.trim().is_empty() {
        return false;
    }
    match first_request(thread) {
        Some(first) => thread.title == threads::title_from(&first),
        None => true,
    }
}

impl Desktop {
    // ------------------------------------------------------------------------------------------------------------
    // Ciclo: resultados em segundo plano e pré-aquecimento
    // ------------------------------------------------------------------------------------------------------------

    pub(super) fn poll_extras(&mut self, ctx: &egui::Context, now: f64) {
        let mut got = Vec::new();
        while let Ok(job) = self.ex.rx.try_recv() {
            got.push(job);
        }
        for job in got {
            match job {
                Job::GitStatus(cwd, result) => {
                    if cwd == self.ex.git.cwd {
                        self.ex.git.busy = None;
                        match result {
                            Ok(status) => self.ex.git.status = Some(status),
                            Err(error) => {
                                self.ex.git.status = None;
                                self.ex.git.note = error;
                                self.ex.git.error = true;
                            }
                        }
                    }
                }
                Job::GitMessage(result) => {
                    self.ex.git.busy = None;
                    match result {
                        Ok(commit) => {
                            self.ex.git.subject = commit.subject;
                            self.ex.git.body = commit.body;
                            if self.ex.git.branch.is_empty() {
                                self.ex.git.branch = commit.branch;
                            }
                            self.ex.git.note = "Mensagem montada a partir das mudanças. Revise antes do commit.".into();
                            self.ex.git.error = false;
                        }
                        Err(error) => {
                            self.ex.git.note = error;
                            self.ex.git.error = true;
                        }
                    }
                    self.refresh_git_status(ctx);
                }
                Job::GitPr(result) => {
                    self.ex.git.busy = None;
                    match result {
                        Ok((title, body)) => {
                            self.ex.git.pr_title = title;
                            self.ex.git.pr_body = body;
                            self.ex.git.note = "Título e descrição do PR prontos. Revise e clique em Abrir o PR.".into();
                            self.ex.git.error = false;
                        }
                        Err(error) => {
                            self.ex.git.note = error;
                            self.ex.git.error = true;
                        }
                    }
                }
                Job::GitDone(what, result) => {
                    self.ex.git.busy = None;
                    match result {
                        Ok(detail) => {
                            self.ex.git.error = false;
                            self.ex.git.note = match what {
                                "commit" => {
                                    self.ex.git.subject.clear();
                                    self.ex.git.body.clear();
                                    format!("Commit {detail} feito.")
                                }
                                "push" => "Enviado ao GitHub.".into(),
                                "branch" => format!("Agora no ramo {detail}."),
                                "pr" => {
                                    self.ex.git.pr_url = detail.clone();
                                    format!("PR aberto: {detail}")
                                }
                                _ => detail,
                            };
                            if what == "pr" || what == "commit" {
                                self.note_in_thread(&self.ex.git.thread.clone(), &self.ex.git.note.clone());
                            }
                        }
                        Err(error) => {
                            self.ex.git.note = error;
                            self.ex.git.error = true;
                        }
                    }
                    self.refresh_git_status(ctx);
                }
                Job::History(result, prices, secs) => {
                    self.ex.loading = false;
                    self.ex.loaded_at = Some(now);
                    self.ex.scan_secs = secs;
                    self.ex.data_gen += 1;
                    if !prices.is_empty() {
                        self.ex.prices = prices;
                    }
                    self.apply_custom_prices();
                    match result {
                        Ok((rows, read)) => {
                            self.ex.rows = rows;
                            self.ex.read = read;
                            self.ex.note.clear();
                        }
                        Err(error) => self.ex.note = error,
                    }
                }
            }
            ctx.request_repaint();
        }
        let _ = now;
    }

    fn note_in_thread(&mut self, id: &str, text: &str) {
        if let Some(thread) = self.threads.iter_mut().find(|t| t.id == id) {
            thread.messages.push(Message { role: Role::Note, text: text.to_owned(), ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
            self.save_threads();
        }
    }

    /// Ao abrir: reencontra os turnos que seguiram no executor com o app fechado e os reproduz desde o começo.
    pub(super) fn reattach_runs(&mut self, ctx: &egui::Context) {
        if let Some(local) = &self.local {
            crate::runner::cleanup(&local.data_path("turnos"));
        }
        let now = ctx.input(|i| i.time);
        for index in 0..self.threads.len() {
            let id = self.threads[index].id.clone();
            let Some(message) = self.threads[index].messages.last_mut() else { continue };
            if message.role != Role::Agent || message.ok.is_some() || message.run_dir.is_empty() || self.runs.contains_key(&id) {
                continue;
            }
            let dir = PathBuf::from(&message.run_dir);
            message.reset_progress();
            let wake = ctx.clone();
            let session = crate::runner::attach(&dir, move || wake.request_repaint());
            let (_, idle) = mpsc::channel();
            self.runs.insert(id, super::Run { events: idle, session: Some(session), started: now, restart_queue: false, pause_queue: false, verifying: false });
        }
    }

    /// Passa a conversa para outro agente: a próxima mensagem leva a seleção do histórico (`handoff`). A sessão do
    /// provedor anterior não é retomada; modelo e esforço voltam ao padrão do novo destino.
    pub(super) fn handoff_to(&mut self, index: usize, target: crate::threads::Target) {
        let id = self.threads[index].id.clone();
        if self.runs.contains_key(&id) {
            self.notice("Espere o turno atual terminar para passar a conversa.", true);
            return;
        }
        if self.threads[index].target == target {
            return;
        }
        let from = self.threads[index].target.label().to_owned();
        let to = target.label().to_owned();
        let text = crate::handoff::build(&self.threads[index], &from, &to, crate::handoff::BUDGET);
        let thread = &mut self.threads[index];
        thread.target = target;
        thread.session = None;
        thread.model.clear();
        thread.effort.clear();
        thread.account.clear();
        if !text.is_empty() {
            thread.notice_next = if thread.notice_next.is_empty() { text } else { format!("{}\n\n{text}", thread.notice_next) };
        }
        thread.messages.push(Message {
            role: Role::Note,
            text: format!("Conversa passada de {from} para {to}. A próxima mensagem leva o pedido original e as mensagens recentes."),
            ok: Some(true),
            at: crate::local::now_stamp(),
            ..Default::default()
        });
        self.t3.model.clear();
        self.t3.effort.clear();
        self.save_threads();
        self.t3.focus_composer = true;
    }
    // ------------------------------------------------------------------------------------------------------------
    // Bifurcar, fixar e arquivar
    // ------------------------------------------------------------------------------------------------------------

    /// Bifurca a conversa `index` a partir da mensagem `at` e abre a nova (`Thread::fork_at`).
    pub(super) fn fork_thread(&mut self, index: usize, at: usize) {
        let id = format!("t{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(), std::process::id());
        let Some(fork) = self.threads[index].fork_at(at, id.clone(), &crate::local::now_stamp()) else {
            self.notice("Espere o turno terminar para bifurcar a conversa.", true);
            return;
        };
        self.threads.push(fork);
        self.current = Some(id);
        self.save_threads();
        self.t3.focus_composer = true;
        self.notice("Conversa bifurcada. A original continua como estava.", false);
    }

    /// Fixa, desafixa, arquiva ou desarquiva a conversa `id` (`fixar`, `desafixar`, `arquivar`, `desarquivar`).
    pub(super) fn mark_thread(&mut self, id: &str, what: &str) {
        let Some(thread) = self.threads.iter_mut().find(|t| t.id == id) else { return };
        match what {
            "fixar" => thread.pinned = true,
            "desafixar" => thread.pinned = false,
            "arquivar" => {
                thread.archived = true;
                thread.pinned = false;
            }
            "desarquivar" => thread.archived = false,
            _ => return,
        }
        if what == "arquivar" && self.current.as_deref() == Some(id) {
            self.current = None;
        }
        self.save_threads();
    }

    // ------------------------------------------------------------------------------------------------------------
    // Título por código
    // ------------------------------------------------------------------------------------------------------------

    /// Dá à thread o título tirado do primeiro pedido (`textgen::derive_title`), sem IA nem espera: é uma função pura.
    pub(super) fn request_title(&mut self, _ctx: &egui::Context, index: usize, message: &str) {
        if self.threads[index].titled || message.trim().chars().count() < 12 {
            return;
        }
        if let Some(title) = textgen::derive_title(message)
            && accept_title(&self.threads[index], &title)
        {
            self.threads[index].title = title;
            self.threads[index].titled = true;
            self.save_threads();
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // Commit e PR
    // ------------------------------------------------------------------------------------------------------------

    pub(super) fn open_git(&mut self, ctx: &egui::Context, index: usize) {
        let cwd = self.threads[index].cwd.clone();
        if self.ex.git.cwd != cwd {
            self.ex.git = GitPanel { cwd, ..Default::default() };
        }
        self.ex.git.thread = self.threads[index].id.clone();
        self.ex.git.note.clear();
        self.ex.git.pr_url.clear();
        self.refresh_git_status(ctx);
        self.open_overlay(ctx, Overlay::Git);
    }

    fn refresh_git_status(&mut self, ctx: &egui::Context) {
        let cwd = self.ex.git.cwd.clone();
        if cwd.is_empty() {
            return;
        }
        let (tx, wake) = (self.ex.tx.clone(), ctx.clone());
        thread::spawn(move || {
            let status = gitops::status(std::path::Path::new(&cwd));
            let _ = tx.send(Job::GitStatus(cwd, status));
            wake.request_repaint();
        });
    }

    fn git_job(&mut self, ctx: &egui::Context, busy: &'static str, job: impl FnOnce(&std::path::Path) -> Job + Send + 'static) {
        if self.ex.git.busy.is_some() {
            return;
        }
        self.ex.git.busy = Some(busy);
        self.ex.git.note.clear();
        let (tx, wake, cwd) = (self.ex.tx.clone(), ctx.clone(), self.ex.git.cwd.clone());
        thread::spawn(move || {
            let _ = tx.send(job(std::path::Path::new(&cwd)));
            wake.request_repaint();
        });
    }

    /// O corpo da janela "Commit e PR".
    pub(super) fn git_body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(status) = self.ex.git.status.clone() else {
            if self.ex.git.busy.is_some() || self.ex.git.note.is_empty() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Lendo o Git da pasta…").size(14.0).color(c_muted()));
                });
            } else {
                ui.label(RichText::new(&self.ex.git.note).size(14.0).color(CORAL));
            }
            return;
        };
        let branch = status.branch.clone().unwrap_or_else(|| "(HEAD destacado)".into());
        section_title(ui, "Ramo");
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(&branch, 16.0, c_ink()));
            if let Some(up) = &status.upstream {
                ui.label(RichText::new(format!("→ {up} · {} à frente · {} atrás", status.ahead, status.behind)).size(13.0).color(c_muted()));
            } else {
                ui.label(RichText::new("sem ramo remoto ainda").size(13.0).color(c_muted()));
            }
            if status.on_default() {
                ui.label(RichText::new("· ramo principal").size(13.0).color(AMBER));
            }
        });
        divider(ui);
        section_title(ui, &format!("Alterações ({})", status.changed.len()));
        if status.changed.is_empty() {
            ui.label(RichText::new("Nada para commit.").size(13.5).color(c_muted()));
        } else {
            egui::ScrollArea::vertical().id_salt("git-alteracoes").max_height(110.0).show(ui, |ui| {
                for (code, path) in status.changed.iter().take(200) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{code:>2}")).monospace().size(12.5).color(TEAL));
                        ui.label(RichText::new(path).size(13.0).color(c_ink()));
                    });
                }
            });
        }
        divider(ui);
        section_title(ui, "Mensagem do commit");
        ui.add(egui::TextEdit::singleline(&mut self.ex.git.subject).margin(Margin::symmetric(10, 7)).hint_text("Assunto (imperativo, até 72 caracteres)").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::multiline(&mut self.ex.git.body).hint_text("Detalhes (opcional)").desired_rows(3).desired_width(f32::INFINITY));
        let busy = self.ex.git.busy;
        ui.horizontal_wrapped(|ui| {
            if outline_button(ui, Some(Icon::Bolt), "Sugerir mensagem", false).on_hover_text("Monta a mensagem a partir dos arquivos que mudaram e das linhas somadas e removidas (tudo é preparado com git add -A). Sem IA: você revisa antes do commit.").clicked() && busy.is_none() && !status.changed.is_empty() {
                let branch = status.branch.clone();
                let hint = self.threads.iter().find(|t| t.id == self.ex.git.thread).and_then(first_request).unwrap_or_default();
                self.git_job(&ctx, "Montando a mensagem…", move |cwd| {
                    let result = gitops::stage_all(cwd).and_then(|_| gitops::staged_numstat(cwd)).map(|changes| textgen::commit_message(branch.as_deref(), &changes, &hint));
                    Job::GitMessage(result)
                });
            }
            let ready = !self.ex.git.subject.trim().is_empty() && !status.changed.is_empty();
            if ready && mint_button(ui, Icon::Check, "Commit").clicked() && busy.is_none() {
                let (subject, body) = (self.ex.git.subject.clone(), self.ex.git.body.clone());
                self.git_job(&ctx, "Fazendo o commit…", move |cwd| {
                    Job::GitDone("commit", gitops::stage_all(cwd).and_then(|_| gitops::commit(cwd, &subject, &body)))
                });
            }
            if ready && status.has_remote && outline_button(ui, Some(Icon::Send), "Commit e push", false).clicked() && busy.is_none() {
                let (subject, body, st) = (self.ex.git.subject.clone(), self.ex.git.body.clone(), status.clone());
                self.git_job(&ctx, "Commit e push…", move |cwd| {
                    let result = gitops::stage_all(cwd)
                        .and_then(|_| gitops::commit(cwd, &subject, &body))
                        .and_then(|sha| gitops::push(cwd, &st).map(|_| format!("{sha} enviado")));
                    Job::GitDone("push", result)
                });
            }
        });
        if status.has_remote && status.changed.is_empty() && status.upstream.is_some() && status.ahead > 0 {
            if outline_button(ui, Some(Icon::Send), &format!("Enviar {} commit(s)", status.ahead), false).clicked() && busy.is_none() {
                let st = status.clone();
                self.git_job(&ctx, "Enviando…", move |cwd| Job::GitDone("push", gitops::push(cwd, &st)));
            }
        }
        divider(ui);
        section_title(ui, "Pull request");
        if !status.has_remote || !status.gh {
            ui.label(RichText::new(if !status.has_remote { "Sem o remoto origin: o PR fica indisponível." } else { "Instale e entre no GitHub CLI (gh) para abrir PR por aqui." }).size(13.0).color(c_muted()));
        } else {
            let base = status.default_branch.clone().unwrap_or_else(|| "main".into());
            if status.on_default() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("O PR precisa de um ramo próprio:").size(13.0).color(c_muted()));
                    ui.add(egui::TextEdit::singleline(&mut self.ex.git.branch).margin(Margin::symmetric(10, 7)).hint_text("feat/nome-curto").desired_width(220.0));
                    if outline_button(ui, Some(Icon::Branch), "Criar ramo", false).clicked() && busy.is_none() && !self.ex.git.branch.trim().is_empty() {
                        let name = format!("rizoma/{}", gitops::sanitize_branch(&self.ex.git.branch));
                        let name = if self.ex.git.branch.contains('/') { gitops::sanitize_branch(&self.ex.git.branch) } else { name };
                        self.git_job(&ctx, "Criando o ramo…", move |cwd| Job::GitDone("branch", gitops::new_branch(cwd, &name)));
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    if outline_button(ui, Some(Icon::Bolt), "Sugerir título e descrição", false).on_hover_text(format!("Monta título e descrição a partir dos commits contra {base}, dos arquivos que mudaram e do pedido desta conversa. Sem IA: você revisa antes de abrir o PR.")).clicked() && busy.is_none() {
                        let head = status.branch.clone().unwrap_or_default();
                        let request = self.threads.iter().find(|t| t.id == self.ex.git.thread).and_then(first_request).unwrap_or_default();
                        let base2 = base.clone();
                        self.git_job(&ctx, "Montando o PR…", move |cwd| {
                            let result = gitops::pr_commits(cwd, &base2).and_then(|commits| {
                                let changes = gitops::pr_numstat(cwd, &base2)?;
                                Ok(textgen::pr_content(&base2, &head, &commits, &changes, &request))
                            });
                            Job::GitPr(result)
                        });
                    }
                    ui.label(RichText::new(format!("base: {base}")).size(12.5).color(c_muted()));
                });
                ui.add(egui::TextEdit::singleline(&mut self.ex.git.pr_title).margin(Margin::symmetric(10, 7)).hint_text("Título do PR").desired_width(f32::INFINITY));
                ui.add(egui::TextEdit::multiline(&mut self.ex.git.pr_body).hint_text("## Summary\n- …\n\n## Testing\n- …").desired_rows(5).desired_width(f32::INFINITY));
                let ready = !self.ex.git.pr_title.trim().is_empty() && status.changed.is_empty();
                ui.horizontal(|ui| {
                    if ready && mint_button(ui, Icon::External, "Abrir o PR").on_hover_text("Envia o ramo (push) e abre o PR no GitHub com este texto.").clicked() && busy.is_none() {
                        let (title, body, st, base) = (self.ex.git.pr_title.clone(), self.ex.git.pr_body.clone(), status.clone(), base.clone());
                        self.git_job(&ctx, "Abrindo o PR…", move |cwd| {
                            let result = gitops::push(cwd, &st).and_then(|_| gitops::create_pr(cwd, &base, &title, &body));
                            Job::GitDone("pr", result)
                        });
                    }
                    if !status.changed.is_empty() {
                        ui.label(RichText::new("Faça o commit das alterações antes do PR.").size(12.5).color(c_muted()));
                    }
                });
            }
        }
        let base = status.default_branch.clone().unwrap_or_else(|| "main".into());
        self.github_section(ui, status.gh && status.has_remote, &base);
        if !self.ex.git.pr_url.is_empty() {
            let url = self.ex.git.pr_url.clone();
            if ui.link(RichText::new(&url).size(13.5)).clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(&url).spawn();
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if let Some(what) = self.ex.git.busy {
                ui.spinner();
                ui.label(RichText::new(what).size(13.0).color(c_muted()));
            } else if !self.ex.git.note.is_empty() {
                ui.label(RichText::new(&self.ex.git.note).size(13.0).color(if self.ex.git.error { CORAL } else { TEAL }));
            }
        });
    }

    // ------------------------------------------------------------------------------------------------------------
    // Histórico de uso em matriz
    // ------------------------------------------------------------------------------------------------------------

    /// Põe os preços personalizados das Configurações por cima da tabela.
    pub(super) fn apply_custom_prices(&mut self) {
        for (model, [input, output]) in self.padroes().prices {
            self.ex.prices.set_custom(&model, input, output);
        }
    }

    pub(super) fn refresh_history(&mut self, ctx: &egui::Context, force: bool) {
        if self.ex.loading {
            return;
        }
        let now = ctx.input(|i| i.time);
        if !force && self.ex.loaded_at.is_some_and(|at| now - at < 120.0) {
            return;
        }
        let Some(local) = &self.local else { return };
        let data = local.data_path("");
        let accounts = self.ag.accounts.clone();
        self.ex.loading = true;
        let (tx, wake) = (self.ex.tx.clone(), ctx.clone());
        thread::spawn(move || {
            let started = std::time::Instant::now();
            let share = ledger::share_dir(&data);
            let result = ledger::refresh(&data, &share, &accounts, &mut |_, _| {});
            let prices = ledger::prices(&data);
            let _ = tx.send(Job::History(result, prices, started.elapsed().as_secs_f64()));
            wake.request_repaint();
        });
    }

    fn history_matrix(&self) -> ledger::Matrix {
        let days = PERIODS[self.ex.period.min(PERIODS.len() - 1)].0;
        let today = ledger::local_day(threads::now_ms() as i64, ledger::local_offset_secs());
        let key = (self.ex.period, self.ex.host.clone(), self.ex.data_gen, today.clone());
        if let Some((_, m)) = self.ex.matrices.borrow().iter().find(|(k, _)| *k == key) {
            return m.clone();
        }
        self.ex.matrix_runs.set(self.ex.matrix_runs.get() + 1);
        let m = ledger::matrix(&self.ex.rows, &ledger::day_minus(&today, days - 1), &self.ex.host, &self.ex.prices);
        let mut cache = self.ex.matrices.borrow_mut();
        if cache.len() >= 6 {
            cache.remove(0);
        }
        cache.push((key, m.clone()));
        m
    }

    /// O resumo curto no Uso do Início: custo, tokens, cache e a divisão headless × interativo dos últimos 7 dias.
    pub(super) fn history_compact(&mut self, ui: &mut Ui) {
        self.refresh_history(&ui.ctx().clone(), false);
        section_title(ui, "Histórico (7 dias, todas as contas)");
        if self.ex.rows.is_empty() {
            ui.horizontal(|ui| {
                if self.ex.loading {
                    ui.spinner();
                }
                ui.label(RichText::new(if self.ex.loading { "Lendo as transcrições…" } else { "Sem histórico lido ainda." }).size(13.0).color(c_muted()));
            });
            return;
        }
        let saved = self.ex.period;
        self.ex.period = 1;
        let m = self.history_matrix();
        self.ex.period = saved;
        let (cost, _) = ledger::matrix_cost(&m, &self.ex.prices);
        ui.label(RichText::new(format!("{} equivalentes de API · {} tokens · {:.0}% da entrada no cache", money(cost), fontes::human_tokens(m.total.total()), m.total.cache_hit() * 100.0)).size(13.5).color(c_ink()));
        for (surface, tokens) in &m.by_surface {
            let c = m.surface_cost.get(surface).copied().unwrap_or(0.0);
            ui.label(RichText::new(format!("{surface}: {} · {} pedidos", money(c), tokens.requests)).size(12.5).color(c_muted()));
        }
        if ui.add(egui::Label::new(RichText::new("Ver a matriz completa").size(13.0).color(TEAL).underline()).sense(Sense::click())).clicked() {
            self.page = Page::Apps;
            self.close_overlay(&ui.ctx().clone());
        }
    }

    /// A matriz completa na aba Uso.
    pub(super) fn history_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.refresh_history(&ctx, false);
        ui.horizontal_wrapped(|ui| {
            ui.label(display("Histórico de uso", 25.0, c_ink()));
            for (i, (_, label)) in PERIODS.iter().enumerate() {
                if ui.selectable_label(self.ex.period == i, *label).clicked() {
                    self.ex.period = i;
                }
            }
            let host_label = if self.ex.host.is_empty() { "Todas as máquinas".to_owned() } else { self.ex.host.clone() };
            let pill = ui.button(host_label);
            let hosts: Vec<String> = {
                let mut h: Vec<String> = self.ex.rows.iter().map(|r| r.host.clone()).collect();
                h.sort();
                h.dedup();
                h
            };
            Popup::menu(&pill).align(RectAlign::BOTTOM_START).gap(6.0).show(|ui| {
                if ui.selectable_label(self.ex.host.is_empty(), "Todas as máquinas").clicked() {
                    self.ex.host.clear();
                    ui.close();
                }
                for host in &hosts {
                    if ui.selectable_label(&self.ex.host == host, host).clicked() {
                        self.ex.host = host.clone();
                        ui.close();
                    }
                }
            });
            if self.ex.loading {
                ui.spinner();
            } else if secondary(ui, "Reler").on_hover_text("Lê o que cresceu nas transcrições desde a última vez.").clicked() {
                self.refresh_history(&ctx, true);
            }
        });
        let when = self.ex.loaded_at.map(|at| format!("lido há {}", ago(ctx.input(|i| i.time) - at))).unwrap_or_else(|| "lendo…".into());
        ui.label(RichText::new(format!(
            "Transcrições do Claude Code (todas as contas) e do Codex deste computador, mais títulos e commits gerados pelo Rizoma. Custo = equivalente de API pelos preços do LiteLLM, não a fatura da assinatura. {when} · {} MB novos em {:.1} s.",
            self.ex.read / 1_000_000, self.ex.scan_secs
        )).size(12.5).color(c_muted()));
        if !self.ex.note.is_empty() {
            ui.label(RichText::new(&self.ex.note).size(13.0).color(CORAL));
        }
        // Pasta compartilhada: junta várias máquinas.
        ui.horizontal_wrapped(|ui| {
            let current = self.local.as_ref().map(|l| ledger::share_dir(&l.data_path("")).display().to_string()).unwrap_or_default();
            match &mut self.ex.share_edit {
                Some(text) => {
                    ui.add(egui::TextEdit::singleline(text).margin(Margin::symmetric(10, 7)).desired_width(420.0).hint_text("ex.: G:\\Meu Drive\\Rizoma\\uso"));
                    let mut done = false;
                    if ui.button("Salvar").clicked() {
                        if let Some(local) = &self.local {
                            let _ = ledger::set_share_dir(&local.data_path(""), text);
                        }
                        done = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        done = true;
                    }
                    if done {
                        self.ex.share_edit = None;
                        self.refresh_history(&ctx, true);
                    }
                }
                None => {
                    ui.label(RichText::new(format!("Pasta dos resumos por máquina: {current}")).size(12.5).color(c_muted()));
                    if small_btn(ui, "Trocar").on_hover_text("Aponte várias máquinas para a mesma pasta sincronizada (ex.: Google Drive) para somar o uso de todas.").clicked() {
                        self.ex.share_edit = Some(current);
                    }
                }
            }
        });
        if self.ex.rows.is_empty() {
            return;
        }
        let m = self.history_matrix();
        let prices = &self.ex.prices;
        let (cost, unpriced) = ledger::matrix_cost(&m, prices);
        let saved: f64 = m.by_model.iter().filter_map(|(k, t)| prices.cache_savings(k, t)).sum();
        ui.add_space(4.0);
        // Cartões de largura fixa em linhas de N: o `horizontal_wrapped` não quebra contêineres, então a conta é feita aqui.
        let stats = [
            ("Custo equivalente", money(cost)),
            ("Tokens", fontes::human_tokens(m.total.total())),
            ("Pedidos", m.total.requests.to_string()),
            ("Entrada no cache", format!("{:.1}%", m.total.cache_hit() * 100.0)),
            ("Economia do cache", money(saved)),
        ];
        let gap = ui.spacing().item_spacing.x;
        let per_row = (((ui.available_width() + gap) / (STAT_CARD_WIDTH + 28.0 + gap)).floor() as usize).clamp(1, stats.len());
        for line in stats.chunks(per_row) {
            ui.horizontal(|ui| {
                for (label, value) in line {
                    fixed_card(ui, STAT_CARD_WIDTH + 28.0, |ui| {
                        ui.label(RichText::new(*label).size(12.0).color(c_muted()));
                        ui.label(bold(value.clone(), 18.0, c_ink()));
                    });
                }
            });
        }
        if !unpriced.is_empty() {
            ui.label(RichText::new(format!("Sem preço conhecido: {}", unpriced.join(", "))).size(12.0).color(c_muted()));
        }
        // A matriz: modelos × contas.
        ui.add_space(6.0);
        ui.label(bold("Modelo × conta", 15.0, c_ink()));
        egui::ScrollArea::horizontal().id_salt("uso-matriz").show(ui, |ui| {
            egui::Grid::new("uso-matriz-grade").striped(true).spacing(vec2(18.0, 6.0)).show(ui, |ui| {
                ui.label(RichText::new("Modelo").size(12.5).color(c_muted()));
                for account in &m.accounts {
                    ui.label(RichText::new(account).size(12.5).color(c_muted()));
                }
                ui.label(RichText::new("Total").size(12.5).color(c_muted()));
                ui.end_row();
                for model in &m.models {
                    let picked = self.ex.picked.as_deref() == Some(model.as_str());
                    if ui.selectable_label(picked, RichText::new(model).size(13.0)).on_hover_text("Ver tendência e quebra deste modelo").clicked() {
                        self.ex.picked = if picked { None } else { Some(model.clone()) };
                    }
                    for account in &m.accounts {
                        match m.cells.get(&(model.clone(), account.clone())) {
                            Some(t) => {
                                let c = prices.cost(model, t).map(money).unwrap_or_else(|| "sem preço".into());
                                ui.label(RichText::new(format!("{c}\n{} tok", fontes::human_tokens(t.total()))).size(12.5));
                            }
                            None => {
                                ui.label(RichText::new("—").color(c_muted()));
                            }
                        }
                    }
                    let t = &m.by_model[model];
                    ui.label(bold(prices.cost(model, t).map(money).unwrap_or_else(|| fontes::human_tokens(t.total())), 13.0, c_ink()));
                    ui.end_row();
                }
                ui.label(bold("Total", 13.0, c_ink()));
                for account in &m.accounts {
                    ui.label(bold(money(m.account_cost.get(account).copied().unwrap_or(0.0)), 13.0, c_ink()));
                }
                ui.label(bold(money(cost), 13.0, c_ink()));
                ui.end_row();
            });
        });
        // Por entrada: headless × interativo (futin/claude-agents-dashboard#143).
        ui.add_space(8.0);
        ui.label(bold("Por entrada", 15.0, c_ink()));
        ui.label(RichText::new("O mesmo modelo pode gastar mais da janela da assinatura pelo caminho headless (claude -p, o do Rizoma) do que pelo interativo. A janela não aparece nas transcrições; aqui ficam os tokens e o custo de cada caminho.").size(12.0).color(c_muted()));
        egui::Grid::new("uso-entradas").striped(true).spacing(vec2(18.0, 5.0)).show(ui, |ui| {
            for h in ["Entrada", "Custo", "Pedidos", "Tokens", "Cache"] {
                ui.label(RichText::new(h).size(12.5).color(c_muted()));
            }
            ui.end_row();
            for (surface, t) in &m.by_surface {
                ui.label(RichText::new(surface).size(13.0));
                ui.label(money(m.surface_cost.get(surface).copied().unwrap_or(0.0)));
                ui.label(t.requests.to_string());
                ui.label(fontes::human_tokens(t.total()));
                ui.label(format!("{:.1}%", t.cache_hit() * 100.0));
                ui.end_row();
            }
        });
        // Quebra por tipo de token e tendência diária (do modelo escolhido ou de tudo).
        ui.add_space(8.0);
        let (title, tokens, days) = match &self.ex.picked {
            Some(model) if m.by_model.contains_key(model) => (model.clone(), m.by_model[model].clone(), m.by_model_day.get(model).cloned().unwrap_or_default()),
            _ => ("Todos os modelos".to_owned(), m.total.clone(), m.by_day.clone()),
        };
        ui.label(bold(format!("Quebra · {title}"), 15.0, c_ink()));
        let model_for_price = self.ex.picked.clone();
        let rate = model_for_price.as_deref().and_then(|k| prices.rate(k));
        egui::Grid::new("uso-quebra").spacing(vec2(18.0, 4.0)).show(ui, |ui| {
            for (label, value, per) in [
                ("Entrada nova", tokens.uncached, rate.map(|r| r.input)),
                ("Cache lido", tokens.cache_read, rate.map(|r| r.cache_read)),
                ("Cache gravado", tokens.cache_write, rate.map(|r| r.cache_write)),
                ("Saída", tokens.output, rate.map(|r| r.output)),
                ("Raciocínio (dentro da saída)", tokens.reasoning, None),
            ] {
                ui.label(RichText::new(label).size(13.0));
                ui.label(fontes::human_tokens(value));
                ui.label(RichText::new(per.map(|p| format!("{} por milhão", money(p * 1e6))).unwrap_or_default()).size(12.0).color(c_muted()));
                ui.end_row();
            }
        });
        if let Some(model) = &model_for_price
            && let Some(c) = prices.cost(model, &tokens)
            && tokens.total() > 0
        {
            ui.label(RichText::new(format!("{} por milhão de tokens no total, {:.1}% de entrada no cache.", money(c / tokens.total() as f64 * 1e6), tokens.cache_hit() * 100.0)).size(12.5).color(c_muted()));
        }
        // Barras por dia.
        let values: Vec<(String, f64)> = days
            .iter()
            .map(|(day, t)| {
                let v = match &model_for_price {
                    Some(model) => prices.cost(model, t).unwrap_or(t.total() as f64 / 1e6),
                    None => m.day_cost.get(day).copied().unwrap_or(0.0),
                };
                (day.clone(), v)
            })
            .collect();
        if values.len() > 1 {
            let max = values.iter().map(|(_, v)| *v).fold(0.0, f64::max).max(1e-9);
            let width = ui.available_width().min(760.0);
            let (rect, _) = ui.allocate_exact_size(vec2(width, 90.0), Sense::hover());
            let bar = (width / values.len() as f32).min(26.0);
            for (i, (day, v)) in values.iter().enumerate() {
                let h = (*v / max) as f32 * (rect.height() - 16.0);
                let x = rect.left() + i as f32 * bar;
                let r = Rect::from_min_max(pos2(x + 2.0, rect.bottom() - 14.0 - h), pos2(x + bar - 2.0, rect.bottom() - 14.0));
                ui.painter().rect_filled(r, 3, TEAL.gamma_multiply(0.85));
                let hit = ui.interact(r.expand2(vec2(0.0, 20.0)), Id::new(("uso-dia", i)), Sense::hover());
                hit.on_hover_text(format!("{day}: {}", money(*v)));
            }
            ui.painter().text(rect.left_bottom(), Align2::LEFT_BOTTOM, values.first().map(|(d, _)| d.as_str()).unwrap_or(""), FontId::proportional(11.0), c_muted());
            ui.painter().text(rect.right_bottom(), Align2::RIGHT_BOTTOM, values.last().map(|(d, _)| d.as_str()).unwrap_or(""), FontId::proportional(11.0), c_muted());
        }
    }
}

/// Texto de uma linha só, com reticências quando não cabe em `room`.
fn one_line(painter: &egui::Painter, text: &str, font: FontId, color: Color32, room: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    painter.layout_job(job)
}

/// Linha de limite no padrão do Claude: rótulo e "81% usado" no alto, barra que enche com o uso e, embaixo,
/// "Redefine em …" (com o ritmo). Empilhada para o rótulo nunca ficar por cima da barra, em qualquer largura.
pub(super) fn limit_row(ui: &mut Ui, w: &Window, now: i64, tone: Color32) {
    let width = ui.available_width();
    let (row, response) = ui.allocate_exact_size(vec2(width, 52.0), Sense::hover());
    let used = limits::used_percent(w);
    let painter = ui.painter();
    let pct_galley = painter.layout_no_wrap(limits::used_label(w), font(13.5, "dm-bold"), c_ink());
    let label_room = (width - pct_galley.size().x - 12.0).max(20.0);
    let label_galley = one_line(painter, &w.label, font(14.0, "dm-bold"), c_ink(), label_room);
    painter.galley(pos2(row.left(), row.top() + 2.0), label_galley, c_ink());
    painter.galley(pos2(row.right() - pct_galley.size().x, row.top() + 2.0), pct_galley, c_ink());
    let bar = Rect::from_min_size(pos2(row.left(), row.top() + 25.0), vec2(width, 8.0));
    let shown = ui.ctx().animate_value_with_time(ui.id().with(("limite", w.id.as_str())), used as f32 / 100.0, if motion::get(ui.ctx()).on { 0.6 } else { 0.0 });
    let fill = match limits::used_tone(w) {
        2 => CORAL,
        1 => AMBER,
        _ => tone,
    };
    let painter = ui.painter();
    painter.rect_filled(bar, 4, c_line().gamma_multiply(0.55));
    painter.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * shown, bar.height())), 4, fill);
    if let Some(mark) = limits::pace_mark(w, now) {
        let x = bar.left() + bar.width() * mark as f32 / 100.0;
        painter.line_segment([pos2(x, bar.top() - 3.0), pos2(x, bar.bottom() + 3.0)], Stroke::new(1.5_f32, c_ink().gamma_multiply(0.55)));
    }
    let pace = limits::pace(w, now).map(|p| limits::pace_label(p).to_owned());
    let foot = match (limits::resets_in(w, now), pace) {
        (Some(r), Some(p)) => format!("{r} · {p}"),
        (Some(r), None) => r,
        (None, Some(p)) => p,
        (None, None) => String::new(),
    };
    if !foot.is_empty() {
        let galley = one_line(painter, &foot, FontId::proportional(12.0), c_muted(), width);
        painter.galley(pos2(row.left(), row.top() + 36.0), galley, c_muted());
    }
    response.on_hover_text(format!(
        "{}: {used}% usado ({:.1}%). A barra enche conforme o uso; o traço marca quanto da janela já passou.",
        w.label, w.used
    ));
}

#[cfg(test)]
impl Desktop {
    /// Os testes de clique põem um histórico conhecido, sem ler as transcrições da máquina.
    pub(super) fn test_history(&mut self, rows: Vec<Row>, prices: Prices) {
        self.ex.rows = rows;
        self.ex.prices = prices;
        self.ex.data_gen += 1;
        self.ex.loaded_at = Some(1e12);
    }
    pub(super) fn test_git_subject(&mut self, subject: &str) {
        self.ex.git.subject = subject.to_owned();
    }
    pub(super) fn test_git_note(&self) -> String {
        self.ex.git.note.clone()
    }
    pub(super) fn test_picked(&self) -> Option<String> {
        self.ex.picked.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread_with(title: &str, first: &str) -> threads::Thread {
        let raw = format!(r#"{{"id":"t","title":{},"target":{{"kind":"cli","label":"Claude Code"}},"messages":[{{"role":"user","text":{}}}]}}"#, serde_json::to_string(title).unwrap(), serde_json::to_string(first).unwrap());
        serde_json::from_str(&raw).unwrap()
    }

    #[test]
    fn titulo_por_ia_nao_atropela_o_titulo_escrito_pela_pessoa() {
        let pedido = "Conserte o menu do celular que não fecha\n\n[Contexto: nota — vault]";
        let auto = thread_with(&threads::title_from("Conserte o menu do celular que não fecha"), pedido);
        assert!(accept_title(&auto, "Menu mobile não fecha"));
        let renomeada = thread_with("Meu nome", pedido);
        assert!(!accept_title(&renomeada, "Menu mobile não fecha"), "a pessoa renomeou");
        let mut ja = auto.clone();
        ja.titled = true;
        assert!(!accept_title(&ja, "Outro"), "já tinha título por IA");
        assert!(!accept_title(&auto, "  "));
    }

    // Layout: os cartões de totais da página Uso ocupavam a linha inteira (o primeiro gigante, o vizinho cortado).
    #[test]
    fn cartoes_de_totais_do_uso_ficam_lado_a_lado_e_dentro_da_janela() {
        use egui_kittest::{Harness, kittest::Queryable};
        for (w, h) in [(1280.0_f32, 850.0_f32), (860.0, 620.0)] {
            let mut harness = Harness::builder().with_size(vec2(w, h)).build_eframe(|cc| {
                let mut app = Desktop::new(cc, Err("teste".into()), None);
                app.motion_on = false;
                app
            });
            let today = ledger::local_day(threads::now_ms() as i64, ledger::local_offset_secs());
            let tokens = ledger::Tokens { uncached: 1_000, cache_read: 90_000, output: 2_000, requests: 3, ..Default::default() };
            let rows = vec![Row { day: today, host: "PC".into(), account: "Padrão".into(), provider: "claude".into(), model: "claude-sonnet-5-5".into(), surface: "cli".into(), tokens }];
            let prices = Prices::from_litellm(r#"{"claude-sonnet-5-5":{"input_cost_per_token":0.000003,"output_cost_per_token":0.000015}}"#);
            harness.state_mut().test_history(rows, prices);
            harness.state_mut().page = Page::Apps;
            harness.run_steps(8);
            let labels = ["Custo equivalente", "Tokens", "Pedidos", "Entrada no cache", "Economia do cache"];
            let rects: Vec<egui::Rect> = labels
                .iter()
                .map(|l| harness.query_all_by_label(l).map(|n| n.rect()).min_by(|a, b| a.min.y.total_cmp(&b.min.y)).unwrap_or_else(|| panic!("sem {l}")))
                .collect();
            for (l, r) in labels.iter().zip(&rects) {
                assert!(r.max.x <= w, "{l} passa da janela de {w}: {r:?} todos: {rects:?}");
                assert!(r.width() < 200.0, "{l} ficou largo demais: {r:?}");
            }
            assert!(rects[1].min.x > rects[0].max.x, "o cartão vizinho tem de ficar ao lado do primeiro: {rects:?}");
        }
    }

    // Layout: o rótulo "Semana · Fable" ficava por cima da barra; agora o rótulo encolhe com reticências e a barra tem linha própria.
    #[test]
    fn linha_de_limite_nao_deixa_o_rotulo_passar_do_espaco() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut heights = Vec::new();
        let mut label_w = 0.0;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                label_w = one_line(ui.painter(), "Semana · Fable com um nome bem comprido", FontId::proportional(14.0), c_ink(), 90.0).size().x;
                for width in [160.0, 220.0, 400.0] {
                    ui.allocate_ui(vec2(width, 200.0), |ui| {
                        let top = ui.cursor().top();
                        let w = Window { id: "seven_day_fable".into(), label: "Semana · Fable".into(), used: 81.0, resets_at: Some(10_000), minutes: Some(10_080) };
                        limit_row(ui, &w, 0, TEAL);
                        heights.push(ui.cursor().top() - top);
                    });
                }
            });
        });
        assert!(label_w <= 90.5, "rótulo passou do espaço: {label_w}");
        assert!(heights.iter().all(|h| (*h - heights[0]).abs() < 0.5 && *h >= 50.0), "a linha tem altura fixa com barra própria: {heights:?}");
    }

    #[test]
    fn titulo_da_conversa_sai_do_pedido_sem_ia() {
        let mut t = thread_with("Oi! Corrija o menu do site que não fecha no celular", "Oi! Corrija o menu do site que não fecha no celular");
        assert_eq!(textgen::derive_title("Oi! Corrija o menu do site que não fecha no celular").unwrap(), "Corrija o menu do site que não fecha no celular");
        assert!(accept_title(&t, "Corrija o menu do site que não fecha no celular"));
        t.titled = true;
        assert!(!accept_title(&t, "Outro"));
    }
}
