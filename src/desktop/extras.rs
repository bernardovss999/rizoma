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
use crate::{gitops, textgen};
use eframe::egui::{Id, Popup, RectAlign};
use std::collections::HashSet;

/// Os períodos da matriz, como no t3code (24 h, 7, 30 e 90 dias).
pub(super) const PERIODS: [(i64, &str); 4] = [(1, "24 h"), (7, "7 dias"), (30, "30 dias"), (90, "90 dias")];

pub(super) enum Job {
    Title { id: String, result: std::result::Result<(Option<String>, textgen::Spent), String> },
    GitStatus(String, std::result::Result<gitops::Status, String>),
    GitMessage(std::result::Result<(textgen::json::Commit, textgen::Spent), String>),
    GitPr(std::result::Result<(String, String, textgen::Spent), String>),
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
    titles: HashSet<String>,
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
}

impl Default for Extras {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            git: GitPanel::default(),
            titles: HashSet::new(),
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
        }
    }
}

fn money(v: f64) -> String {
    if v >= 100.0 { format!("US$ {v:.0}") } else if v >= 1.0 { format!("US$ {v:.2}") } else { format!("US$ {v:.3}") }
}

pub(super) fn spent_row(spent: &textgen::Spent, account: &str) -> Row {
    let now = threads::now_ms() as i64;
    Row {
        day: ledger::local_day(now, ledger::local_offset_secs()),
        host: String::new(),
        account: account.to_owned(),
        provider: "claude".into(),
        model: spent.model.clone(),
        surface: "texto".into(),
        tokens: ledger::Tokens {
            uncached: spent.uncached,
            cache_read: spent.cache_read,
            cache_write: spent.cache_write,
            output: spent.output,
            requests: 1,
            reported_usd: spent.cost_usd,
            ..Default::default()
        },
    }
}

/// O primeiro pedido de uma thread, sem os contextos anexados.
fn first_request(thread: &threads::Thread) -> Option<String> {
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
    fn extras_extra_path(&self) -> Option<PathBuf> {
        self.local.as_ref().map(|l| l.data_path("uso-texto.jsonl"))
    }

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
                Job::Title { id, result } => {
                    self.ex.titles.remove(&id);
                    match result {
                        Ok((title, spent)) => {
                            let account = self.current_account().name;
                            if let Some(path) = self.extras_extra_path() {
                                ledger::append_extra(&path, &spent_row(&spent, &account));
                            }
                            if let Some(title) = title
                                && let Some(thread) = self.threads.iter_mut().find(|t| t.id == id)
                                && accept_title(thread, &title)
                            {
                                thread.title = title;
                                thread.titled = true;
                                self.save_threads();
                            }
                        }
                        Err(_) => {} // sem título por IA: fica o automático, sem incomodar
                    }
                }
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
                        Ok((commit, spent)) => {
                            self.ex.git.subject = commit.subject;
                            self.ex.git.body = commit.body;
                            if self.ex.git.branch.is_empty() {
                                self.ex.git.branch = commit.branch;
                            }
                            self.ex.git.note = format!("Mensagem gerada pelo Haiku ({}).", money(spent.cost_usd));
                            self.ex.git.error = false;
                            if let Some(path) = self.extras_extra_path() {
                                ledger::append_extra(&path, &spent_row(&spent, &self.current_account().name));
                            }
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
                        Ok((title, body, spent)) => {
                            self.ex.git.pr_title = title;
                            self.ex.git.pr_body = body;
                            self.ex.git.note = "Título e descrição do PR prontos. Revise e clique em Abrir o PR.".into();
                            self.ex.git.error = false;
                            if let Some(path) = self.extras_extra_path() {
                                ledger::append_extra(&path, &spent_row(&spent, &self.current_account().name));
                            }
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
                    if !prices.is_empty() {
                        self.ex.prices = prices;
                    }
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
    // Título por IA
    // ------------------------------------------------------------------------------------------------------------

    /// Gera o título da thread com o Haiku, em segundo plano, depois do primeiro pedido.
    pub(super) fn request_title(&mut self, ctx: &egui::Context, index: usize, message: &str) {
        if std::env::var_os("RIZOMA_SEM_TITULO_IA").is_some() || self.threads[index].titled || message.trim().chars().count() < 12 {
            return;
        }
        let Some(exe) = self.claude_exe() else { return };
        let id = self.threads[index].id.clone();
        if !self.ex.titles.insert(id.clone()) {
            return;
        }
        let env = self.account_env(&self.threads[index]);
        let env = if env.is_empty() { self.account_of("").env().into_iter().collect() } else { env };
        let project = self.projects.iter().find(|p| p.id == self.threads[index].project).map(|p| p.title.clone()).unwrap_or_default();
        let (tx, wake, message) = (self.ex.tx.clone(), ctx.clone(), message.to_owned());
        thread::spawn(move || {
            let result = textgen::title(&exe, &env, &message, &project);
            let _ = tx.send(Job::Title { id, result });
            wake.request_repaint();
        });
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

    fn text_env(&self) -> Option<(PathBuf, Vec<(String, String)>)> {
        let exe = self.claude_exe()?;
        let env = self.current_account().env().into_iter().collect();
        Some((exe, env))
    }

    /// O corpo da janela "Commit e PR".
    pub(super) fn git_body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(status) = self.ex.git.status.clone() else {
            if self.ex.git.busy.is_some() || self.ex.git.note.is_empty() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Lendo o Git da pasta…").size(14.0).color(MUTED));
                });
            } else {
                ui.label(RichText::new(&self.ex.git.note).size(14.0).color(CORAL));
            }
            return;
        };
        let branch = status.branch.clone().unwrap_or_else(|| "(HEAD destacado)".into());
        section_title(ui, "Ramo");
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(&branch, 16.0, INK));
            if let Some(up) = &status.upstream {
                ui.label(RichText::new(format!("→ {up} · {} à frente · {} atrás", status.ahead, status.behind)).size(13.0).color(MUTED));
            } else {
                ui.label(RichText::new("sem ramo remoto ainda").size(13.0).color(MUTED));
            }
            if status.on_default() {
                ui.label(RichText::new("· ramo principal").size(13.0).color(AMBER));
            }
        });
        divider(ui);
        section_title(ui, &format!("Alterações ({})", status.changed.len()));
        if status.changed.is_empty() {
            ui.label(RichText::new("Nada para commit.").size(13.5).color(MUTED));
        } else {
            egui::ScrollArea::vertical().id_salt("git-alteracoes").max_height(110.0).show(ui, |ui| {
                for (code, path) in status.changed.iter().take(200) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{code:>2}")).monospace().size(12.5).color(TEAL));
                        ui.label(RichText::new(path).size(13.0).color(INK));
                    });
                }
            });
        }
        divider(ui);
        section_title(ui, "Mensagem do commit");
        ui.add(egui::TextEdit::singleline(&mut self.ex.git.subject).margin(Margin::symmetric(10, 7)).hint_text("Assunto (imperativo, até 72 caracteres)").desired_width(f32::INFINITY));
        ui.add(egui::TextEdit::multiline(&mut self.ex.git.body).hint_text("Detalhes (opcional)").desired_rows(3).desired_width(f32::INFINITY));
        let busy = self.ex.git.busy;
        let can_ai = self.claude_exe().is_some();
        ui.horizontal_wrapped(|ui| {
            if can_ai && outline_button(ui, Some(Icon::Bolt), "Gerar com IA", false).on_hover_text("O Haiku escreve a mensagem a partir do que mudou (tudo é preparado com git add -A). Custa frações de centavo.").clicked() && busy.is_none() && !status.changed.is_empty() {
                let Some((exe, env)) = self.text_env() else { return };
                let branch = status.branch.clone();
                self.git_job(&ctx, "Gerando a mensagem…", move |cwd| {
                    let result = gitops::stage_all(cwd).and_then(|(summary, patch)| {
                        let prompt = textgen::commit_prompt(branch.as_deref(), &summary, &patch);
                        let (value, spent) = textgen::run(&exe, &env, textgen::MODEL, textgen::COMMIT_SCHEMA, &prompt, None)?;
                        Ok((textgen::summary_of(&value), spent))
                    });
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
            ui.label(RichText::new(if !status.has_remote { "Sem o remoto origin: o PR fica indisponível." } else { "Instale e entre no GitHub CLI (gh) para abrir PR por aqui." }).size(13.0).color(MUTED));
        } else {
            let base = status.default_branch.clone().unwrap_or_else(|| "main".into());
            if status.on_default() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("O PR precisa de um ramo próprio:").size(13.0).color(MUTED));
                    ui.add(egui::TextEdit::singleline(&mut self.ex.git.branch).margin(Margin::symmetric(10, 7)).hint_text("feat/nome-curto").desired_width(220.0));
                    if outline_button(ui, Some(Icon::Branch), "Criar ramo", false).clicked() && busy.is_none() && !self.ex.git.branch.trim().is_empty() {
                        let name = format!("rizoma/{}", gitops::sanitize_branch(&self.ex.git.branch));
                        let name = if self.ex.git.branch.contains('/') { gitops::sanitize_branch(&self.ex.git.branch) } else { name };
                        self.git_job(&ctx, "Criando o ramo…", move |cwd| Job::GitDone("branch", gitops::new_branch(cwd, &name)));
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    if can_ai && outline_button(ui, Some(Icon::Bolt), "Preparar o PR com IA", false).on_hover_text(format!("O Haiku escreve título e descrição a partir dos commits contra {base} e do pedido desta conversa.")).clicked() && busy.is_none() {
                        let Some((exe, env)) = self.text_env() else { return };
                        let head = status.branch.clone().unwrap_or_default();
                        let thread_text = self.threads.iter().find(|t| t.id == self.ex.git.thread).map(|t| {
                            t.messages.iter().filter(|m| m.role == Role::User).map(|m| m.text.as_str()).collect::<Vec<_>>().join("\n---\n")
                        }).unwrap_or_default();
                        let base2 = base.clone();
                        self.git_job(&ctx, "Escrevendo o PR…", move |cwd| {
                            let result = gitops::pr_inputs(cwd, &base2).and_then(|(commits, stat, patch)| {
                                let prompt = textgen::pr_prompt(&base2, &head, &commits, &stat, &patch, &thread_text);
                                let (value, spent) = textgen::run(&exe, &env, textgen::MODEL, textgen::PR_SCHEMA, &prompt, None)?;
                                Ok((value["title"].as_str().unwrap_or_default().trim().to_owned(), value["body"].as_str().unwrap_or_default().trim().to_owned(), spent))
                            });
                            Job::GitPr(result)
                        });
                    }
                    ui.label(RichText::new(format!("base: {base}")).size(12.5).color(MUTED));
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
                        ui.label(RichText::new("Faça o commit das alterações antes do PR.").size(12.5).color(MUTED));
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
                ui.label(RichText::new(what).size(13.0).color(MUTED));
            } else if !self.ex.git.note.is_empty() {
                ui.label(RichText::new(&self.ex.git.note).size(13.0).color(if self.ex.git.error { CORAL } else { TEAL }));
            }
        });
    }

    // ------------------------------------------------------------------------------------------------------------
    // Histórico de uso em matriz
    // ------------------------------------------------------------------------------------------------------------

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
        ledger::matrix(&self.ex.rows, &ledger::day_minus(&today, days - 1), &self.ex.host, &self.ex.prices)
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
                ui.label(RichText::new(if self.ex.loading { "Lendo as transcrições…" } else { "Sem histórico lido ainda." }).size(13.0).color(MUTED));
            });
            return;
        }
        let saved = self.ex.period;
        self.ex.period = 1;
        let m = self.history_matrix();
        self.ex.period = saved;
        let (cost, _) = ledger::matrix_cost(&m, &self.ex.prices);
        ui.label(RichText::new(format!("{} equivalentes de API · {} tokens · {:.0}% da entrada no cache", money(cost), fontes::human_tokens(m.total.total()), m.total.cache_hit() * 100.0)).size(13.5).color(INK));
        for (surface, tokens) in &m.by_surface {
            let c = m.surface_cost.get(surface).copied().unwrap_or(0.0);
            ui.label(RichText::new(format!("{surface}: {} · {} pedidos", money(c), tokens.requests)).size(12.5).color(MUTED));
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
            ui.label(display("Histórico de uso", 25.0, INK));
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
        )).size(12.5).color(MUTED));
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
                    ui.label(RichText::new(format!("Pasta dos resumos por máquina: {current}")).size(12.5).color(MUTED));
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
        ui.horizontal_wrapped(|ui| {
            for (label, value) in [
                ("Custo equivalente", money(cost)),
                ("Tokens", fontes::human_tokens(m.total.total())),
                ("Pedidos", m.total.requests.to_string()),
                ("Entrada no cache", format!("{:.1}%", m.total.cache_hit() * 100.0)),
                ("Economia do cache", money(saved)),
            ] {
                card(ui, |ui| {
                    ui.label(RichText::new(label).size(12.0).color(MUTED));
                    ui.label(bold(value, 18.0, INK));
                });
            }
        });
        if !unpriced.is_empty() {
            ui.label(RichText::new(format!("Sem preço conhecido: {}", unpriced.join(", "))).size(12.0).color(MUTED));
        }
        // A matriz: modelos × contas.
        ui.add_space(6.0);
        ui.label(bold("Modelo × conta", 15.0, INK));
        egui::ScrollArea::horizontal().id_salt("uso-matriz").show(ui, |ui| {
            egui::Grid::new("uso-matriz-grade").striped(true).spacing(vec2(18.0, 6.0)).show(ui, |ui| {
                ui.label(RichText::new("Modelo").size(12.5).color(MUTED));
                for account in &m.accounts {
                    ui.label(RichText::new(account).size(12.5).color(MUTED));
                }
                ui.label(RichText::new("Total").size(12.5).color(MUTED));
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
                                ui.label(RichText::new("—").color(MUTED));
                            }
                        }
                    }
                    let t = &m.by_model[model];
                    ui.label(bold(prices.cost(model, t).map(money).unwrap_or_else(|| fontes::human_tokens(t.total())), 13.0, INK));
                    ui.end_row();
                }
                ui.label(bold("Total", 13.0, INK));
                for account in &m.accounts {
                    ui.label(bold(money(m.account_cost.get(account).copied().unwrap_or(0.0)), 13.0, INK));
                }
                ui.label(bold(money(cost), 13.0, INK));
                ui.end_row();
            });
        });
        // Por entrada: headless × interativo (futin/claude-agents-dashboard#143).
        ui.add_space(8.0);
        ui.label(bold("Por entrada", 15.0, INK));
        ui.label(RichText::new("O mesmo modelo pode gastar mais da janela da assinatura pelo caminho headless (claude -p, o do Rizoma) do que pelo interativo. A janela não aparece nas transcrições; aqui ficam os tokens e o custo de cada caminho.").size(12.0).color(MUTED));
        egui::Grid::new("uso-entradas").striped(true).spacing(vec2(18.0, 5.0)).show(ui, |ui| {
            for h in ["Entrada", "Custo", "Pedidos", "Tokens", "Cache"] {
                ui.label(RichText::new(h).size(12.5).color(MUTED));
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
        ui.label(bold(format!("Quebra · {title}"), 15.0, INK));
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
                ui.label(RichText::new(per.map(|p| format!("{} por milhão", money(p * 1e6))).unwrap_or_default()).size(12.0).color(MUTED));
                ui.end_row();
            }
        });
        if let Some(model) = &model_for_price
            && let Some(c) = prices.cost(model, &tokens)
            && tokens.total() > 0
        {
            ui.label(RichText::new(format!("{} por milhão de tokens no total, {:.1}% de entrada no cache.", money(c / tokens.total() as f64 * 1e6), tokens.cache_hit() * 100.0)).size(12.5).color(MUTED));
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
            ui.painter().text(rect.left_bottom(), Align2::LEFT_BOTTOM, values.first().map(|(d, _)| d.as_str()).unwrap_or(""), FontId::proportional(11.0), MUTED);
            ui.painter().text(rect.right_bottom(), Align2::RIGHT_BOTTOM, values.last().map(|(d, _)| d.as_str()).unwrap_or(""), FontId::proportional(11.0), MUTED);
        }
    }
}

#[cfg(test)]
impl Desktop {
    /// Os testes de clique põem um histórico conhecido, sem ler as transcrições da máquina.
    pub(super) fn test_history(&mut self, rows: Vec<Row>, prices: Prices) {
        self.ex.rows = rows;
        self.ex.prices = prices;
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

    #[test]
    fn gasto_do_texto_vira_linha_do_historico() {
        let spent = textgen::Spent { model: "claude-haiku-5-5".into(), uncached: 10, cache_read: 3000, output: 20, cost_usd: 0.0001, ..Default::default() };
        let row = spent_row(&spent, "Padrão");
        assert_eq!(row.surface, "texto");
        assert_eq!(row.tokens.requests, 1);
        assert_eq!(row.tokens.cache_read, 3000);
        assert_eq!(row.day.len(), 10);
    }
}
