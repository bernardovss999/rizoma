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
mod acoes_da_thread;
mod painel_git;
mod historico_uso;
pub(super) use historico_uso::{int_br, model_name}; // v0.2.1: a página Uso usa os mesmos formatos.
use crate::ledger::{self, Prices, Row};
use crate::threads::{self, Message, Role};
use crate::t3::limits::{self, Window};
use crate::{gitops, textgen};
use eframe::egui::{Id, Popup, RectAlign};

/// Os períodos da matriz, como no t3code (24 h, 7, 30 e 90 dias).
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

/// v0.2.1: leitura do histórico pela página Uso (`uso_pagina.rs`).
impl Extras {
    pub(super) fn linhas(&self) -> &[Row] {
        &self.rows
    }
    pub(super) fn precos(&self) -> &Prices {
        &self.prices
    }
    pub(super) fn lendo(&self) -> bool {
        self.loading
    }
    pub(super) fn lido_em(&self) -> Option<f64> {
        self.loaded_at
    }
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

    // ------------------------------------------------------------------------------------------------------------
    // Commit e PR
    // ------------------------------------------------------------------------------------------------------------

    // ------------------------------------------------------------------------------------------------------------
    // Histórico de uso em matriz
    // ------------------------------------------------------------------------------------------------------------

}

/// Texto de uma linha só, com reticências quando não cabe em `room`.
fn one_line(painter: &egui::Painter, text: &str, font: FontId, color: Color32, room: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    painter.layout_job(job)
}

/// Linha de limite no padrão do Claude: rótulo e "81% usado" no alto, barra que enche com o uso e, embaixo,
/// "Redefine em …" (com o ritmo). Empilhada para o rótulo nunca ficar por cima da barra, em qualquer largura.
/// Chave da animação da barra. Todo cartão desenhado com `Frame::show` no mesmo pai tem o mesmo `ui.id()`, então
/// só o id da janela (`seven_day`) fazia a barra do Claude Desktop (0%) disputar a animação com a do Claude (39%) e
/// ficar parada no meio. Rótulo e valor entram na chave.
pub(super) fn limit_anim_salt(w: &Window) -> (&'static str, String, String, u32) {
    ("limite", w.id.clone(), w.label.clone(), limits::used_percent(w))
}

/// O que a barra mostra: o valor animado, mas zero quando o rótulo diz 0%.
pub(super) fn bar_shown(animated: f32, used: u32) -> f32 {
    if used == 0 { 0.0 } else { animated.clamp(0.0, 1.0) }
}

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
    let shown = ui.ctx().animate_value_with_time(ui.id().with(limit_anim_salt(w)), used as f32 / 100.0, if motion::get(ui.ctx()).on { 0.6 } else { 0.0 });
    // Nunca barra preenchida com 0%: o rótulo e a barra dizem a mesma coisa.
    let shown = bar_shown(shown, used);
    let fill = match limits::used_tone(w) {
        2 => c_perigo(),
        1 => c_aviso(),
        _ => tone,
    };
    let painter = ui.painter();
    painter.rect_filled(bar, 4, c_line().gamma_multiply(0.55));
    painter.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * shown, bar.height())), 4, fill);
    let recarga = super::listras_recarga::fracao(used as f64, used as f64, w.resets_at.is_some()).min(shown); // ENCAIXE paridade-c: T3 #30407
    super::listras_recarga::desenhar(painter, Rect::from_min_size(bar.min, vec2(bar.width() * recarga, bar.height())), c_paper().gamma_multiply(0.35));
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
    // v0.1.4: os cinco cartões viraram três blocos equivalentes (Claude, Codex, Grok); a regra continua a mesma:
    // lado a lado e dentro da janela, inclusive na mínima.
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
            let labels = ["Claude · Custo equivalente", "Codex · Custo equivalente", "Grok · Custo equivalente"];
            let rects: Vec<egui::Rect> = labels
                .iter()
                .map(|l| harness.query_all_by_label_contains(l).map(|n| n.rect()).min_by(|a, b| a.min.y.total_cmp(&b.min.y)).unwrap_or_else(|| panic!("sem {l}")))
                .collect();
            for (l, r) in labels.iter().zip(&rects) {
                assert!(r.max.x <= w, "{l} passa da janela de {w}: {r:?} todos: {rects:?}");
                assert!(r.width() < 340.0, "{l} ficou largo demais: {r:?}");
            }
            assert!(rects[1].min.x > rects[0].max.x && rects[2].min.x > rects[1].max.x, "os blocos ficam lado a lado: {rects:?}");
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
                        limit_row(ui, &w, 0, c_sucesso());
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
