//! As funções agênticas do Início, no desenho do t3code: as janelas que abrem dentro do Início (Uso, Automação e
//! Anexo de contexto), a conta do Claude de cada thread, o uso ao vivo das assinaturas com a troca de modelo, os
//! menus `@` e `/` do compositor, a fila de mensagens, o raciocínio, a lista de tarefas, o medidor de contexto e o
//! desfazer de um turno pelo ponto de restauração.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (https://github.com/pingdotgg/t3code).
//! Origem de cada parte: `components/usage/UsageLimits.tsx` (grade rótulo · barra do que resta · renovação, com a
//! marca de ritmo), `chat/ThreadDetailsUsage.tsx` (medidor de contexto), `chat/ComposerCommandMenu.tsx` e
//! `useComposerMenuItems.ts` (menus `@` e `/`), `chat/ComposerQueuedMessages.tsx` (fila, com "enviar agora"),
//! `chat/TimelineWorkEntryRow.tsx` ("Pensando" / "Pensou"), `chat/TodoListCard.tsx` (plano do agente) e
//! `orchestration-v2/CheckpointService.ts` (desfazer o turno). A lógica sem interface fica em `crate::t3`.

use super::icones::{Icon, icon};
use super::inicio::plan_name;
use super::*;
use crate::contas::{self, Account};
use crate::t3::composer::{self, Trigger, TriggerKind};
use crate::t3::limits::{self, Window};
use crate::threads::{Message, Role};
use eframe::egui::{CornerRadius, Id, Key, LayerId, Modifiers, Order, Popup};
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Overlay {
    Uso,
    Automacao,
    Anexo,
    Git,
    Captura,
    Projeto,
    Previa,
}

enum QueueAction {
    Edit(usize),
    SaveEdit,
    CancelEdit,
    Remove(usize),
    Send,
}

enum UsageMsg {
    Status(String, contas::Status),
    Limits(String, std::result::Result<(Vec<Window>, String), String>),
    Files(String, Vec<String>),
}

#[derive(Clone, Debug)]
pub(super) struct MenuItem {
    label: String,
    detail: String,
    /// O texto que entra no compositor (`@caminho` ou `/comando `).
    insert: String,
    /// Comando sem argumento: roda na hora.
    run: Option<&'static str>,
}

#[derive(Default)]
pub(super) struct Agentic {
    pub overlay: Option<Overlay>,
    overlay_at: f64,
    closing: Option<(Overlay, f64)>,
    pub accounts: Vec<Account>,
    /// A conta do Claude das threads novas.
    pub account: String,
    status: HashMap<String, contas::Status>,
    limits: HashMap<String, Vec<Window>>,
    limits_at: HashMap<String, f64>,
    limits_note: HashMap<String, String>,
    loading: HashSet<String>,
    channel: Option<(mpsc::Sender<UsageMsg>, mpsc::Receiver<UsageMsg>)>,
    pub(super) queue_edits: HashMap<String, (usize, String)>,
    queue_ready: HashSet<String>,
    files: HashMap<String, Arc<Vec<String>>>,
    files_loading: HashSet<String>,
    pub menu: Vec<MenuItem>,
    menu_index: usize,
    menu_trigger: Option<Trigger>,
    /// Esc fecha o menu até o texto mudar.
    menu_hidden_for: Option<String>,
    menu_at: f64,
    attach_tab: u8,
    attach_query: String,
    pub images: Vec<String>,
    /// Janelas do Windows que dá para capturar (`t3::captura_janela`), lidas em segundo plano ao pedir.
    janelas: Option<Vec<crate::t3::captura_janela::Janela>>,
    janela_ocupada: bool,
    /// Respostas em andamento às perguntas do agente, por conversa (`pergunta_view`).
    pub(super) ditado: super::ditado::Ditado,
    pub(super) perguntas_ui: HashMap<String, super::pergunta_view::Estado>,
    new_account: String,
    /// O formulário de conta nova está aberto.
    adding: bool,
    seen: HashMap<String, f64>,
    seen_threads: HashSet<String>,
    revert_confirm: Option<String>,
    pub clip_rect: Option<Rect>,
    pub composer_rect: Option<Rect>,
    auto_bot: Option<String>,
    /// Janela a abrir no próximo quadro (capturas de tela).
    pub pending_open: Option<Overlay>,
    /// Texto a pôr no compositor, com o cursor no fim (capturas de tela).
    pub pending_text: Option<String>,
}

impl Agentic {
    #[cfg_attr(not(feature = "preview"), allow(dead_code))]
    /// Nenhuma leitura em andamento (as capturas esperam isso).
    pub fn idle(&self) -> bool {
        self.loading.is_empty() && self.files_loading.is_empty()
    }
}

pub(super) const COMPOSER_ID: &str = "t3-compositor";

fn utc_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Diferença entre o relógio local e o UTC, em segundos, arredondada ao minuto.
fn local_offset() -> i64 {
    let local = (super::t3::stamp_ms(&crate::local::now_stamp()) / 1000) as i64;
    ((local - utc_now()) as f64 / 60.0).round() as i64 * 60
}

/// Um carimbo local `aaaa-mm-dd hh:mm:ss` em segundos Unix.
fn stamp_epoch(stamp: &str) -> Option<i64> {
    let ms = super::t3::stamp_ms(stamp);
    (ms > 0).then(|| ms as i64 / 1000 - local_offset())
}

/// `18/11/2026 11:30` (o formato do uso do Codex) vira `2026-11-18 11:30:00`.
fn br_to_stamp(text: &str) -> Option<String> {
    let (date, time) = text.trim().split_once(' ')?;
    let mut parts = date.split('/');
    let (d, m, y) = (parts.next()?, parts.next()?, parts.next()?);
    Some(format!("{y}-{m:0>2}-{d:0>2} {time}:00"))
}

/// As janelas do Codex (lidas da conta) no formato comum.
fn codex_windows(codex: &fontes::Codex) -> Vec<Window> {
    let mut out = Vec::new();
    for (id, window) in [("primary", &codex.primary), ("secondary", &codex.secondary)] {
        if let Some(w) = window {
            let label = match w.minutes {
                Some(300) => "5 horas".to_string(),
                Some(10_080) => "Semana".to_string(),
                _ => capitalize(&fontes::window_name(w, "uso")),
            };
            out.push(Window { id: id.into(), label, used: w.pct, resets_at: br_to_stamp(&w.resets).and_then(|s| stamp_epoch(&s)), minutes: w.minutes });
        }
    }
    out
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn is_claude(label: &str) -> bool {
    label == "Claude Code"
}

impl Desktop {
    // ------------------------------------------------------------------------------------------------------------
    // Estado, contas e uso
    // ------------------------------------------------------------------------------------------------------------

    pub(super) fn load_accounts(&mut self) {
        if let Some(local) = &self.local {
            self.ag.accounts = contas::load(&local.data_path("claude-contas.json"));
        } else {
            self.ag.accounts = contas::normalize(Vec::new());
        }
        if self.ag.account.is_empty() {
            self.ag.account = "padrao".into();
        }
    }

    fn save_accounts(&mut self) {
        if let Some(local) = &self.local
            && let Err(error) = contas::save(&local.data_path("claude-contas.json"), &self.ag.accounts)
        {
            self.notice(format!("Não gravei as contas: {error}"), true);
        }
    }

    pub(super) fn account_of(&self, id: &str) -> Account {
        let id = if id.is_empty() { self.ag.account.as_str() } else { id };
        self.ag.accounts.iter().find(|a| a.id == id).cloned().unwrap_or_else(Account::default_account)
    }

    /// O par de ambiente da conta do Claude de uma thread (nenhum na Padrão).
    pub(super) fn account_env(&self, thread: &Thread) -> Vec<(String, String)> {
        self.account_of(&thread.account).env().into_iter().collect()
    }

    pub(super) fn claude_exe(&self) -> Option<PathBuf> {
        self.harnesses.iter().find_map(|h| match &h.delivery {
            harness::Delivery::Cli { exe, .. } if is_claude(&h.label) => Some(exe.clone()),
            _ => None,
        })
    }

    fn sender(&mut self) -> mpsc::Sender<UsageMsg> {
        if self.ag.channel.is_none() {
            self.ag.channel = Some(mpsc::channel());
        }
        self.ag.channel.as_ref().map(|(s, _)| s.clone()).expect("canal criado acima")
    }

    /// Relê o estado e o uso de uma conta do Claude: `claude auth status` e `claude -p "/usage"` (sem gastar cota).
    pub(super) fn refresh_claude(&mut self, ctx: &egui::Context, account: &Account) {
        let key = format!("claude:{}", account.id);
        let Some(exe) = self.claude_exe() else {
            self.ag.limits_note.insert(key, "Claude Code não está instalado.".into());
            return;
        };
        if !self.ag.loading.insert(key.clone()) {
            return;
        }
        let cwd = self.local.as_ref().map(|l| l.data_path("")).unwrap_or_else(std::env::temp_dir);
        let (sender, account, wake) = (self.sender(), account.clone(), ctx.clone());
        thread::spawn(move || {
            let status = contas::read_status(&exe, &account);
            let logged = status.logged_in;
            let _ = sender.send(UsageMsg::Status(account.id.clone(), status));
            wake.request_repaint();
            if !logged {
                let _ = sender.send(UsageMsg::Limits(account.id.clone(), Err("Sem login nesta conta.".into())));
                wake.request_repaint();
                return;
            }
            let result = contas::read_usage(&exe, &account, &cwd).map(|(list, billing)| {
                let now = crate::local::now_stamp();
                let windows = list
                    .iter()
                    .map(|l| {
                        let id = match (l.window.as_str(), l.model.is_empty()) {
                            ("session", _) => "five_hour".to_string(),
                            (_, true) => "seven_day".to_string(),
                            (_, false) => format!("seven_day_{}", l.model.to_lowercase()),
                        };
                        let (label, minutes) = limits::claude_window(&id);
                        let label = if l.model.is_empty() { label } else { l.title() };
                        let resets_at = contas::reset_stamp(l, &now).and_then(|s| stamp_epoch(&s));
                        Window { id, label, used: l.pct, resets_at, minutes }
                    })
                    .collect();
                (windows, billing)
            });
            let _ = sender.send(UsageMsg::Limits(account.id, result));
            wake.request_repaint();
        });
    }

    /// Um `rate_limit_event` do turno atualiza a janela na hora.
    pub(super) fn apply_rate_limit(&mut self, account: &str, window: &str, pct: f64, resets_at: i64, now: f64) {
        let account = if account.is_empty() { self.ag.account.clone() } else { account.to_owned() };
        let key = format!("claude:{account}");
        let (label, minutes) = limits::claude_window(window);
        let list = self.ag.limits.entry(key.clone()).or_default();
        limits::merge(list, Window { id: window.to_owned(), label, used: pct, resets_at: (resets_at > 0).then_some(resets_at), minutes });
        self.ag.limits_at.insert(key, now);
    }

    /// Recebe o que as leituras em segundo plano devolveram.
    pub(super) fn poll_agentic(&mut self, ctx: &egui::Context, now: f64) {
        if self.ag.accounts.is_empty() {
            self.load_accounts();
        }
        if let Some(which) = self.ag.pending_open.take() {
            self.open_overlay(ctx, which);
        }
        if let Some(text) = self.ag.pending_text.take() {
            let end = text.chars().count();
            self.composer = text;
            let id = Id::new(COMPOSER_ID);
            let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(end))));
            state.store(ctx, id);
            self.t3.focus_composer = true;
        }
        let mut got = Vec::new();
        if let Some((_, rx)) = &self.ag.channel {
            while let Ok(msg) = rx.try_recv() {
                got.push(msg);
            }
        }
        for msg in got {
            match msg {
                UsageMsg::Status(id, status) => {
                    self.ag.status.insert(id, status);
                }
                UsageMsg::Limits(id, result) => {
                    let key = format!("claude:{id}");
                    self.ag.loading.remove(&key);
                    match result {
                        Ok((windows, billing)) => {
                            let list = self.ag.limits.entry(key.clone()).or_default();
                            for w in windows {
                                limits::merge(list, w);
                            }
                            self.ag.limits_at.insert(key.clone(), now);
                            self.ag.limits_note.insert(key, billing);
                        }
                        Err(error) => {
                            self.ag.limits_note.insert(key, error);
                        }
                    }
                }
                UsageMsg::Files(cwd, files) => {
                    self.ag.files_loading.remove(&cwd);
                    self.ag.files.insert(cwd, Arc::new(files));
                }
            }
        }
        // Fecha a janela depois da animação de saída.
        if let Some((_, at)) = self.ag.closing
            && now - at > 0.2
        {
            self.ag.closing = None;
        }
        if self.ag.closing.is_some() || now - self.ag.overlay_at < 0.4 || now - self.ag.menu_at < 0.25 {
            ctx.request_repaint();
        }
    }

    pub(super) fn open_overlay(&mut self, ctx: &egui::Context, which: Overlay) {
        if self.ag.overlay == Some(which) {
            self.close_overlay(ctx);
            return;
        }
        self.page = Page::Home;
        self.ag.overlay = Some(which);
        self.ag.overlay_at = ctx.input(|i| i.time);
        self.ag.closing = None;
        if which == Overlay::Uso {
            let account = self.current_account();
            let key = format!("claude:{}", account.id);
            let fresh = self.ag.limits_at.get(&key).is_some_and(|at| self.ag.overlay_at - at < 60.0);
            if !fresh {
                self.refresh_claude(ctx, &account);
            }
            self.usage_force = true;
        }
        if which == Overlay::Anexo {
            self.ag.attach_query.clear();
        }
    }

    pub(super) fn close_overlay(&mut self, ctx: &egui::Context) {
        if let Some(which) = self.ag.overlay.take() {
            self.ag.closing = Some((which, ctx.input(|i| i.time)));
        }
    }

    /// A conta da thread aberta, ou a escolhida para as threads novas.
    pub(super) fn current_account(&self) -> Account {
        let id = self.current.as_ref().and_then(|id| self.threads.iter().find(|t| &t.id == id)).map(|t| t.account.clone()).unwrap_or_default();
        self.account_of(&id)
    }

    /// O plano já lido de uma conta (`Max`, `Pro`, `Console (API)`), ou vazio.
    pub(super) fn ag_plan(&self, id: &str) -> String {
        self.ag.status.get(id).map(contas::plan_label).unwrap_or_default()
    }

    /// "Claude Max", "Sett · Claude Max"… (ver `contas::account_title`).
    pub(super) fn ag_title(&self, account: &Account) -> String {
        contas::account_title(account, self.ag.status.get(&account.id))
    }

    pub(super) fn set_account(&mut self, ctx: &egui::Context, id: &str) {
        self.ag.account = id.to_owned();
        if let Some(index) = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c))
            && matches!(&self.threads[index].target, Target::Cli { label } | Target::Agent { cli: label, .. } if is_claude(label))
        {
            if self.threads[index].account != id {
                // Outra conta é outra pasta de sessões: a conversa continua numa sessão nova, como o "restart" do t3code.
                self.threads[index].account = id.to_owned();
                self.threads[index].session = None;
                let name = self.account_of(id).name;
                self.threads[index].messages.push(Message { role: Role::Note, text: format!("Conta do Claude trocada para {name}. A próxima mensagem abre uma sessão nova nessa conta."), ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
                self.save_threads();
            }
        }
        let account = self.account_of(id);
        if !self.ag.status.contains_key(&account.id) {
            self.refresh_claude(ctx, &account);
        }
        self.remember_padroes();
    }

    // ------------------------------------------------------------------------------------------------------------
    // Janelas dentro do Início
    // ------------------------------------------------------------------------------------------------------------

    /// Desenha a janela aberta (ou a que está fechando) por cima do Início, com o véu e a animação do t3code.
    pub(super) fn overlay_ui(&mut self, ctx: &egui::Context, area: Rect) {
        let now = ctx.input(|i| i.time);
        let m = motion::get(ctx);
        let (which, t) = match (self.ag.overlay, self.ag.closing) {
            (Some(w), _) => (w, if m.on { motion::ease_drawer(progress(now, self.ag.overlay_at, 0.32)) } else { 1.0 }),
            (None, Some((w, at))) => (w, if m.on { 1.0 - ease_out_cubic(progress(now, at, 0.18)) } else { 0.0 }),
            (None, None) => return,
        };
        if t <= 0.001 {
            return;
        }
        // Véu: escurece o Início (o balão do anexo não escurece) e fecha ao clicar fora.
        let veil_id = Id::new("t3-veu");
        let painter = ctx.layer_painter(LayerId::new(Order::Middle, veil_id));
        let veil = match which {
            Overlay::Anexo => 0.0,
            Overlay::Uso => 0.16,
            Overlay::Automacao | Overlay::Git | Overlay::Captura | Overlay::Projeto | Overlay::Previa => 0.26,
        };
        painter.rect_filled(area, 0, if crate::tema::escuro() { Color32::BLACK } else { NAVY }.gamma_multiply(veil * t));
        let mut close = false;
        egui::Area::new(veil_id).order(Order::Middle).fixed_pos(area.min).show(ctx, |ui| {
            let response = ui.allocate_rect(Rect::from_min_size(area.min, area.size()), Sense::click());
            if response.clicked() && self.ag.overlay.is_some() {
                close = true;
            }
        });
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && self.ag.overlay.is_some() && self.ag.menu.is_empty() {
            close = true;
        }
        // Geometria de cada janela, como nos mockups: gaveta colada à direita, painel no centro, balão do clipe.
        let mut tail: Option<f32> = None;
        let (rect, offset, radius) = match which {
            Overlay::Uso => {
                let width = 450.0_f32.min(area.width() - 40.0);
                let rect = Rect::from_min_max(pos2(area.right() - width, area.top()), area.right_bottom());
                (rect, vec2((width + 30.0) * (1.0 - t), 0.0), CornerRadius { nw: 22, sw: 22, ne: 0, se: 0 })
            }
            Overlay::Automacao => {
                let width = 860.0_f32.min(area.width() - 50.0);
                let height = (area.height() - 70.0).min(600.0);
                let rect = Rect::from_center_size(area.center(), vec2(width, height));
                (rect, vec2(0.0, 18.0 * (1.0 - t)), CornerRadius::same(12))
            }
            Overlay::Previa => {
                let width = 1240.0_f32.min(area.width() - 40.0);
                let height = (area.height() - 50.0).min(820.0);
                let rect = Rect::from_center_size(area.center(), vec2(width, height));
                (rect, vec2(0.0, 18.0 * (1.0 - t)), CornerRadius::same(12))
            }
            Overlay::Git | Overlay::Captura | Overlay::Projeto => {
                let width = 680.0_f32.min(area.width() - 50.0);
                let height = (area.height() - 70.0).min(640.0);
                let rect = Rect::from_center_size(area.center(), vec2(width, height));
                (rect, vec2(0.0, 18.0 * (1.0 - t)), CornerRadius::same(12))
            }
            Overlay::Anexo => {
                let width = 520.0_f32.min(area.width() - 24.0);
                let height = 380.0_f32.min(area.height() - 120.0);
                let clip = self.ag.clip_rect.unwrap_or(Rect::from_center_size(pos2(area.center().x, area.bottom() - 80.0), Vec2::splat(36.0)));
                let left = (clip.center().x - width + 70.0).clamp(area.left() + 12.0, area.right() - width - 12.0);
                let top = (clip.top() - 16.0 - height).max(area.top() + 8.0);
                tail = Some(clip.center().x);
                (Rect::from_min_size(pos2(left, top), vec2(width, height)), vec2(0.0, 10.0 * (1.0 - t)), CornerRadius::same(12))
            }
        };
        let rect = rect.translate(offset);
        egui::Area::new(Id::new(("t3-janela", which as u8))).order(Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
            ui.set_max_width(rect.width());
            ui.multiply_opacity(t);
            let frame = Frame::new()
                .fill(c_paper())
                .stroke(Stroke::new(1.0_f32, c_line()))
                .corner_radius(radius)
                .shadow(Shadow { offset: [0, 10], blur: 28, spread: 0, color: c_ink().gamma_multiply(0.16) })
                .inner_margin(Margin { left: 18, right: 14, top: 14, bottom: 12 })
                .show(ui, |ui| {
                    ui.set_width(rect.width() - 40.0);
                    ui.set_max_width(rect.width() - 40.0);
                    ui.set_height(rect.height() - 32.0);
                    ui.horizontal(|ui| {
                        let (title, size) = match which {
                            Overlay::Uso => ("Uso", 28.0),
                            Overlay::Automacao => ("Automações", 28.0),
                            Overlay::Anexo => ("Anexar contexto", 20.0),
                            Overlay::Git => ("Commit e PR", 28.0),
                            Overlay::Captura => ("Guardar na memória", 28.0),
                            Overlay::Projeto => ("Configurar o projeto", 28.0),
                            Overlay::Previa => ("Prévia do site", 28.0),
                        };
                        ui.label(display(title, size, c_ink()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if close_button(ui).on_hover_text("Fechar (Esc)").clicked() {
                                close = true;
                            }
                            if which == Overlay::Uso {
                                let account = self.current_account();
                                let busy = self.ag.loading.contains(&format!("claude:{}", account.id));
                                if busy {
                                    ui.spinner();
                                } else if outline_button(ui, Some(Icon::Refresh), "Atualizar agora", false).on_hover_text("Relê a conta do Claude (/usage, sem gastar cota) e o ChatGPT pela conta.").clicked() {
                                    self.refresh_claude(ui.ctx(), &account);
                                    self.usage_force = true;
                                }
                            }
                        });
                    });
                    if which != Overlay::Anexo {
                        divider(ui);
                    }
                    let footer = if matches!(which, Overlay::Anexo | Overlay::Git | Overlay::Captura | Overlay::Projeto | Overlay::Previa) { 0.0 } else { 74.0 };
                    let body = (ui.available_height() - footer).max(80.0);
                    egui::ScrollArea::vertical().id_salt(("t3-janela-rolagem", which as u8)).max_height(body).auto_shrink([false, false]).show(ui, |ui| match which {
                        Overlay::Uso => {
                            self.usage_body(ui, true);
                            divider(ui);
                            self.history_compact(ui);
                        }
                        Overlay::Automacao => self.automation_body(ui),
                        Overlay::Anexo => self.attach_body(ui),
                        Overlay::Git => self.git_body(ui),
                        Overlay::Captura => self.capture_body(ui),
                        Overlay::Projeto => self.project_body(ui),
                        Overlay::Previa => self.preview_body(ui),
                    });
                    match which {
                        Overlay::Uso => {
                            divider(ui);
                            let key = format!("claude:{}", self.current_account().id);
                            let text = match self.ag.limits_at.get(&key) {
                                Some(at) => format!("atualizado há {}", ago(now - at)),
                                None => "ainda sem leitura desta conta".into(),
                            };
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                icon(ui.painter(), r, Icon::Refresh, c_muted());
                                ui.label(RichText::new(text).size(13.0).color(c_muted()));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.add(egui::Label::new(RichText::new("Abrir a aba inteira").size(13.0).color(crate::tema::c_link()).underline()).sense(Sense::click())).clicked() {
                                        self.page = Page::Apps;
                                        close = true;
                                    }
                                });
                            });
                        }
                        Overlay::Automacao => {
                            ui.add_space(6.0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if outline_button(ui, Some(Icon::External), "Abrir a aba inteira", false).clicked() {
                                    self.page = Page::Auto;
                                    close = true;
                                }
                            });
                        }
                        Overlay::Anexo | Overlay::Git | Overlay::Captura | Overlay::Projeto | Overlay::Previa => {}
                    }
                })
                .response;
            // A ponta do balão, apontando para o clipe.
            if let Some(x) = tail {
                let x = x.clamp(frame.rect.left() + 30.0, frame.rect.right() - 30.0);
                let base = frame.rect.bottom() - 1.0;
                let points = vec![pos2(x - 11.0, base), pos2(x + 11.0, base), pos2(x, base + 14.0)];
                ui.painter().add(egui::Shape::convex_polygon(points.clone(), c_paper(), Stroke::NONE));
                ui.painter().line_segment([points[0], points[2]], Stroke::new(1.0_f32, c_line()));
                ui.painter().line_segment([points[1], points[2]], Stroke::new(1.0_f32, c_line()));
            }
        });
        if close {
            self.close_overlay(ctx);
        }
        // Uma ação que abriu um formulário das esteiras fecha a janela, para o formulário ficar à frente.
        if (self.editor.is_some() || self.confirm.is_some() || self.linker.is_some() || self.creator.as_ref().is_some_and(|c| !c.inline)) && self.ag.overlay == Some(Overlay::Automacao) {
            self.close_overlay(ctx);
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // Uso: conta, modelo, contexto e limites
    // ------------------------------------------------------------------------------------------------------------

    /// O corpo do Uso, no Início (`compact`) e no topo da aba Uso.
    pub(super) fn usage_body(&mut self, ui: &mut Ui, compact: bool) {
        let ctx = ui.ctx().clone();
        let now_secs = utc_now();
        let current = self.current.as_ref().and_then(|id| self.threads.iter().position(|t| &t.id == id));
        let target = current.map(|i| self.threads[i].target.clone()).or_else(|| self.target.clone());
        let cli = match &target {
            Some(Target::Cli { label }) | Some(Target::Agent { cli: label, .. }) => Some(label.clone()),
            _ => None,
        };
        // --- Conta do Claude: a conta escolhida num seletor e "+ Adicionar conta" ao lado.
        section_title(ui, "Conta do Claude");
        let selected = self.current_account();
        let status = self.ag.status.get(&selected.id).cloned();
        ui.horizontal(|ui| {
            let label = contas::account_title(&selected, status.as_ref());
            let pick = select_box(ui, &self.logos, Some(crate::ecosystem::Logo::Claude), &label, 0.0);
            Popup::menu(&pick).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                ui.set_min_width(300.0);
                for account in self.ag.accounts.clone() {
                    let st = self.ag.status.get(&account.id).cloned();
                    let plan = st.as_ref().map(contas::plan_label).unwrap_or_else(|| "estado não lido".into());
                    let email = st.as_ref().map(|s| s.email.clone()).unwrap_or_default();
                    let text = format!("{} · {plan}{}", account.name, if email.is_empty() { String::new() } else { format!("  ·  {email}") });
                    if ui.selectable_label(account.id == selected.id, text).clicked() {
                        self.set_account(&ctx, &account.id);
                        ui.close();
                    }
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if outline_button(ui, Some(Icon::Plus), "Adicionar conta", self.ag.adding).clicked() {
                    self.ag.adding = !self.ag.adding;
                }
            });
        });
        let email = status.as_ref().map(|s| s.email.clone()).unwrap_or_default();
        let place = if selected.is_default() { "~/.claude".to_string() } else { short_path(&selected.dir) };
        ui.label(RichText::new(if email.is_empty() { place } else { format!("{place} · {email}") }).size(12.0).color(c_muted()));
        if status.as_ref().is_some_and(|s| !s.logged_in) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Esta conta ainda não tem login.").size(12.5).color(CORAL));
                if small_btn(ui, "Entrar").clicked()
                    && let Some(exe) = self.claude_exe()
                {
                    match contas::open_login(&exe, &selected, false) {
                        Ok(()) => self.notice("Um console abriu com o login do Claude. Depois de entrar, clique em Atualizar agora.", false),
                        Err(e) => self.notice(format!("Não abri o login: {e}"), true),
                    }
                }
            });
        }
        if self.ag.adding {
            let open = ctx.animate_bool_with_time(Id::new("adicionar-conta"), true, if motion::get(&ctx).on { 0.2 } else { 0.0 });
            ui.scope(|ui| {
                ui.multiply_opacity(open);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    ui.add(egui::TextEdit::singleline(&mut self.ag.new_account).margin(Margin::symmetric(10, 7)).hint_text("Nome da conta").desired_width(150.0));
                    let ready = !self.ag.new_account.trim().is_empty();
                    if ui.add_enabled(ready, egui::Button::new(bold("Assinatura", 13.0, DEEP)).fill(MINT).corner_radius(CONTROL_RADIUS)).on_hover_text("Cria uma pasta de configuração só desta conta e abre o login do Claude.").clicked() {
                        self.add_account(false);
                        self.ag.adding = false;
                    }
                    if ui.add_enabled(ready, egui::Button::new(bold("Console (API)", 13.0, c_ink())).fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS)).on_hover_text("Conta cobrada por uso no Anthropic Console.").clicked() {
                        self.add_account(true);
                        self.ag.adding = false;
                    }
                });
            });
        }
        if !compact {
            ui.label(RichText::new("Cada conta é uma pasta de configuração do Claude Code (CLAUDE_CONFIG_DIR). Trocar a conta de uma thread abre uma sessão nova nela.").size(12.0).color(c_muted()));
        }
        divider(ui);

        // --- Modelo desta thread e esforço, lado a lado.
        if let Some(cli) = &cli {
            self.ensure_catalog(&ctx, cli);
            self.resolve_model(cli);
            let catalog = self.t3.catalog(cli).cloned();
            let running = current.is_some_and(|i| self.runs.contains_key(&self.threads[i].id));
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    section_title(ui, if current.is_some() { "Modelo desta thread" } else { "Modelo da thread nova" });
                    let label = match &catalog {
                        None => "Lendo os modelos…".to_string(),
                        Some(c) if self.t3.model.is_empty() => c
                            .default_model
                            .as_ref()
                            .and_then(|d| c.models.iter().find(|m| &m.id == d))
                            .map(|m| format!("Padrão · {}", m.label))
                            .unwrap_or_else(|| "Padrão do CLI".into()),
                        Some(c) => c.models.iter().find(|m| m.id == self.t3.model).map(|m| m.label.clone()).unwrap_or_else(|| crate::t3::models::versioned_label(&self.t3.model, "")),
                    };
                    let pick = select_box(ui, &self.logos, Some(crate::ecosystem::harness_logo(cli)), &label, 200.0);
                    if let Some(catalog) = &catalog {
                        Popup::menu(&pick).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                            ui.set_min_width(230.0);
                            for model in &catalog.models {
                                if menu_row(ui, &self.logos, Some(crate::ecosystem::harness_logo(cli)), &model.label, self.t3.model == model.id).on_hover_text(&model.id).clicked() {
                                    self.pick_model(model.id.clone());
                                    ui.close();
                                }
                            }
                        });
                    }
                });
                if let Some(catalog) = &catalog {
                    let efforts = catalog.efforts_for((!self.t3.model.is_empty()).then_some(self.t3.model.as_str())).to_vec();
                    if !efforts.is_empty() {
                        ui.add_space(10.0);
                        let (sep, _) = ui.allocate_exact_size(vec2(1.0, 62.0), Sense::hover());
                        ui.painter().line_segment([sep.center_top() + vec2(0.0, 22.0), sep.center_bottom()], Stroke::new(1.0_f32, c_line()));
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            section_title(ui, "Esforço");
                            ui.horizontal(|ui| {
                                let current_effort = if self.t3.effort.is_empty() { catalog.default_effort.clone().or_else(|| efforts.iter().find(|e| *e == "medium").cloned()) } else { Some(self.t3.effort.clone()) };
                                effort_bars(ui, &efforts, current_effort.as_deref());
                                let label = if self.t3.effort.is_empty() { "Padrão".to_string() } else { crate::t3::models::effort_label(&self.t3.effort) };
                                let pick = select_box(ui, &self.logos, None, &label, 100.0);
                                Popup::menu(&pick).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                                    ui.set_min_width(180.0);
                                    if menu_row(ui, &self.logos, None, "Padrão", self.t3.effort.is_empty()).clicked() {
                                        self.set_effort(String::new());
                                        ui.close();
                                    }
                                    for effort in &efforts {
                                        if menu_row(ui, &self.logos, None, &crate::t3::models::effort_label(effort), &self.t3.effort == effort).on_hover_text(effort_hint(effort)).clicked() {
                                            self.set_effort(effort.clone());
                                            ui.close();
                                        }
                                    }
                                });
                            });
                        });
                    }
                }
            });
            let note = if running { "Vale a partir da próxima mensagem; o turno atual continua no modelo dele." } else { "Vale a partir da próxima mensagem, na mesma conversa." };
            ui.label(RichText::new(note).size(12.0).color(c_muted()));
            divider(ui);
        }

        // --- Contexto e uso da thread
        if let Some(i) = current {
            let thread = &self.threads[i];
            if let Some(last) = thread.messages.iter().rev().find(|m| m.role == Role::Agent && m.context_used > 0) {
                section_title(ui, "Contexto da thread");
                let window = if last.context_window > 0 { last.context_window } else { limits::default_context_window(&last.model).unwrap_or(0) };
                context_bar(ui, last.context_used, window, &crate::t3::models::versioned_label(&last.model, ""));
                divider(ui);
            }
            if let Some(last) = thread.messages.iter().rev().find(|m| m.role == Role::Agent) {
                section_title(ui, "Medição do último turno");
                if let Some(details) = &last.usage_details {
                    ui.horizontal_wrapped(|ui| {
                        for (label, value) in [
                            ("Entrada nova", details.uncached),
                            ("Cache lido", details.cache_read),
                            ("Cache gravado", details.cache_write),
                            ("Raciocínio na saída", details.reasoning),
                        ] {
                            if let Some(value) = value {
                                ui.label(RichText::new(format!("{label}  {}", fontes::human_tokens(value))).size(12.0).color(c_muted()));
                            }
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    let attempts = format!("{} passos · {} falhas de ferramenta · {} erros do turno", last.tools.len(), last.tool_failures, last.run_errors);
                    ui.label(RichText::new(attempts).size(12.0).color(c_muted()));
                    if let Some(ms) = last.idle_ms {
                        ui.label(RichText::new(format!("Após {} de pausa", crate::t3::timeline::duration_label(ms))).size(12.0).color(c_muted()));
                    }
                    if let Some(ms) = last.first_text_ms {
                        ui.label(RichText::new(format!("Primeiro texto em {:.2} s", ms as f64 / 1000.0)).size(12.0).color(c_muted()));
                    }
                    if last.secs > 0.0 {
                        ui.label(RichText::new(format!("Turno em {:.2} s", last.secs)).size(12.0).color(c_muted()));
                    }
                });
                if let Some(result) = &last.verification {
                    ui.label(bold(result.label(), 12.0, if result.failed() { CORAL } else { TEAL }));
                    if result.failed() { ui.collapsing("Saída da verificação", |ui| { ui.label(&result.detail); }); }
                }
                divider(ui);
            }
            let mut by_model: Vec<crate::sessions::ModelUse> = Vec::new();
            for message in &thread.messages {
                for m in &message.models {
                    match by_model.iter_mut().find(|x| x.model == m.model) {
                        Some(x) => {
                            x.input_tokens += m.input_tokens;
                            x.output_tokens += m.output_tokens;
                            x.cost_usd += m.cost_usd;
                            x.details = x.details.take().zip(m.details.as_ref()).map(|(a, b)| {
                                let sum = |x: Option<u64>, y: Option<u64>| x.zip(y).map(|(x, y)| x.saturating_add(y));
                                crate::sessions::TokenDetails {
                                    uncached: sum(a.uncached, b.uncached),
                                    cache_read: sum(a.cache_read, b.cache_read),
                                    cache_write: sum(a.cache_write, b.cache_write),
                                    reasoning: sum(a.reasoning, b.reasoning),
                                }
                            });
                        }
                        None => by_model.push(m.clone()),
                    }
                }
            }
            if !by_model.is_empty() {
                section_title(ui, "Uso por modelo nesta thread");
                egui::Grid::new(("uso-modelos", &thread.id)).num_columns(4).spacing(vec2(14.0, 4.0)).show(ui, |ui| {
                    for m in &by_model {
                        ui.label(bold(crate::t3::models::versioned_label(&m.model, ""), 13.0, c_ink()));
                        let input = ui.label(RichText::new(format!("{} entrada", limits::tokens_short(m.input_tokens))).size(12.5).color(c_muted()));
                        if let Some(details) = &m.details {
                            let count = |n: Option<u64>| n.map(fontes::human_tokens).unwrap_or_else(|| "indisponível".into());
                            input.on_hover_text(format!("Sem leitura de cache {}\nCache lido {}\nCache gravado {}", count(details.uncached), count(details.cache_read), count(details.cache_write)));
                        }
                        ui.label(RichText::new(format!("{} saída", limits::tokens_short(m.output_tokens))).size(12.5).color(c_muted()));
                        ui.label(RichText::new(fontes::money(m.cost_usd)).size(12.5).color(c_muted())).on_hover_text("Preço de tabela que o CLI informa. Na assinatura, o que conta são os limites.");
                        ui.end_row();
                    }
                });
                divider(ui);
            }
        }

        // --- Limites das assinaturas, em cartões com uma linha por janela.
        let key = format!("claude:{}", selected.id);
        section_title(ui, if selected.is_default() { "Limites do Claude".to_string() } else { format!("Limites do Claude · {}", selected.name) }.as_str());
        let windows = self.ag.limits.get(&key).cloned().unwrap_or_default();
        if windows.is_empty() && !self.ag.loading.contains(&key) && !self.ag.limits_note.contains_key(&key) {
            // Primeira vez que a conta aparece: lê o uso uma vez (o /usage não gasta cota).
            self.refresh_claude(&ctx, &selected);
        }
        if windows.is_empty() {
            let note = self.ag.limits_note.get(&key).cloned().unwrap_or_else(|| if self.ag.loading.contains(&key) { "Lendo o uso da conta…".into() } else { "Sem leitura ainda. Clique em Atualizar agora.".into() });
            ui.label(RichText::new(note).size(12.5).color(c_muted()));
        } else {
            limits_card(ui, &windows, now_secs, TEAL);
        }
        let codex = self.codex_live.clone().or_else(|| self.fontes.as_ref().and_then(|f| f.subs.codex.clone()));
        if let Some(codex) = codex {
            divider(ui);
            section_title(ui, &format!("ChatGPT / Codex · {}", plan_name(&codex.plan)));
            limits_card(ui, &codex_windows(&codex), now_secs, TEAL);
            let source = if codex.live { "da conta, agora" } else { "do último turno gravado" };
            ui.label(RichText::new(format!("lido {source} · {}", codex.at)).size(11.5).color(c_muted()));
        }
        if let Some(desktop) = self.fontes.as_ref().and_then(|f| f.subs.desktop.clone()) {
            let list: Vec<Window> = [("five_hour", &desktop.five), ("seven_day", &desktop.week)]
                .into_iter()
                .filter_map(|(id, w)| {
                    w.as_ref().map(|w| {
                        let (label, minutes) = limits::claude_window(id);
                        Window { id: id.into(), label, used: w.pct, resets_at: None, minutes }
                    })
                })
                .collect();
            if !list.is_empty() {
                divider(ui);
                section_title(ui, "Claude Desktop");
                limits_card(ui, &list, now_secs, TEAL);
            }
        }
    }

    fn set_effort(&mut self, effort: String) {
        self.t3.effort = effort.clone();
        if let Some(i) = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c)) {
            self.threads[i].effort = effort;
            self.save_threads();
        }
        self.remember_padroes();
    }

    fn pick_model(&mut self, id: String) {
        let current = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c));
        self.t3.model = id.clone();
        self.t3.effort.clear();
        if let Some(i) = current {
            self.threads[i].model = id;
            self.threads[i].effort.clear();
            self.save_threads();
        }
        self.remember_padroes();
    }

    fn add_account(&mut self, console: bool) {
        let name = self.ag.new_account.trim().to_owned();
        let id = contas::new_id(&name, &self.ag.accounts);
        let Some(local) = &self.local else { return };
        let dir = local.data_path("claude-contas").join(&id);
        let account = Account { id: id.clone(), name: name.clone(), dir: dir.display().to_string() };
        self.ag.accounts.push(account.clone());
        self.save_accounts();
        self.ag.new_account.clear();
        match self.claude_exe().map(|exe| contas::open_login(&exe, &account, console)) {
            Some(Ok(())) => self.notice(format!("Conta “{name}” criada. Entre no console que abriu e clique em Atualizar agora."), false),
            Some(Err(e)) => self.notice(format!("Conta criada, mas não abri o login: {e}"), true),
            None => self.notice("Conta criada. Instale o Claude Code para entrar nela.", true),
        }
        self.ag.account = id;
    }

    // ------------------------------------------------------------------------------------------------------------
    // Automação dentro do Início
    // ------------------------------------------------------------------------------------------------------------

    fn automation_body(&mut self, ui: &mut Ui) {
        self.agenda_section(ui);
        let Some(fontes) = self.fontes.clone() else {
            ui.label(RichText::new("Lendo o OpenBot…").color(c_muted()));
            return;
        };
        if self.wizard_inline(ui, &fontes) {
            return;
        }
        let mut bots: Vec<_> = fontes.bots.to_vec();
        bots.sort_by_key(|b| std::cmp::Reverse(fontes.routines_of(&b.id).len()));
        if self.ag.auto_bot.is_none() {
            self.ag.auto_bot = bots.first().map(|b| b.id.clone());
        }
        let Some(bot) = self.ag.auto_bot.clone().and_then(|id| fontes.bots.iter().find(|b| b.id == id).cloned()) else {
            ui.label(RichText::new("Nenhum bot com rotina.").color(c_muted()));
            return;
        };
        // Bot escolhido e "+ Nova rotina", como no mockup.
        ui.horizontal(|ui| {
            let pick = select_box(ui, &self.logos, Some(crate::ecosystem::Logo::OpenBot), &bot.name, 210.0);
            Popup::menu(&pick).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                ui.set_min_width(240.0);
                for b in &bots {
                    let n = fontes.routines_of(&b.id).len();
                    if menu_row(ui, &self.logos, Some(crate::ecosystem::Logo::OpenBot), &format!("{} · {n} rotina{}", b.name, if n == 1 { "" } else { "s" }), b.id == bot.id).clicked() {
                        self.ag.auto_bot = Some(b.id.clone());
                        ui.close();
                    }
                }
            });
            ui.add_space(6.0);
            let (sep, _) = ui.allocate_exact_size(vec2(1.0, 30.0), Sense::hover());
            ui.painter().line_segment([sep.center_top(), sep.center_bottom()], Stroke::new(1.0_f32, c_line()));
            ui.add_space(6.0);
            if mint_button(ui, Icon::Plus, "Nova rotina").clicked() {
                self.creator = Some(esteiras_view::Creator::new(bot.clone(), true));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Margem à direita para a barra de rolagem não cortar o rótulo no canto.
                ui.add_space(14.0);
                let text = format!("{} · {}", crate::ecosystem::pretty(&bot.model), if bot.effort.is_empty() { "esforço padrão".into() } else { crate::t3::models::effort_label(&bot.effort).to_lowercase() });
                let room = ui.available_width().max(60.0);
                ui.label(RichText::new(fit_text(ui, &text, FontId::proportional(12.5), room)).size(12.5).color(c_muted()));
            });
        });
        ui.add_space(10.0);
        // Tabela: rotina, próxima execução, estado e ações.
        let routines: Vec<_> = fontes.routines_of(&bot.id).into_iter().cloned().collect();
        let now_stamp = crate::local::now_stamp();
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(0, 4)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let width = ui.available_width();
            let button_w = |label: &str| ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink()).size().x + 48.0;
            let actions_w = button_w("Editar") + button_w("Rodar agora") + 30.0 + 18.0;
            let (next_x, state_x, name_room, next_room) = routine_columns(width, actions_w);
            let cols = [16.0, next_x, state_x];
            let (head, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
            for (x, text) in cols.iter().zip(["Rotina", "Próxima execução", "Estado"]) {
                ui.painter().text(pos2(head.left() + x, head.center().y), Align2::LEFT_CENTER, text, font(13.0, "dm-bold"), c_muted());
            }
            for routine in &routines {
                let (row, _) = ui.allocate_exact_size(vec2(width, 58.0), Sense::hover());
                ui.painter().line_segment([pos2(row.left() + 12.0, row.top()), pos2(row.right() - 12.0, row.top())], Stroke::new(1.0_f32, c_line().gamma_multiply(0.7)));
                let left = row.left() + cols[0];
                icon(ui.painter(), Rect::from_center_size(pos2(left + 8.0, row.center().y), Vec2::splat(17.0)), Icon::Calendar, c_ink());
                let name = fit_text(ui, &routine.name, font(14.5, "dm-bold"), name_room);
                ui.painter().text(pos2(left + 26.0, row.center().y - 9.0), Align2::LEFT_CENTER, name, font(14.5, "dm-bold"), c_ink());
                let agenda = fit_text(ui, &fontes::describe_schedule(&routine.schedule), FontId::proportional(12.5), name_room);
                ui.painter().text(pos2(left + 26.0, row.center().y + 10.0), Align2::LEFT_CENTER, agenda, FontId::proportional(12.5), c_muted());
                let next = if !routine.active { "Próxima: —".to_string() } else { format!("Próxima: {}", friendly_next(&routine.next_run, &now_stamp)) };
                let next = fit_text(ui, &next, FontId::proportional(13.0), next_room);
                ui.painter().text(pos2(row.left() + cols[1], row.center().y), Align2::LEFT_CENTER, next, FontId::proportional(13.0), c_ink());
                // Chave Ativa/Pausada: pede confirmação, como Pausar/Retomar na aba Automações.
                let switch = Rect::from_min_size(pos2(row.left() + cols[2], row.center().y - 10.0), vec2(36.0, 20.0));
                let response = ui.interact(switch, ui.id().with(("chave", &routine.id)), Sense::click());
                let on = motion::toggle(ui.ctx(), response.id.with("v"), routine.active, 0.2);
                ui.painter().rect_filled(switch, 10, mix(c_line(), TEAL, on));
                ui.painter().circle_filled(pos2(switch.left() + 10.0 + 16.0 * on, switch.center().y), 7.5, Color32::WHITE);
                ui.painter().text(pos2(switch.right() + 8.0, row.center().y), Align2::LEFT_CENTER, if routine.active { "Ativa" } else { "Pausada" }, FontId::proportional(13.0), c_ink());
                if response.on_hover_text(if routine.active { "Pausar (pede confirmação)" } else { "Retomar (pede confirmação)" }).clicked() {
                    self.confirm = Some(esteiras_view::Confirm::Toggle(routine.clone()));
                }
                // Ações à direita: Rodar agora, Editar e o resto no "…".
                let mut x = row.right() - 12.0;
                let more = Rect::from_min_max(pos2(x - 30.0, row.center().y - 15.0), pos2(x, row.center().y + 15.0));
                x = more.left() - 6.0;
                let more_r = ui.interact(more, ui.id().with(("mais", &routine.id)), Sense::click());
                draw_outline(ui, more, more_r.hovered(), None, "", Some(Icon::More));
                Popup::menu(&more_r).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                    ui.set_min_width(200.0);
                    if ui.button("Ligar a outro bot…").clicked() {
                        self.linker = Some(esteiras_view::Linker { routine: routine.clone(), to: None, instruction: String::new() });
                        ui.close();
                    }
                    for link in fontes.flow_links.iter().filter(|l| l.routine_id == routine.id) {
                        if ui.button(format!("Desligar de {}", fontes.bot_label(&link.to))).clicked() {
                            self.confirm = Some(esteiras_view::Confirm::Unlink(routine.clone(), link.clone()));
                            ui.close();
                        }
                    }
                });
                for (label, which) in [("Editar", Icon::Pencil), ("Rodar agora", Icon::Play)] {
                    let w = ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink()).size().x + 48.0;
                    let r = Rect::from_min_max(pos2(x - w, row.center().y - 15.0), pos2(x, row.center().y + 15.0));
                    x = r.left() - 6.0;
                    let resp = ui.interact(r, ui.id().with((label, &routine.id)), Sense::click());
                    draw_outline(ui, r, resp.hovered(), Some(which), label, None);
                    let resp = labeled(resp, label);
                    if resp.clicked() {
                        if label == "Editar" {
                            self.open_editor(&fontes, routine);
                        } else {
                            self.confirm = Some(esteiras_view::Confirm::Run(routine.clone()));
                        }
                    }
                }
            }
        });
        // Esteiras do bot, em pílulas.
        let chains: Vec<_> = fontes.chains.iter().filter(|c| c.from == bot.id || c.to == bot.id).take(6).cloned().collect();
        if !chains.is_empty() {
            ui.add_space(10.0);
            Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(display("Esteiras", 19.0, c_ink()));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for chain in chains {
                        let text = format!("{}{ARROW}{}", fontes.bot_label(&chain.from), fontes.bot_label(&chain.to));
                        let galley = ui.painter().layout_no_wrap(text, font(13.0, "dm-bold"), c_ink());
                        let (r, resp) = ui.allocate_exact_size(galley.size() + vec2(30.0, 14.0), Sense::hover());
                        ui.painter().rect_filled(r, CONTROL_RADIUS, c_bright());
                        ui.painter().rect_stroke(r, CONTROL_RADIUS, Stroke::new(1.0_f32, c_line()), StrokeKind::Inside);
                        ui.painter().galley(r.center() - galley.size() / 2.0, galley, c_ink());
                        resp.on_hover_text(format!("{} mensagens em 30 dias", chain.count));
                    }
                });
            });
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Rodar agora usa a API local do OpenBot. Pausar, editar, criar e ligar viram um pedido ao Sett, com confirmação.").size(11.5).color(c_muted()));
    }

    // ------------------------------------------------------------------------------------------------------------
    // Anexo de contexto
    // ------------------------------------------------------------------------------------------------------------

    fn files_for(&mut self, ctx: &egui::Context, cwd: &str) -> Option<Arc<Vec<String>>> {
        if let Some(files) = self.ag.files.get(cwd) {
            return Some(files.clone());
        }
        if !cwd.is_empty() && self.ag.files_loading.insert(cwd.to_owned()) {
            let (sender, key, wake) = (self.sender(), cwd.to_owned(), ctx.clone());
            thread::spawn(move || {
                let files = composer::index_files(std::path::Path::new(&key));
                let _ = sender.send(UsageMsg::Files(key, files));
                wake.request_repaint();
            });
        }
        None
    }

    fn work_cwd(&self) -> String {
        self.current.as_ref().and_then(|id| self.threads.iter().find(|t| &t.id == id)).map(|t| t.cwd.clone()).unwrap_or_else(|| self.cwd.clone())
    }

    fn attach_body(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (i, label) in ["Arquivos", "Obsidian", "AI Memory", "Imagem"].into_iter().enumerate() {
                if chip(ui, label, self.ag.attach_tab == i as u8).clicked() {
                    self.ag.attach_tab = i as u8;
                }
            }
        });
        ui.add_space(8.0);
        if self.ag.attach_tab != 3 {
            // Campo de busca com a lupa, em moldura própria.
            let enter = Frame::new().fill(c_bright()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(10).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                    icon(ui.painter(), r, Icon::Search, c_muted());
                    let edit = ui.add(egui::TextEdit::singleline(&mut self.ag.attach_query).frame(false).hint_text("Buscar arquivo, nota ou memória… (@)").desired_width(f32::INFINITY));
                    if self.ag.overlay_at > ctx.input(|i| i.time) - 0.05 {
                        edit.request_focus();
                    }
                    edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                })
                .inner
            });
            if enter.inner && self.ag.attach_tab != 0 {
                self.search_scoped(&ctx, self.ag.attach_query.clone(), self.ag.attach_tab);
            }
        }
        ui.add_space(4.0);
        match self.ag.attach_tab {
            0 => {
                let cwd = self.work_cwd();
                match self.files_for(&ctx, &cwd) {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(format!("Lendo os arquivos de {}…", short_path(&cwd))).size(13.0).color(c_muted()));
                        });
                    }
                    Some(files) => {
                        let picks: Vec<String> = composer::rank_files(&files, &self.ag.attach_query, 30).into_iter().map(str::to_string).collect();
                        if picks.is_empty() {
                            ui.label(RichText::new("Nada com esse nome nesta pasta.").size(13.0).color(c_muted()));
                        }
                        for path in picks {
                            let (name, folder) = match path.rsplit_once('/') {
                                Some((dir, name)) => (name.to_string(), dir.to_string()),
                                None => (path.clone(), short_path(&cwd)),
                            };
                            if result_row(ui, Icon::File, &name, &folder).clicked() {
                                self.attach_file(&ctx, &cwd, &path);
                            }
                        }
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{} arquivos em {}", files.len(), short_path(&cwd))).size(11.5).color(c_muted()));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.add(egui::Label::new(RichText::new("Outro arquivo do computador…").size(12.5).color(crate::tema::c_link()).underline()).sense(Sense::click())).clicked() {
                                    self.pick_file_as_context(&ctx);
                                }
                            });
                        });
                    }
                }
            }
            1 | 2 => {
                let scope = self.ag.attach_tab;
                let mut shown = 0;
                let mut selected_hit = None;
                if let Some(hits) = &self.hits {
                    for (source, hit) in hits.iter().filter(|(source, _)| matches!((source, scope), (Source::Vault, 1) | (Source::Memory(_), 2))).take(20) {
                        shown += 1;
                        let place = hit.path.rsplit_once('/').map(|(d, _)| d.replace('/', " / ")).unwrap_or_else(|| if scope == 1 { "Obsidian".into() } else { "AI Memory".into() });
                        if result_row(ui, if scope == 1 { Icon::File } else { Icon::Memory }, &hit.title, &place).on_hover_text(&hit.path).clicked() {
                            selected_hit = Some((source.clone(), hit.clone()));
                        }
                    }
                }
                if let Some((source, hit)) = selected_hit {
                    self.t3.clip = true;
                    self.read(&ctx, source, hit);
                }
                let mut selected_path = None;
                if scope == 1
                    && let Some(docs) = &self.acervo
                {
                    let q = self.ag.attach_query.to_lowercase();
                    let limit = if shown > 0 { 5 } else { 12 };
                    for doc in docs.iter().filter(|d| q.is_empty() || d.title.to_lowercase().contains(&q) || d.path.to_lowercase().contains(&q)).take(limit) {
                        let title = if doc.title.is_empty() { &doc.path } else { &doc.title };
                        let place = doc.path.rsplit_once('/').map(|(d, _)| d.replace('/', " / ")).unwrap_or_default();
                        if result_row(ui, Icon::File, title, &place).on_hover_text(&doc.path).clicked() {
                            selected_path = Some(doc.path.clone());
                        }
                        shown += 1;
                    }
                }
                if let Some(path) = selected_path {
                    self.t3.clip = true;
                    self.read_vault_path(&ctx, path);
                }
                if shown == 0 {
                    ui.label(RichText::new("Digite e tecle Enter para buscar.").size(13.0).color(c_muted()));
                }
            }
            _ => {
                ui.label(RichText::new("A imagem vai junto com a próxima mensagem. No Codex ela entra como imagem do pedido; nos outros CLIs, o caminho vai no pedido para o agente abrir.").size(12.5).color(c_muted()));
                ui.add_space(4.0);
                if mint_button(ui, Icon::Plus, "Escolher imagem").clicked() {
                    self.pick_in_background(&ctx, super::segundo_plano::Dialog::Image, |d, path| {
                        if !d.ag.images.contains(&path) {
                            d.ag.images.push(path);
                        }
                    });
                }
                ui.add_space(6.0);
                if mint_button(ui, Icon::Eye, "Capturar uma janela").clicked() && !self.ag.janela_ocupada {
                    self.ag.janela_ocupada = true;
                    self.background(&ctx, crate::t3::captura_janela::listar, |d, result| {
                        d.ag.janela_ocupada = false;
                        match result {
                            Ok(lista) => d.ag.janelas = Some(lista),
                            Err(erro) => d.notice(erro, true),
                        }
                    });
                }
                let mut escolhida = None;
                if let Some(lista) = &self.ag.janelas {
                    if lista.is_empty() {
                        ui.label(RichText::new("Nenhuma janela com título aberta.").size(13.0).color(c_muted()));
                    }
                    for janela in lista.iter().take(12) {
                        if result_row(ui, Icon::Eye, &janela.titulo, &janela.processo).clicked() {
                            escolhida = Some(janela.clone());
                        }
                    }
                }
                if let Some(janela) = escolhida {
                    self.ag.janela_ocupada = true;
                    let pasta = std::env::temp_dir().join("rizoma-capturas");
                    let carimbo = crate::local::now_stamp();
                    self.background(&ctx, move || crate::t3::captura_janela::capturar(&janela, &pasta, &carimbo), |d, result| {
                        d.ag.janela_ocupada = false;
                        match result {
                            Ok(path) => {
                                d.ag.janelas = None;
                                if !d.ag.images.contains(&path) {
                                    d.ag.images.push(path);
                                }
                                d.notice("Janela capturada: vai com a próxima mensagem.", false);
                            }
                            Err(erro) => d.notice(erro, true),
                        }
                    });
                }
            }
        }
        if !self.contexts.is_empty() || !self.ag.images.is_empty() {
            ui.add_space(6.0);
            ui.label(bold("Vai com a próxima mensagem", 12.0, c_muted()));
            self.context_chips(ui);
        }
    }

    fn attach_file(&mut self, ctx: &egui::Context, cwd: &str, rel: &str) {
        let full = std::path::Path::new(cwd).join(rel);
        self.attach_file_in_background(ctx, full.display().to_string());
    }

    pub(super) fn push_context(&mut self, context: Context) {
        if !self.contexts.iter().any(|c| c.source == context.source) {
            self.contexts.push(context);
        }
    }

    /// As fichas do que vai com a próxima mensagem, com o x para tirar.
    pub(super) fn context_chips(&mut self, ui: &mut Ui) {
        let mut remove_ctx = None;
        let mut remove_img = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (i, context) in self.contexts.iter().enumerate() {
                if removable_chip(ui, Icon::File, &context.title, &context.source) {
                    remove_ctx = Some(i);
                }
            }
            for (i, image) in self.ag.images.iter().enumerate() {
                let name = std::path::Path::new(image).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if removable_chip(ui, Icon::Eye, &name, image) {
                    remove_img = Some(i);
                }
            }
        });
        if let Some(i) = remove_ctx {
            self.contexts.remove(i);
        }
        if let Some(i) = remove_img {
            self.ag.images.remove(i);
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // Compositor: menus @ e /, comandos e fila
    // ------------------------------------------------------------------------------------------------------------

    /// Antes de desenhar o compositor: as teclas do menu aberto (setas, Enter, Tab, Esc) são dele, não do texto.
    pub(super) fn menu_keys(&mut self, ui: &mut Ui) -> Option<usize> {
        if self.ag.menu.is_empty() {
            return None;
        }
        let n = self.ag.menu.len();
        let mut pick = None;
        ui.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                self.ag.menu_index = (self.ag.menu_index + 1) % n;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                self.ag.menu_index = (self.ag.menu_index + n - 1) % n;
            }
            if i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Tab) {
                pick = Some(self.ag.menu_index.min(n - 1));
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                self.ag.menu_hidden_for = Some(self.composer.clone());
                self.ag.menu.clear();
            }
        });
        pick
    }

    /// Depois do compositor: lê o gatilho na palavra do cursor e monta o menu. `picked` é o item escolhido pelo
    /// teclado neste quadro.
    pub(super) fn composer_menu(&mut self, ui: &mut Ui, edit: &egui::Response, picked: Option<usize>) {
        let ctx = ui.ctx().clone();
        let id = Id::new(COMPOSER_ID);
        if let Some(index) = picked
            && let Some(item) = self.ag.menu.get(index).cloned()
        {
            self.pick_menu(&ctx, item);
            return;
        }
        let cursor = egui::TextEdit::load_state(&ctx, id).and_then(|s| s.cursor.char_range()).map(|r| r.primary.index);
        let trigger = match cursor {
            Some(c) if edit.has_focus() => composer::detect_trigger(&self.composer, c),
            _ => None,
        };
        if self.ag.menu_hidden_for.as_deref() == Some(self.composer.as_str()) {
            self.ag.menu.clear();
            return;
        }
        self.ag.menu_hidden_for = None;
        let Some(trigger) = trigger else {
            self.ag.menu.clear();
            self.ag.menu_trigger = None;
            return;
        };
        let items: Vec<MenuItem> = match trigger.kind {
            TriggerKind::Slash => composer::rank_commands(&trigger.query)
                .into_iter()
                .map(|(name, arg, about)| MenuItem {
                    label: if arg.is_empty() { format!("/{name}") } else { format!("/{name} <{arg}>") },
                    detail: about.into(),
                    insert: format!("/{name}"),
                    run: arg.is_empty().then_some(name),
                })
                .collect(),
            TriggerKind::Path => {
                let cwd = self.work_cwd();
                match self.files_for(&ctx, &cwd) {
                    Some(files) => composer::rank_files(&files, &trigger.query, 8)
                        .into_iter()
                        .map(|p| MenuItem { label: p.rsplit('/').next().unwrap_or(p).to_string(), detail: p.to_string(), insert: format!("@{p}"), run: None })
                        .collect(),
                    None => vec![MenuItem { label: "Lendo os arquivos da pasta…".into(), detail: String::new(), insert: String::new(), run: None }],
                }
            }
        };
        if self.ag.menu_trigger.as_ref() != Some(&trigger) {
            if self.ag.menu.is_empty() {
                self.ag.menu_at = ctx.input(|i| i.time);
            }
            self.ag.menu_index = 0;
        }
        self.ag.menu_trigger = Some(trigger);
        self.ag.menu = items;
        if self.ag.menu.is_empty() {
            return;
        }
        // O menu sobe do compositor, como no t3code.
        let anchor = self.ag.composer_rect.unwrap_or(edit.rect);
        let m = motion::get(&ctx);
        let t = if m.on { motion::ease_drawer(progress(m.now, self.ag.menu_at, 0.18)) } else { 1.0 };
        let width = anchor.width().min(520.0);
        let height = self.ag.menu.len() as f32 * 40.0 + 14.0;
        let pos = pos2(anchor.left(), anchor.top() - height - 6.0 + 8.0 * (1.0 - t));
        let mut clicked = None;
        egui::Area::new(Id::new("t3-menu-compositor")).order(Order::Foreground).fixed_pos(pos).show(&ctx, |ui| {
            ui.multiply_opacity(t);
            Frame::new()
                .fill(c_card())
                .stroke(Stroke::new(1.0_f32, c_line()))
                .corner_radius(CONTROL_RADIUS)
                .shadow(Shadow { offset: [0, 6], blur: 22, spread: 0, color: c_ink().gamma_multiply(0.14) })
                .inner_margin(Margin::same(7))
                .show(ui, |ui| {
                    ui.set_width(width - 14.0);
                    for (i, item) in self.ag.menu.iter().enumerate() {
                        let (rect, response) = ui.allocate_exact_size(vec2(width - 14.0, 38.0), Sense::click());
                        let on = i == self.ag.menu_index || response.hovered();
                        if on {
                            ui.painter().rect_filled(rect, 9, MINT_LIGHT.gamma_multiply(0.7));
                        }
                        let which = if item.insert.starts_with('/') { Icon::Bolt } else { Icon::File };
                        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(14.0)), which, if on { c_ink() } else { c_muted() });
                        let label = ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, &item.label, font(13.5, "dm-bold"), c_ink());
                        let room = rect.right() - label.right() - 20.0;
                        if room > 40.0 && !item.detail.is_empty() {
                            let mut detail = item.detail.clone();
                            while detail.chars().count() > 6 && ui.painter().layout_no_wrap(detail.clone(), FontId::proportional(12.0), c_muted()).size().x > room {
                                detail = format!("…{}", detail.chars().skip(4).collect::<String>().trim_start_matches('…'));
                            }
                            ui.painter().text(pos2(rect.right() - 8.0, rect.center().y), Align2::RIGHT_CENTER, detail, FontId::proportional(12.0), c_muted());
                        }
                        if response.clicked() {
                            clicked = Some(item.clone());
                        }
                    }
                });
        });
        if let Some(item) = clicked {
            self.pick_menu(&ctx, item);
        }
    }

    fn pick_menu(&mut self, ctx: &egui::Context, item: MenuItem) {
        let Some(trigger) = self.ag.menu_trigger.clone() else { return };
        self.ag.menu.clear();
        self.ag.menu_trigger = None;
        if item.insert.is_empty() {
            return;
        }
        if let Some(name) = item.run {
            self.composer.clear();
            self.run_command(ctx, name, "");
            return;
        }
        let (text, cursor) = composer::apply_trigger(&self.composer, &trigger, &item.insert);
        self.composer = text;
        let id = Id::new(COMPOSER_ID);
        let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(cursor))));
        state.store(ctx, id);
        self.t3.focus_composer = true;
    }

    /// Roda um comando do compositor. Devolve falso quando o nome não é um comando.
    pub(super) fn run_command(&mut self, ctx: &egui::Context, name: &str, arg: &str) -> bool {
        let current = self.current.as_ref().and_then(|c| self.threads.iter().position(|t| &t.id == c));
        let cli = current
            .map(|i| self.threads[i].target.clone())
            .or_else(|| self.target.clone())
            .and_then(|t| match t {
                Target::Cli { label } | Target::Agent { cli: label, .. } => Some(label),
                Target::Bot { .. } => None,
            });
        match name {
            "modelo" => {
                let found = cli.as_deref().and_then(|c| self.t3.catalog(c)).and_then(|c| composer::match_model(&c.models, arg)).map(|m| (m.id.clone(), m.label.clone()));
                match found {
                    Some((id, label)) => {
                        self.pick_model(id);
                        self.notice(format!("Modelo: {label}. Vale a partir da próxima mensagem."), false);
                    }
                    None if arg.trim().is_empty() => self.open_overlay(ctx, Overlay::Uso),
                    None => self.notice(format!("Não achei o modelo “{arg}” neste CLI. Abra o Uso para ver a lista."), true),
                }
            }
            "esforco" => match composer::match_effort(arg) {
                Some(effort) => {
                    self.t3.effort = effort.to_owned();
                    if let Some(i) = current {
                        self.threads[i].effort = effort.to_owned();
                        self.save_threads();
                    }
                    self.notice(format!("Esforço: {}.", crate::t3::models::effort_label(effort).to_lowercase()), false);
                }
                None => self.notice("Use /esforco baixo, médio, alto, muito alto ou máximo.", true),
            },
            "conta" => {
                let wanted = crate::t3::keys::fold_query(arg);
                let found = self.ag.accounts.iter().find(|a| crate::t3::keys::fold_query(&a.name) == wanted || a.id == wanted).map(|a| a.id.clone());
                match found {
                    Some(id) => self.set_account(ctx, &id),
                    None => self.open_overlay(ctx, Overlay::Uso),
                }
            }
            "planejar" => self.set_mode("plan"),
            "criar" => self.set_mode("create"),
            "conversar" => self.set_mode("talk"),
            "limpar" => {
                if let Some(i) = current {
                    self.threads[i].session = None;
                    self.threads[i].messages.push(Message { role: Role::Note, text: "Sessão nova: a próxima mensagem começa sem o histórico da conversa no agente.".into(), ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
                    self.save_threads();
                }
            }
            "compactar" => {
                if cli.as_deref().is_some_and(is_claude) && current.is_some() {
                    self.composer = "/compact".into();
                    self.send(ctx);
                } else {
                    self.notice("Compactar existe no Claude Code, numa thread já aberta.", true);
                }
            }
            "novo" => self.new_thread(),
            "uso" => self.open_overlay(ctx, Overlay::Uso),
            "automacoes" => self.open_overlay(ctx, Overlay::Automacao),
            "contexto" => self.open_overlay(ctx, Overlay::Anexo),
            "diff" => self.t3.diff_open = !self.t3.diff_open,
            "terminal" => self.t3.term_open = !self.t3.term_open,
            _ => return false,
        }
        true
    }

    /// Edita a fila sem usar o compositor nem disparar um turno.
    pub(super) fn queue_ui(&mut self, ui: &mut Ui, index: usize) {
        let thread = &self.threads[index];
        if thread.queue.is_empty() {
            return;
        }
        let id = thread.id.clone();
        let running = self.runs.contains_key(&id);
        let editing = self.ag.queue_edits.contains_key(&id);
        let mut action = None;
        for (i, queued) in thread.queue.iter().enumerate() {
            let edit = self.ag.queue_edits.get_mut(&id).filter(|(row, _)| *row == i);
            Frame::new().fill(MINT_LIGHT.gamma_multiply(0.35)).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if let Some((_, draft)) = edit {
                    ui.add(egui::TextEdit::multiline(draft).desired_width(f32::INFINITY).desired_rows(2));
                    let valid = !draft.trim().is_empty() || !queued.contexts.is_empty() || !queued.images.is_empty();
                    ui.horizontal(|ui| {
                        if ui.add_enabled(valid, egui::Button::new("Salvar edição")).clicked() {
                            action = Some(QueueAction::SaveEdit);
                        }
                        if small_btn(ui, "Cancelar").clicked() {
                            action = Some(QueueAction::CancelEdit);
                        }
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    ui.label(bold(format!("Na fila {}", i + 1), 12.0, TEAL));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add_enabled(!editing, egui::Button::new("Tirar").small()).clicked() {
                            action = Some(QueueAction::Remove(i));
                        }
                        if ui.add_enabled(!editing, egui::Button::new("Editar").small()).clicked() {
                            action = Some(QueueAction::Edit(i));
                        }
                        if i == 0 {
                            let label = if running { "Enviar agora" } else { "Retomar fila" };
                            let hint = if running { "Interrompe o turno atual e envia esta mensagem." } else { "Envia a primeira mensagem que está na fila." };
                            if ui.add_enabled(!editing, egui::Button::new(label).small()).on_hover_text(hint).clicked() {
                                action = Some(QueueAction::Send);
                            }
                        }
                        let text = queued.text.lines().next().unwrap_or_default();
                        ui.add(egui::Label::new(RichText::new(text).size(13.0)).truncate()).on_hover_text(&queued.text);
                    });
                });
            });
            ui.add_space(4.0);
        }
        let Some(action) = action else { return };
        match action {
            QueueAction::Edit(i) => {
                self.ag.queue_edits.insert(id, (i, self.threads[index].queue[i].text.clone()));
            }
            QueueAction::SaveEdit | QueueAction::CancelEdit => {
                if let Some((i, draft)) = self.ag.queue_edits.remove(&id)
                    && matches!(action, QueueAction::SaveEdit)
                {
                    let text = draft.trim();
                    self.threads[index].queue[i].text = if text.is_empty() { "Leia os anexos.".into() } else { text.into() };
                    self.save_threads();
                }
                if self.ag.queue_ready.remove(&id) {
                    self.drain_queue(ui.ctx(), &id);
                }
            }
            QueueAction::Remove(i) => {
                self.threads[index].queue.remove(i);
                self.save_threads();
            }
            QueueAction::Send => {
                if let Some(run) = self.runs.get_mut(&id) {
                    run.restart_queue = true;
                    let is_cli = run.session.is_some();
                    self.stop_run(index);
                    if is_cli { return; }
                }
                self.drain_queue(ui.ctx(), &id);
            }
        }
    }

    /// Envia a próxima mensagem após sucesso ou após uma retomada explícita.
    pub(super) fn drain_queue(&mut self, ctx: &egui::Context, id: &str) {
        let Some(index) = self.threads.iter().position(|t| t.id == id) else { return };
        if self.threads[index].queue.is_empty() || self.runs.contains_key(id) {
            return;
        }
        // Se o turno terminar enquanto há uma edição, espera pelo salvar ou cancelar.
        if self.ag.queue_edits.contains_key(id) {
            self.ag.queue_ready.insert(id.to_owned());
            return;
        }
        let next = self.threads[index].queue.remove(0);
        self.dispatch_turn(ctx, index, next.text, next.contexts, next.images);
    }

    // ------------------------------------------------------------------------------------------------------------
    // Linha do tempo: raciocínio, tarefas, contexto e desfazer
    // ------------------------------------------------------------------------------------------------------------

    /// O bloco "Pensando…" / "Pensou": recolhido, mostra a primeira linha do raciocínio.
    pub(super) fn thinking_ui(&mut self, ui: &mut Ui, key: &str, message: &Message, live: bool) {
        if message.thinking.trim().is_empty() {
            return;
        }
        let id = Id::new(("pensou", key));
        let open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let flat: String = message.thinking.split_whitespace().collect::<Vec<_>>().join(" ");
        let head = if live && message.text.is_empty() { "Pensando" } else { "Pensou" };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), id.with("h"), response.hovered(), 0.12);
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), Vec2::splat(11.0)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, c_muted());
        let shine = if live { 0.55 + 0.45 * ((ui.ctx().input(|i| i.time) * 2.6) as f32).sin().abs() } else { 1.0 };
        let head_rect = ui.painter().text(pos2(rect.left() + 20.0, rect.center().y), Align2::LEFT_CENTER, head, font(13.0, "dm-bold"), mix(c_muted(), c_ink(), hover).gamma_multiply(shine));
        if !open {
            let room = rect.right() - head_rect.right() - 12.0;
            let mut preview = flat.clone();
            while preview.chars().count() > 10 && ui.painter().layout_no_wrap(preview.clone(), FontId::proportional(13.0), c_muted()).size().x > room {
                let keep = preview.chars().count() * 4 / 5;
                preview = format!("{}…", preview.chars().take(keep).collect::<String>().trim_end_matches('…'));
            }
            ui.painter().text(pos2(head_rect.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, preview, FontId::proportional(13.0), c_muted());
        }
        if response.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(id, !open));
        }
        if open {
            let shown = ui.ctx().animate_bool_with_time(id.with("abre"), true, if motion::get(ui.ctx()).on { 0.18 } else { 0.0 });
            Frame::new().inner_margin(Margin { left: 20, right: 0, top: 0, bottom: 4 }).show(ui, |ui| {
                ui.multiply_opacity(shown);
                ui.add(egui::Label::new(RichText::new(message.thinking.trim()).size(13.0).color(c_muted()).italics()).wrap().selectable(true));
            });
        }
        if live {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
    }

    /// O plano do agente (`TodoWrite` / `todo_list`): título com o progresso e cada passo com o estado.
    pub(super) fn todos_ui(&mut self, ui: &mut Ui, message: &Message) {
        if message.todos.is_empty() {
            return;
        }
        let done = message.todos.iter().filter(|t| t.status == "completed").count();
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(bold("Plano", 14.0, c_ink()));
                ui.label(RichText::new(format!("{done} de {}", message.todos.len())).size(12.5).color(c_muted()));
                let (bar, _) = ui.allocate_exact_size(vec2(90.0, 6.0), Sense::hover());
                ui.painter().rect_filled(bar, 3, c_line().gamma_multiply(0.6));
                let f = ui.ctx().animate_value_with_time(ui.id().with(("plano", message.at.as_str())), done as f32 / message.todos.len().max(1) as f32, 0.3);
                ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * f, bar.height())), 3, TEAL);
            });
            for todo in &message.todos {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
                let mark = Rect::from_center_size(pos2(rect.left() + 9.0, rect.center().y), Vec2::splat(13.0));
                match todo.status.as_str() {
                    "completed" => {
                        ui.painter().rect_filled(mark, 4, TEAL);
                        icon(ui.painter(), mark.shrink(1.5), Icon::Check, Color32::WHITE);
                    }
                    "in_progress" => {
                        ui.painter().rect_stroke(mark, 4, Stroke::new(1.4_f32, TEAL), StrokeKind::Inside);
                        ui.painter().rect_filled(mark.shrink(4.0), 2, TEAL);
                    }
                    _ => {
                        ui.painter().rect_stroke(mark, 4, Stroke::new(1.2_f32, c_muted()), StrokeKind::Inside);
                    }
                }
                let color = if todo.status == "completed" { c_muted() } else { c_ink() };
                ui.painter().text(pos2(rect.left() + 26.0, rect.center().y), Align2::LEFT_CENTER, &todo.text, FontId::proportional(13.5), color);
            }
        });
        ui.add_space(4.0);
    }

    /// "Desfazer este turno": volta a pasta ao ponto tirado antes dele (pede confirmação com um segundo clique).
    pub(super) fn revert_button(&mut self, ui: &mut Ui, index: usize, at: usize) {
        let thread = &self.threads[index];
        let Some(message) = thread.messages.get(at) else { return };
        if message.checkpoint.is_empty() || message.reverted || message.ok.is_none() || self.runs.contains_key(&thread.id) {
            return;
        }
        let key = format!("{}#{at}", thread.id);
        let confirming = self.ag.revert_confirm.as_deref() == Some(key.as_str());
        let label = if confirming { "Confirmar: desfazer?" } else { "Desfazer este turno" };
        if super::t3::ghost_button(ui, Icon::Refresh, label).on_hover_text("Volta os arquivos da pasta ao ponto de antes deste turno. Arquivos novos do agente saem; o índice do git não muda.").clicked() {
            if confirming {
                self.ag.revert_confirm = None;
                self.revert_turn(&ui.ctx().clone(), index, at);
            } else {
                self.ag.revert_confirm = Some(key);
            }
        }
    }

    fn revert_turn(&mut self, ctx: &egui::Context, index: usize, at: usize) {
        let (id, cwd, point) = {
            let t = &self.threads[index];
            (t.id.clone(), t.cwd.clone(), t.messages[at].checkpoint.clone())
        };
        self.notice("Desfazendo o turno…", false);
        // O git e os arquivos da pasta (Drive) ficam fora da thread da janela.
        self.background(ctx, move || crate::t3::checkpoint::restore(std::path::Path::new(&cwd), &point), move |d, result| {
            let Some(index) = d.thread_index(&id) else { return };
            match result {
                Ok(removed) => {
                    let thread = &mut d.threads[index];
                    if let Some(message) = thread.messages.get_mut(at) {
                        message.reverted = true;
                    }
                    let extra = if removed > 0 { format!(" {removed} arquivo(s) novo(s) do agente saíram.") } else { String::new() };
                    thread.messages.push(Message { role: Role::Note, text: format!("Turno desfeito: a pasta voltou ao ponto de antes dele.{extra}"), ok: Some(true), at: crate::local::now_stamp(), ..Default::default() });
                    thread.notice_next = "Observação: desfiz as alterações de arquivo do seu turno anterior; a pasta voltou ao estado de antes dele. Confira os arquivos antes de continuar.".into();
                    thread.adds = 0;
                    thread.dels = 0;
                    d.save_threads();
                    d.notice("Turno desfeito.", false);
                }
                Err(error) => d.notice(format!("Não desfiz: {error}"), true),
            }
        });
    }

    /// Anel do contexto em uso, no compositor (o medidor do t3code). Clique abre o Uso.
    pub(super) fn context_ring(&mut self, ui: &mut Ui, index: Option<usize>) {
        let Some(i) = index else { return };
        let Some(last) = self.threads[i].messages.iter().rev().find(|m| m.role == Role::Agent && m.context_used > 0) else { return };
        let window = if last.context_window > 0 { last.context_window } else { limits::default_context_window(&last.model).unwrap_or(0) };
        let Some((pct, tone)) = limits::context_level(last.context_used, window) else { return };
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
        let shown = ui.ctx().animate_value_with_time(response.id.with("v"), pct as f32, if motion::get(ui.ctx()).on { 0.5 } else { 0.0 });
        let color = match tone {
            2 => CORAL,
            1 => AMBER,
            _ => TEAL,
        };
        let c = rect.center();
        ui.painter().circle_stroke(c, 10.0, Stroke::new(3.0_f32, c_line().gamma_multiply(0.7)));
        let steps = 40;
        let end = shown / 100.0 * std::f32::consts::TAU;
        let points: Vec<egui::Pos2> = (0..=steps).map(|k| {
            let a = -std::f32::consts::FRAC_PI_2 + end * k as f32 / steps as f32;
            c + vec2(a.cos(), a.sin()) * 10.0
        }).collect();
        if shown > 0.5 {
            ui.painter().add(egui::Shape::line(points, Stroke::new(3.0_f32, color)));
        }
        let response = response.on_hover_text(format!(
            "Contexto: {:.0}% usado · {} de {} tokens{}",
            pct,
            limits::tokens_short(last.context_used),
            limits::tokens_short(window),
            if tone > 0 { " · perto do limite: o CLI compacta sozinho, ou use /compactar" } else { "" }
        ));
        if response.clicked() {
            self.open_overlay(ui.ctx(), Overlay::Uso);
        }
    }

    /// A entrada de cada mensagem nova: sobe e aparece (as que já estavam na tela ao abrir a thread não animam).
    pub(super) fn appear(&mut self, ui: &mut Ui, thread: &str, key: &str) -> f32 {
        let m = motion::get(ui.ctx());
        if !m.on {
            return 1.0;
        }
        let first_view = self.ag.seen_threads.insert(thread.to_owned());
        let at = *self.ag.seen.entry(key.to_owned()).or_insert(if first_view { -100.0 } else { m.now });
        let t = ease_out_cubic(progress(m.now, at, 0.35));
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        t
    }

    /// Marca as mensagens de uma thread como já vistas (ao abrir uma thread com histórico).
    pub(super) fn mark_seen(&mut self, thread: &Thread) {
        if self.ag.seen_threads.insert(thread.id.clone()) {
            for at in 0..thread.messages.len() {
                self.ag.seen.insert(format!("{}#{at}", thread.id), -100.0);
            }
        }
    }
}

// ----------------------------------------------------------------------------------------------------------------
// Peças de desenho
// ----------------------------------------------------------------------------------------------------------------


pub(super) fn section_title(ui: &mut Ui, text: &str) {
    ui.label(display(text, 18.0, c_ink()));
    ui.add_space(4.0);
}

pub(super) fn ago(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else {
        format!("{} h", s / 3600)
    }
}

fn short_path(path: &str) -> String {
    let parts: Vec<&str> = path.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
    if parts.len() <= 3 { path.to_owned() } else { format!("…/{}", parts[parts.len() - 2..].join("/")) }
}

/// Linha de limite: o desenho vive em `extras::limit_row` (padrão do Claude: mostra o usado).
fn limit_line(ui: &mut Ui, w: &Window, now: i64, tone: Color32) {
    super::extras::limit_row(ui, w, now, tone);
}

/// Cartão com uma linha por janela de limite.
fn limits_card(ui: &mut Ui, windows: &[Window], now: i64, tone: Color32) {
    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(14, 6)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        for w in windows {
            limit_line(ui, w, now, tone);
        }
    });
}

/// Barra do contexto da thread, com o tom de aviso do t3code (80% e 90%).
fn context_bar(ui: &mut Ui, used: u64, window: u64, model: &str) {
    let Some((pct, tone)) = limits::context_level(used, window) else {
        ui.label(RichText::new(format!("{} tokens em uso", limits::tokens_short(used))).size(12.5).color(c_muted()));
        return;
    };
    let width = ui.available_width();
    let (row, response) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
    let text = format!("{} de {} tokens", limits::tokens_short(used), limits::tokens_short(window));
    let label = ui.painter().layout_no_wrap(text.clone(), FontId::proportional(13.5), c_ink());
    let bar = Rect::from_min_max(pos2(row.left(), row.center().y - 4.0), pos2(row.right() - label.size().x - 14.0, row.center().y + 4.0));
    let color = match tone {
        2 => CORAL,
        1 => AMBER,
        _ => TEAL,
    };
    let shown = ui.ctx().animate_value_with_time(ui.id().with("contexto"), pct as f32 / 100.0, if motion::get(ui.ctx()).on { 0.6 } else { 0.0 });
    ui.painter().rect_filled(bar, 4, c_line().gamma_multiply(0.55));
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * shown, bar.height())), 4, color);
    ui.painter().galley(pos2(row.right() - label.size().x, row.center().y - label.size().y / 2.0), label, c_ink());
    response.on_hover_text(format!("{pct:.0}% da janela de contexto · {model}"));
}

/// Resultado de busca em duas linhas: ícone, título e onde fica.
fn result_row(ui: &mut Ui, which: Icon, title: &str, place: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.1);
    ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 9, MINT_LIGHT.gamma_multiply(0.45 * hover));
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(18.0)), which, c_ink());
    let room = rect.width() - 56.0;
    let title = fit_text(ui, title, font(14.5, "dm-bold"), room);
    ui.painter().text(pos2(rect.left() + 44.0, rect.center().y - 9.0), Align2::LEFT_CENTER, title, font(14.5, "dm-bold"), c_ink());
    let place = fit_text(ui, place, FontId::proportional(12.5), room);
    ui.painter().text(pos2(rect.left() + 44.0, rect.center().y + 10.0), Align2::LEFT_CENTER, place, FontId::proportional(12.5), c_muted());
    ui.painter().line_segment([pos2(rect.left() + 8.0, rect.bottom()), pos2(rect.right() - 8.0, rect.bottom())], Stroke::new(1.0_f32, c_line().gamma_multiply(0.6)));
    response
}

/// Corta o texto com reticências para caber em `max` pixels.
fn fit_text(ui: &Ui, text: &str, font_id: FontId, max: f32) -> String {
    let mut out = text.to_owned();
    while out.chars().count() > 4 && ui.painter().layout_no_wrap(out.clone(), font_id.clone(), c_ink()).size().x > max {
        let keep = out.chars().count().saturating_sub(3);
        out = format!("{}…", out.chars().take(keep).collect::<String>().trim_end_matches('…').trim_end());
    }
    out
}

/// Colunas da tabela de rotinas dado o espaço: (x da próxima execução, x do estado, largura do nome, largura da
/// próxima execução). Nada passa para debaixo das ações da direita, que ocupam `actions_w`.
pub(super) fn routine_columns(width: f32, actions_w: f32) -> (f32, f32, f32, f32) {
    let state_w = 100.0;
    let right = actions_w + 12.0;
    let state_x = width - right - state_w - 8.0;
    let next_room = ((state_x - 16.0) * 0.38).clamp(96.0, 156.0);
    let next_x = state_x - 12.0 - next_room;
    let name_room = (next_x - 16.0 - 26.0 - 12.0).max(40.0);
    (next_x, state_x, name_room, next_room)
}

/// Separador fino entre as seções das janelas.
pub(super) fn divider(ui: &mut Ui) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
    ui.add_space(8.0);
}

/// Contorno de botão em pílula (desenho), com ícone e rótulo, ou só um ícone no centro.
fn draw_outline(ui: &Ui, rect: Rect, hovered: bool, lead: Option<Icon>, label: &str, center: Option<Icon>) {
    let h = motion::toggle(ui.ctx(), ui.id().with(("contorno", rect.min.x as i32, rect.min.y as i32)), hovered, 0.12);
    // `Button variant="outline"` do t3code: raio de 8 px, branco, borda neutra que escurece no hover.
    ui.painter().rect_filled(rect, CONTROL_RADIUS as f32, mix(c_bright(), mix(c_card(), c_ink(), 0.04), h));
    ui.painter().rect_stroke(rect, CONTROL_RADIUS as f32, Stroke::new(1.0_f32, hover_line(h)), StrokeKind::Inside);
    if let Some(which) = center {
        icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(14.0)), which, c_ink());
        return;
    }
    let mut x = rect.left() + 14.0;
    if let Some(which) = lead {
        icon(ui.painter(), Rect::from_center_size(pos2(x + 6.0, rect.center().y), Vec2::splat(13.0)), which, c_ink());
        x += 20.0;
    }
    ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, font(13.0, "dm-bold"), c_ink());
}

/// Botão em pílula branca com contorno (Atualizar agora, Adicionar conta, Abrir a aba inteira).
pub(super) fn outline_button(ui: &mut Ui, lead: Option<Icon>, label: &str, active: bool) -> egui::Response {
    let w = ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink()).size().x + if lead.is_some() { 44.0 } else { 24.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    draw_outline(ui, rect, response.hovered() || active, lead, label, None);
    labeled(response, label)
}

/// Botão menta em pílula (Nova rotina, Escolher imagem).
pub(super) fn mint_button(ui: &mut Ui, lead: Icon, label: &str) -> egui::Response {
    let w = ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink()).size().x + 46.0;
    let (rect, response) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    let press = if response.is_pointer_button_down_on() { 0.97 } else { 1.0 };
    let r = Rect::from_center_size(rect.center(), rect.size() * press);
    ui.painter().rect_filled(r, CONTROL_RADIUS, mix(MINT, MINT_LIGHT, h));
    icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), Vec2::splat(13.0)), lead, DEEP);
    ui.painter().text(pos2(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, label, font(13.0, "dm-bold"), DEEP);
    labeled(response, label)
}

/// Caixa de seleção com logo, rótulo e seta (abre um menu).
fn select_box(ui: &mut Ui, logos: &Logos, logo: Option<crate::ecosystem::Logo>, label: &str, min_width: f32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink());
    let lead = if logo.is_some() { 28.0 } else { 0.0 };
    let w = (galley.size().x + lead + 44.0).max(min_width);
    let (rect, response) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    ui.painter().rect_filled(rect, CONTROL_RADIUS, c_bright());
    ui.painter().rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0_f32, hover_line(h)), StrokeKind::Inside);
    if let Some(logo) = logo {
        crate::ecosystem::draw_logo(ui.painter(), logos, logo, Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(18.0)), 1.0);
    }
    ui.painter().galley(pos2(rect.left() + 14.0 + lead, rect.center().y - galley.size().y / 2.0), galley, c_ink());
    icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(11.0)), Icon::ChevronDown, c_muted());
    labeled(response, label)
}

/// Linha de menu com logo opcional e o visto no item escolhido.
fn menu_row(ui: &mut Ui, logos: &Logos, logo: Option<crate::ecosystem::Logo>, label: &str, selected: bool) -> egui::Response {
    // Item de menu do t3code: 30 px, destaque neutro (`bg-accent`) no hover e no escolhido, que ainda leva o visto.
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().max(200.0), 30.0), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.1);
    let fill = c_ink().gamma_multiply(if selected { 0.07 } else { 0.05 * h });
    ui.painter().rect_filled(rect, CONTROL_RADIUS - 2, fill);
    let mut x = rect.left() + 10.0;
    if let Some(logo) = logo {
        crate::ecosystem::draw_logo(ui.painter(), logos, logo, Rect::from_center_size(pos2(x + 9.0, rect.center().y), Vec2::splat(18.0)), 1.0);
        x += 26.0;
    }
    ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.5), c_ink());
    if selected {
        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(13.0)), Icon::Check, c_ink());
    }
    labeled(response, label)
}

/// O glifo de barras do esforço (`EffortGlyph` do t3code), em verde-água.
fn effort_bars(ui: &mut Ui, levels: &[String], current: Option<&str>) {
    let (rect, _) = ui.allocate_exact_size(vec2(30.0, 22.0), Sense::hover());
    let Some(glyph) = crate::t3::models::effort_glyph(levels, current, &[]) else { return };
    let heights = crate::t3::models::effort_bar_heights(glyph.count, 18);
    let bw = 4.0;
    for (i, h) in heights.iter().enumerate() {
        let x = rect.left() + 2.0 + i as f32 * (bw + 2.0);
        let r = Rect::from_min_max(pos2(x, rect.bottom() - *h as f32 - 2.0), pos2(x + bw, rect.bottom() - 2.0));
        ui.painter().rect_filled(r, 1, if i < glyph.filled { TEAL } else { c_line() });
    }
}

/// `18/11/2026 08:30` vira `hoje, 08:30`, `amanhã, 10:00`, `sexta, 08:30` (até 6 dias) ou `25/11, 09:00`.
fn friendly_next(next_run: &str, now_stamp: &str) -> String {
    let Some(stamp) = br_to_stamp(next_run) else { return if next_run.is_empty() { "—".into() } else { next_run.to_owned() } };
    let day = |s: &str| super::t3::stamp_ms(&format!("{} 00:00:00", s.get(0..10).unwrap_or(""))) / 86_400_000;
    let (target, today) = (day(&stamp), day(now_stamp));
    let time = stamp.get(11..16).unwrap_or("");
    if target < today {
        return next_run.to_owned();
    }
    match target - today {
        0 => format!("hoje, {time}"),
        1 => format!("amanhã, {time}"),
        2..=6 => {
            // 1/1/1970 foi uma quinta-feira.
            const DIAS: [&str; 7] = ["quinta", "sexta", "sábado", "domingo", "segunda", "terça", "quarta"];
            format!("{}, {time}", DIAS[(target % 7) as usize])
        }
        _ => format!("{}/{}, {time}", stamp.get(8..10).unwrap_or(""), stamp.get(5..7).unwrap_or("")),
    }
}

/// Ficha com ícone, nome e um x. Devolve verdadeiro quando o x é clicado.
fn removable_chip(ui: &mut Ui, which: Icon, label: &str, hover: &str) -> bool {
    let text = if label.chars().count() > 28 { format!("{}…", label.chars().take(27).collect::<String>()) } else { label.to_owned() };
    let galley = ui.painter().layout_no_wrap(text, font(12.5, "dm-bold"), c_ink());
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 52.0, 28.0), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    // Ficha de contexto do t3code (`ContextChip`): superfície neutra, borda fina.
    ui.painter().rect_filled(rect, CONTROL_RADIUS - 2, mix(mix(c_card(), c_ink(), 0.05), mix(c_card(), c_ink(), 0.09), h));
    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), Vec2::splat(12.0)), which, c_ink());
    ui.painter().galley(pos2(rect.left() + 26.0, rect.center().y - galley.size().y / 2.0), galley, c_ink());
    let x = Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(10.0));
    icon(ui.painter(), x, Icon::Close, mix(c_muted(), CORAL, h));
    let clicked_x = response.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| p.x > rect.right() - 24.0);
    response.on_hover_text(hover);
    clicked_x
}

pub(super) fn close_button(ui: &mut Ui) -> egui::Response {
    // `Button variant="ghost" size="icon-sm"` do t3code: quadrado de 28 px, fundo só no hover.
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let h = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
    ui.painter().rect_filled(rect, CONTROL_RADIUS, c_ink().gamma_multiply(0.07 * h));
    icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(12.0)), Icon::Close, mix(c_muted(), c_ink(), h));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horario_do_codex_vira_carimbo() {
        assert_eq!(br_to_stamp("18/11/2026 11:30").as_deref(), Some("2026-11-18 11:30:00"));
        assert_eq!(br_to_stamp("1/2/2027 07:05").as_deref(), Some("2027-02-01 07:05:00"));
        assert_eq!(br_to_stamp(""), None);
    }

    #[test]
    fn janelas_do_codex_no_formato_comum() {
        let codex = fontes::Codex {
            plan: "plus".into(),
            primary: Some(fontes::Window { pct: 3.0, resets: "18/11/2026 11:30".into(), minutes: Some(300) }),
            secondary: Some(fontes::Window { pct: 20.0, resets: "25/11/2026 00:00".into(), minutes: Some(10_080) }),
            ..Default::default()
        };
        let w = codex_windows(&codex);
        assert_eq!(w.iter().map(|w| w.label.as_str()).collect::<Vec<_>>(), vec!["5 horas", "Semana"]);
        assert_eq!(limits::remaining(&w[1]), 80);
        assert!(w[0].resets_at.is_some());
        assert_eq!(w[1].resets_at.unwrap() - w[0].resets_at.unwrap(), (6 * 24 * 60 + 12 * 60 + 30) * 60, "a diferença entre as renovações é a do relógio");
    }

    #[test]
    fn proxima_execucao_em_palavras() {
        let now = "2026-11-18 08:30:00"; // quarta-feira
        assert_eq!(friendly_next("18/11/2026 12:30", now), "hoje, 12:30");
        assert_eq!(friendly_next("19/11/2026 10:00", now), "amanhã, 10:00");
        assert_eq!(friendly_next("20/11/2026 08:30", now), "sexta, 08:30");
        assert_eq!(friendly_next("23/11/2026 09:30", now), "segunda, 09:30");
        assert_eq!(friendly_next("30/11/2026 09:00", now), "30/11, 09:00");
        assert_eq!(friendly_next("", now), "—");
        assert_eq!(friendly_next("17/11/2026 09:00", now), "17/11/2026 09:00", "atrasada fica como veio");
    }

    #[test]
    fn caminho_curto_e_tempo_relativo() {
        assert_eq!(short_path("C:\\Users\\berrr\\Documents\\proj"), "…/Documents/proj");
        assert_eq!(short_path("C:/x"), "C:/x");
        assert_eq!(ago(12.0), "12 s");
        assert_eq!(ago(130.0), "2 min");
    }
}
