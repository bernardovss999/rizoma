//! Início: o harness agêntico da Sett.
//!
//! Inspirado no t3code (threads por projeto, uma sessão do provedor por thread, streaming da resposta,
//! passos, arquivos alterados e diff) e na ideia de times do OpenBot (mandar a tarefa a um bot e acompanhar a
//! entrega). Os CLIs rodam sem console, pelo motor de `sessions.rs`; os bots recebem a mensagem pela API local
//! do OpenBot e o Rizoma acompanha a entrega até a resposta.

use super::*;
use crate::fontes::status_pt;
use crate::sessions::{self, Access, Event, Provider, Request};
use crate::t3::markdown::{self as md, Block, Inline};
use crate::threads::{self, Message, Role};

pub(super) fn provider_of(label: &str) -> Option<Provider> {
    match label {
        "Claude Code" => Some(Provider::ClaudeCode),
        "Codex CLI" => Some(Provider::Codex),
        "OpenCode CLI" => Some(Provider::OpenCode),
        "Hermes Agent" => Some(Provider::Hermes),
        "Grok CLI" => Some(Provider::Grok),
        _ => None,
    }
}

pub(super) struct DestinoMenu {
    pub texto: String,
    pub enabled: bool,
}

/// CLIs com motor de sessão, mais Cursor e Gemini. Sem o programa, o item fica "não instalado".
pub(super) fn destinos_do_seletor(harnesses: &[crate::harness::Harness]) -> Vec<DestinoMenu> {
    const AVISO: &[&str] = &["Cursor CLI", "Gemini CLI"];
    let mut itens: Vec<DestinoMenu> = harnesses
        .iter()
        .filter_map(|h| {
            let motor = provider_of(&h.label).is_some();
            match &h.delivery {
                crate::harness::Delivery::Cli { .. } if motor => {
                    Some(DestinoMenu { texto: h.label.clone(), enabled: true })
                }
                crate::harness::Delivery::Cli { .. } if AVISO.contains(&h.label.as_str()) => {
                    Some(DestinoMenu { texto: h.label.clone(), enabled: false })
                }
                _ => None,
            }
        })
        .collect();
    for nome in AVISO {
        if !harnesses.iter().any(|h| h.label == *nome) {
            itens.push(DestinoMenu { texto: format!("{nome} · não instalado"), enabled: false });
        }
    }
    itens
}

/// Acompanha uma mensagem enviada a um bot do OpenBot até a resposta, como `openbot-cli run --wait`.
pub(super) fn follow_bot(local: Local, bot: String, text: String, ctx: egui::Context) -> mpsc::Receiver<Event> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let send = |event: Event| {
            let _ = sender.send(event);
            ctx.request_repaint();
        };
        let sent = match local.send_to_openbot_with(&bot, &text, false) {
            Ok(sent) => sent,
            Err(error) => {
                send(Event::Error(error.to_string()));
                send(Event::Done { ok: false, summary: String::new() });
                return;
            }
        };
        send(Event::Started { session_id: sent.delivery.clone() });
        let mut last = String::new();
        let mut warned = false;
        // Até 45 minutos, de 2,5 em 2,5 s. Se o OpenBot reiniciar, a entrega continua no banco e a leitura volta.
        for _ in 0..1080 {
            thread::sleep(Duration::from_millis(2500));
            let Ok(delivery) = local.openbot_delivery(&sent.agent_id, &sent.delivery) else {
                continue;
            };
            if delivery.status != last {
                last = delivery.status.clone();
                send(Event::Tool { name: "OpenBot".into(), detail: status_pt(&delivery.status).into() });
            }
            if delivery.ended() {
                let ok = delivery.status == "completed";
                if let Some(answer) = delivery.answer {
                    send(Event::Text(answer));
                }
                let summary = delivery.error.unwrap_or_else(|| {
                    if ok { String::new() } else { format!("A entrega terminou {}.", status_pt(&delivery.status)) }
                });
                send(Event::Done { ok, summary });
                return;
            }
            // Uma pergunta ou aprovação do bot trava a entrega até alguém responder no OpenBot.
            let waiting = local.openbot_pending(&sent.agent_id).unwrap_or(0) > 0;
            if waiting && !warned {
                send(Event::Tool {
                    name: "OpenBot".into(),
                    detail: "esperando você: responda a pergunta ou a aprovação no OpenBot".into(),
                });
            }
            warned = waiting;
        }
        send(Event::Done { ok: false, summary: "Sem resposta em 45 minutos. A tarefa continua no OpenBot.".into() });
    });
    receiver
}

pub(super) fn target_logo(target: &Target) -> crate::ecosystem::Logo {
    match target {
        Target::Cli { label } | Target::Agent { cli: label, .. } => crate::ecosystem::harness_logo(label),
        Target::Bot { .. } => crate::ecosystem::Logo::OpenBot,
    }
}

#[cfg(test)]
fn text_format(size: f32, strong: bool, italic: bool, strike: bool) -> egui::text::TextFormat {
    egui::text::TextFormat {
        font_id: if strong { font(size, "dm-bold") } else { FontId::proportional(size) },
        color: c_ink(),
        italics: italic,
        strikethrough: if strike { Stroke::new(1.0_f32, c_ink()) } else { Stroke::NONE },
        ..Default::default()
    }
}

#[cfg(test)]
fn push_inline(job: &mut egui::text::LayoutJob, inlines: &[Inline], size: f32, strong: bool, italic: bool, strike: bool) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => job.append(text, 0.0, text_format(size, strong, italic, strike)),
            Inline::Bold(inner) => push_inline(job, inner, size, true, italic, strike),
            Inline::Italic(inner) => push_inline(job, inner, size, strong, true, strike),
            Inline::Strike(inner) => push_inline(job, inner, size, strong, italic, true),
            Inline::Code(code) => job.append(
                code,
                0.0,
                egui::text::TextFormat {
                    font_id: FontId::monospace(size - 1.5),
                    color: crate::tema::c_md().codigo_fg,
                    background: crate::tema::c_md().codigo_bg,
                    ..Default::default()
                },
            ),
            Inline::Math { tex, .. } => job.append(&crate::t3::formulas::to_unicode(tex), 0.0, text_format(size, strong, italic, strike)),
            Inline::Link { text, .. } => job.append(
                text,
                0.0,
                egui::text::TextFormat {
                    font_id: FontId::proportional(size),
                    color: crate::tema::c_link(),
                    underline: Stroke::new(1.0_f32, crate::tema::c_link()),
                    ..Default::default()
                },
            ),
            Inline::LineBreak => job.append("\n", 0.0, text_format(size, strong, italic, strike)),
        }
    }
}

/// Uma linha de texto com negrito, itálico, riscado, código e links já formatados.
#[cfg(test)]
fn inline_job(inlines: &[Inline], size: f32, strong: bool) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    push_inline(&mut job, inlines, size, strong, false, false);
    job
}

fn push_inline_widgets(ui: &mut Ui, inlines: &[Inline], size: f32, strong: bool, italic: bool, strike: bool, on_link: &mut dyn FnMut(&str)) {
    for inline in inlines {
        match inline {
            Inline::Text(text) => {
                let mut rich = RichText::new(text).color(c_ink());
                rich = if strong { rich.font(font(size, "dm-bold")) } else { rich.size(size) };
                if italic { rich = rich.italics(); }
                if strike { rich = rich.strikethrough(); }
                ui.add(egui::Label::new(rich).selectable(true).wrap());
            }
            Inline::Bold(inner) => push_inline_widgets(ui, inner, size, true, italic, strike, on_link),
            Inline::Italic(inner) => push_inline_widgets(ui, inner, size, strong, true, strike, on_link),
            Inline::Strike(inner) => push_inline_widgets(ui, inner, size, strong, italic, true, on_link),
            Inline::Code(code) => {
                let rich = RichText::new(code).monospace().size(size - 1.5).color(crate::tema::c_md().codigo_fg).background_color(crate::tema::c_md().codigo_bg);
                ui.add(egui::Label::new(rich).selectable(true).wrap());
            }
            Inline::Math { tex, .. } => {
                let rich = RichText::new(crate::t3::formulas::to_unicode(tex)).size(size).color(c_ink());
                ui.add(egui::Label::new(rich).selectable(true).wrap());
            }
            Inline::Link { text, url } => {
                let mut rich = RichText::new(text).color(crate::tema::c_link()).underline();
                rich = if strong { rich.font(font(size, "dm-bold")) } else { rich.size(size) };
                if italic { rich = rich.italics(); }
                if strike { rich = rich.strikethrough(); }
                let response = ui.add(egui::Label::new(rich).sense(Sense::click()).wrap()).on_hover_text(url);
                if response.clicked() { on_link(url); }
            }
            Inline::LineBreak => { ui.end_row(); }
        }
    }
}

fn inline_label_with_links(ui: &mut Ui, inlines: &[Inline], size: f32, strong: bool, on_link: &mut dyn FnMut(&str)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        push_inline_widgets(ui, inlines, size, strong, false, false, on_link);
    });
}

/// O Markdown das respostas, no desenho do t3code: títulos, parágrafos, listas aninhadas e de tarefas, blocos de
/// código com a linguagem e o botão de copiar, citações, tabelas e régua. A leitura do texto é de
/// `crate::t3::markdown`, que aceita Markdown pela metade enquanto a resposta chega.
pub(super) fn markdown(ui: &mut Ui, text: &str, on_link: &mut dyn FnMut(&str)) {
    blocks_ui(ui, &md::parse_cached(text), on_link);
}

/// Espaço entre blocos; dentro de item de lista é zero, como no T3 (`li` quase colado ao próximo).
const ESPACO_ENTRE_BLOCOS: f32 = 4.0;
const ESPACO_NA_LISTA: f32 = 0.0;

fn blocks_ui(ui: &mut Ui, blocks: &[Block], on_link: &mut dyn FnMut(&str)) {
    blocks_ui_com_espaco(ui, blocks, on_link, ESPACO_ENTRE_BLOCOS);
}

fn blocks_ui_com_espaco(ui: &mut Ui, blocks: &[Block], on_link: &mut dyn FnMut(&str), espaco: f32) {
    for block in blocks {
        match block {
            Block::Heading { level, text } => {
                ui.add_space(6.0);
                let size = match level {
                    1 => 20.0,
                    2 => 18.0,
                    3 => 16.5,
                    _ => 15.0,
                };
                inline_label_with_links(ui, text, size, true, on_link);
            }
            Block::Paragraph(text) => inline_label_with_links(ui, text, 15.0, false, on_link),
            Block::List { ordered, start, items } => {
                let espaco_anterior = ui.spacing().item_spacing.y;
                ui.spacing_mut().item_spacing.y = 2.0;
                for (index, item) in items.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let (rect, _) = ui.allocate_exact_size(vec2(24.0, 21.0), Sense::hover());
                        match item.checked {
                            Some(done) => {
                                let mark = Rect::from_center_size(rect.center(), Vec2::splat(13.0));
                                ui.painter().rect_stroke(mark, 3, Stroke::new(1.2_f32, c_muted()), StrokeKind::Inside);
                                if done {
                                    super::icones::icon(ui.painter(), mark.shrink(1.5), super::icones::Icon::Check, TEAL);
                                }
                            }
                            None if *ordered => {
                                ui.painter().text(rect.right_center() - vec2(6.0, 0.0), Align2::RIGHT_CENTER, format!("{}.", *start + index as u64), FontId::proportional(14.5), c_muted());
                            }
                            None => {
                                ui.painter().circle_filled(rect.center() - vec2(2.0, 0.0), 2.4, c_ink());
                            }
                        }
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 2.0;
                            blocks_ui_com_espaco(ui, &item.blocks, on_link, ESPACO_NA_LISTA);
                        });
                    });
                }
                ui.spacing_mut().item_spacing.y = espaco_anterior;
            }
            Block::CodeBlock { lang, code, .. } => {
                Frame::new().fill(crate::tema::c_md().bloco_bg).corner_radius(8).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if lang.is_empty() { "código" } else { lang.as_str() }).monospace().size(11.5).color(c_muted()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if small_btn(ui, "Copiar").clicked() {
                                ui.ctx().copy_text(code.clone());
                            }
                            super::recursos::html_button(ui, lang, code);
                        });
                    });
                    egui::ScrollArea::horizontal().id_salt(ui.next_auto_id()).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(code.trim_end()).monospace().size(13.0).color(c_ink())).selectable(true).extend());
                    });
                });
            }
            Block::Quote(inner) => {
                let response = Frame::new()
                    .inner_margin(Margin { left: 14, right: 0, top: 0, bottom: 0 })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        blocks_ui(ui, inner, on_link);
                    })
                    .response;
                let bar = Rect::from_min_max(response.rect.left_top(), pos2(response.rect.left() + 3.0, response.rect.bottom()));
                ui.painter().rect_filled(bar, 2, c_muted().gamma_multiply(0.45));
            }
            Block::Table { header, rows, .. } => {
                egui::ScrollArea::horizontal().id_salt(ui.next_auto_id()).show(ui, |ui| {
                    egui::Grid::new(ui.next_auto_id()).striped(true).spacing(vec2(18.0, 6.0)).show(ui, |ui| {
                        for cell in header {
                            inline_label_with_links(ui, cell, 14.0, true, on_link);
                        }
                        ui.end_row();
                        for row in rows {
                            for cell in row {
                                inline_label_with_links(ui, cell, 14.0, false, on_link);
                            }
                            ui.end_row();
                        }
                    });
                });
            }
            Block::Math(tex) => {
                let rendered = crate::t3::formulas::to_unicode(tex);
                Frame::new().fill(crate::tema::c_md().formula_bg).corner_radius(8).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::horizontal().id_salt(ui.next_auto_id()).show(ui, |ui| {
                        ui.centered_and_justified(|ui| { ui.add(egui::Label::new(RichText::new(rendered).size(17.0).color(c_ink())).selectable(true)); });
                    });
                });
            }
            Block::Rule => {
                ui.separator();
            }
        }
        if espaco > 0.0 { ui.add_space(espaco); }
    }
}

#[cfg(windows)]
fn hide_console(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut std::process::Command) {}

fn spawn_open(program: &str, args: &[String]) -> std::result::Result<(), String> {
    let mut command = std::process::Command::new(program);
    command.args(args);
    hide_console(&mut command);
    command.spawn().map(|_| ()).map_err(|error| format!("{program}: {error}"))
}

/// Abre um destino Markdown. É chamado pelo worker de segundo plano, pois inicia programas do sistema.
pub(super) fn open_markdown_target(target: md::LinkTarget) -> std::result::Result<(), String> {
    match target {
        md::LinkTarget::Browser(url) => {
            #[cfg(windows)]
            { spawn_open("rundll32", &["url.dll,FileProtocolHandler".into(), url]) }
            #[cfg(target_os = "macos")]
            { spawn_open("open", &[url]) }
            #[cfg(all(unix, not(target_os = "macos")))]
            { spawn_open("xdg-open", &[url]) }
        }
        md::LinkTarget::Editor { path, line, column } => {
            let location = match (line, column) {
                (Some(line), Some(column)) => format!("{}:{line}:{column}", path.display()),
                (Some(line), None) => format!("{}:{line}", path.display()),
                _ => path.to_string_lossy().into_owned(),
            };
            for variable in ["RIZOMA_EDITOR", "EDITOR", "VISUAL"] {
                if let Ok(program) = std::env::var(variable) {
                    if !program.trim().is_empty() {
                        let args = if line.is_some() { vec!["--goto".into(), location.clone()] } else { vec![location.clone()] };
                        if spawn_open(&program, &args).is_ok() { return Ok(()); }
                    }
                }
            }
            for (program, args) in [
                ("code", vec!["--goto".to_string(), location.clone()]),
                ("cursor", vec!["--goto".to_string(), location.clone()]),
                ("zed", vec![location.clone()]),
            ] {
                if spawn_open(program, &args).is_ok() { return Ok(()); }
            }
            #[cfg(windows)]
            { spawn_open("explorer.exe", &[path.to_string_lossy().into_owned()]) }
            #[cfg(target_os = "macos")]
            { spawn_open("open", &[path.to_string_lossy().into_owned()]) }
            #[cfg(all(unix, not(target_os = "macos")))]
            { spawn_open("xdg-open", &[path.to_string_lossy().into_owned()]) }
        }
    }
}

impl Desktop {
    pub(super) fn save_threads(&mut self) {
        self.threads_dirty_at = None;
        self.report_thread_save_error();
        let Some(local) = &self.local else {
            return;
        };
        // A serialização fica neste quadro; o disco é outra thread (a última versão vence).
        if let Err(error) = threads::queue_save(&local.data_path("harness-threads.json"), &self.threads) {
            self.notice(format!("Não gravei as threads: {error}"), true);
        }
    }

    pub(super) fn report_thread_save_error(&mut self) {
        if let Some(error) = threads::take_save_error() {
            self.notice(format!("Não gravei as threads: {error}"), true);
        }
    }

    pub(super) fn save_agents(&mut self) {
        let Some(local) = &self.local else {
            return;
        };
        if let Err(error) = crate::agentes::save(&local.data_path("agentes.json"), &self.agents) {
            self.notice(format!("Não gravei os agentes: {error}"), true);
        }
    }

    fn work_mode(&self) -> String {
        match self.t3.mode.as_str() {
            "talk" | "plan" | "create" => self.t3.mode.clone(),
            _ => {
                if self.t3.plan {
                    "plan".into()
                } else {
                    "talk".into()
                }
            }
        }
    }

    pub(super) fn thread_index(&self, id: &str) -> Option<usize> {
        self.threads.iter().position(|t| t.id == id)
    }

    /// Lê os eventos de cada conversa em andamento e atualiza a última mensagem da thread.
    pub(super) fn poll_runs(&mut self, ctx: &egui::Context, now: f64) {
        let mut finished = Vec::new();
        let mut changed = false;
        let mut save_now = false;
        let ids: Vec<String> = self.runs.keys().cloned().collect();
        for id in ids {
            let Some(index) = self.thread_index(&id) else {
                self.runs.remove(&id);
                continue;
            };
            let Some(run) = self.runs.get(&id) else { continue };
            if let Some(session) = &run.session {
                session.heartbeat();
            }
            let receiver = match &run.session {
                Some(session) => &session.events,
                None => &run.events,
            };
            let events = crate::sessions::drain_events(receiver);
            if events.is_empty() {
                continue;
            }
            changed = true;
            let started = self.runs.get(&id).map(|r| r.started).unwrap_or(now);
            let account = self.threads[index].account.clone();
            let mut rate: Vec<(String, f64, i64)> = Vec::new();
            let thread = &mut self.threads[index];
            let is_bot = matches!(thread.target, Target::Bot { .. });
            for event in events {
                let Some(message) = thread.messages.last_mut().filter(|m| m.role == Role::Agent) else {
                    break;
                };
                match event {
                    Event::Started { session_id } => {
                        if !is_bot && !session_id.is_empty() {
                            thread.session = Some(session_id);
                            save_now = true;
                        }
                    }
                    Event::FirstText(ms) => message.first_text_ms = Some(ms),
                    Event::ToolFailure => message.tool_failures += 1,
                    Event::Verified(result) => message.verification = Some(result),
                    Event::TurnDiff(diff) => {
                        let count = crate::t3::diff::total(&crate::t3::diff::parse_unified(&diff));
                        thread.adds = count.additions;
                        thread.dels = count.deletions;
                        message.diff = diff;
                    }
                    Event::SteerAccepted(text) => {
                        message.pending_orientation = None;
                        message.orientations.push(text);
                        save_now = true;
                    }
                    Event::SteerRejected(_) => {
                        if let Some(text) = message.pending_orientation.take() {
                            thread.queue.insert(0, threads::Queued { text, ..Default::default() });
                            self.ag.queue_edits.remove(&id);
                            save_now = true;
                        }
                        if let Some(run) = self.runs.get_mut(&id) {
                            run.pause_queue = true;
                        }
                    }
                    Event::Verifying => {
                        if let Some(run) = self.runs.get_mut(&id) { run.verifying = true; }
                    }
                    Event::Notice(_) | Event::Wake => {}
                    Event::Text(text) => {
                        if is_bot && message.first_text_ms.is_none() && !text.trim().is_empty() {
                            message.first_text_ms = Some(((now - started).max(0.0) * 1000.0).round() as u64);
                        }
                        message.text.push_str(&text);
                    }
                    Event::Tool { name, detail } => {
                        let line = if detail.is_empty() { name } else { format!("{name} · {detail}") };
                        message.tools.push(line);
                    }
                    event @ (Event::Subagent { .. } | Event::SubagentStep { .. } | Event::SubagentDone { .. }) => {
                        crate::t3::subagentes::apply(&mut message.subagents, &event, threads::now_ms());
                    }
                    Event::FileChange { path } => {
                        if !message.files.contains(&path) {
                            message.files.push(path);
                        }
                    }
                    Event::Usage { input_tokens, output_tokens, cost_usd, details } => {
                        let mut usage = format!(
                            "{} de entrada · {} de saída",
                            fontes::human_tokens(input_tokens),
                            fontes::human_tokens(output_tokens)
                        );
                        if let Some(cost) = cost_usd {
                            usage.push_str(&format!(" · {}", fontes::money(cost)));
                        }
                        message.usage = usage;
                        message.usage_details = details;
                    }
                    Event::Done { ok, summary } => {
                        if !ok && message.run_errors == 0 && summary != crate::sessions::CANCELLED
                            && !message.verification.as_ref().is_some_and(|v| v.failed())
                        {
                            message.run_errors += 1;
                        }
                        if message.ok != Some(false) {
                            message.ok = Some(ok);
                        }
                        message.secs = (now - started).max(0.0) as f32;
                        message.finished_ms = threads::now_ms();
                        crate::t3::subagentes::apply(&mut message.subagents, &Event::Done { ok, summary: String::new() }, message.finished_ms);
                        if let Some(text) = message.pending_orientation.take() {
                            thread.queue.insert(0, threads::Queued { text, ..Default::default() });
                        }
                        if !summary.trim().is_empty() && (message.text.trim().is_empty() || !ok) {
                            if !message.text.is_empty() {
                                message.text.push_str("\n\n");
                            }
                            message.text.push_str(summary.trim());
                        }
                        finished.push((id.clone(), message.ok == Some(true)));
                        save_now = true;
                    }
                    Event::Error(error) => {
                        message.ok = Some(false);
                        message.run_errors += 1;
                        if !message.text.is_empty() {
                            message.text.push_str("\n\n");
                        }
                        message.text.push_str(&format!("Erro: {error}"));
                    }
                    Event::Thinking(text) => message.thinking.push_str(&text),
                    Event::Todo(list) => message.todos = list,
                    Event::Question(list) => message.questions = list,
                    Event::Context { model, used } => {
                        message.context_used = used;
                        if !model.is_empty() {
                            message.model = model;
                        }
                    }
                    Event::Models(list) => {
                        // A janela de contexto do modelo que respondeu (o `modelUsage` do fim do turno).
                        if let Some(main) = list.iter().find(|m| m.model == message.model).or_else(|| list.iter().max_by(|a, b| a.cost_usd.total_cmp(&b.cost_usd))) {
                            message.context_window = main.context_window;
                            if message.model.is_empty() {
                                message.model = main.model.clone();
                            }
                        }
                        message.models = list;
                    }
                    Event::RateLimit { window, pct, resets_at } => rate.push((window, pct, resets_at)),
                }
            }
            thread.updated = crate::local::now_stamp();
            for (window, pct, resets_at) in rate {
                self.apply_rate_limit(&account, &window, pct, resets_at, now);
            }
        }
        if changed {
            self.threads_dirty_at.get_or_insert(now);
            ctx.request_repaint();
        }
        for (id, succeeded) in finished {
            let run = self.runs.remove(&id);
            let restart_queue = run.as_ref().is_some_and(|run| run.restart_queue);
            let pause_queue = run.is_some_and(|run| run.pause_queue);
            if let Some(index) = self.thread_index(&id) {
                let titulo = self.threads[index].title.clone();
                let destino = self.threads[index].target.label().to_string();
                self.registrar_atividade(succeeded, &titulo, &destino);
                let falha_real = self.threads[index].messages.last().is_some_and(|m| m.run_errors > 0);
                if succeeded {
                    self.avisar(ctx, crate::avisos::Tipo::Terminou, &titulo);
                } else if falha_real {
                    self.avisar(ctx, crate::avisos::Tipo::Falhou, &titulo);
                }
                if self.current.as_deref() != Some(id.as_str()) {
                    self.notice(format!("“{}” terminou.", self.threads[index].title), false);
                }
            }
            self.sent_at = Some(now);
            // Autocorreção: a verificação reprovou a entrega; o agente recebe o motivo uma vez, na mesma sessão.
            if !succeeded
                && std::env::var_os("RIZOMA_SEM_AUTOCORRECAO").is_none()
                && let Some(index) = self.thread_index(&id)
                && let Some(detail) = threads::autofix_due(&self.threads[index])
            {
                self.threads[index].messages.push(Message {
                    role: Role::Note,
                    text: "A verificação reprovou a entrega. O Rizoma pediu uma correção automática (uma tentativa).".into(),
                    at: crate::local::now_stamp(),
                    ok: Some(true),
                    ..Default::default()
                });
                self.dispatch_turn(ctx, index, crate::sessions::autofix_prompt(&detail), Vec::new(), Vec::new());
                if let Some(message) = self.threads[index].messages.last_mut() {
                    message.auto_fix = true;
                }
                continue;
            }
            if (succeeded && !pause_queue) || restart_queue {
                self.drain_queue(ctx, &id);
            }
        }
        // Agrupa os deltas de streaming, garantindo a gravação imediata do ID da sessão e do resultado.
        if let Some(dirty_at) = self.threads_dirty_at {
            let left = (1.0 - (now - dirty_at)).max(0.0);
            if save_now || left == 0.0 {
                self.save_threads();
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(left));
            }
        }
        if !self.runs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    /// Envia o compositor: para a thread aberta ou para uma thread nova. `/comando` roda aqui; com a thread
    /// trabalhando, a mensagem vai para a fila (como o `queue` do t3code) e sai quando o turno terminar.
    pub(super) fn send(&mut self, ctx: &egui::Context) {
        let request = self.composer.trim().to_owned();
        if request.is_empty() && self.contexts.is_empty() {
            return;
        }
        if request.chars().count() > crate::t3::rascunho::MAX_MESSAGE_CHARS {
            self.notice(format!("O pedido passa de {} caracteres. Encurte ou divida em mensagens.", crate::t3::rascunho::MAX_MESSAGE_CHARS), true);
            return;
        }
        if let Some((name, arg)) = crate::t3::composer::parse_command(&request)
            && self.run_command(ctx, &name, &arg)
        {
            self.composer.clear();
            return;
        }
        let request = if request.is_empty() { "Leia o contexto anexado.".to_owned() } else { request };
        let index = match self.current.clone().and_then(|id| self.thread_index(&id)) {
            Some(index) => index,
            None => {
                let Some(target) = self.target.clone() else {
                    self.notice("Escolha para quem vai o pedido.", true);
                    return;
                };
                let stamp = crate::local::now_stamp();
                let ready = self.cb.bg.wt_ready.take();
                let id = match &ready {
                    Some((id, _)) => id.clone(),
                    None => format!("t{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(), std::process::id()),
                };
                let mode = self.work_mode();
                let mut cwd = self.cwd_da_thread_nova(&request, &id);
                let mut worktree_from = String::new();
                if self.t3.new_worktree && !matches!(target, Target::Bot { .. }) {
                    match ready {
                        Some((_, path)) => {
                            worktree_from = cwd;
                            cwd = path;
                            self.t3.new_worktree = false;
                        }
                        None => {
                            // O git da pasta (pode estar no Drive) roda em segundo plano; ao terminar, o envio recomeça.
                            if self.cb.bg.wt_busy {
                                self.notice("Criando a worktree… aguarde.", false);
                                return;
                            }
                            self.cb.bg.wt_busy = true;
                            self.notice("Criando a worktree…", false);
                            let wake = ctx.clone();
                            self.background(ctx, move || crate::worktree::create(std::path::Path::new(&cwd), &id).map(|p| (id, p.to_string_lossy().into_owned())), move |d, result| {
                                d.cb.bg.wt_busy = false;
                                match result {
                                    Ok(ready) => {
                                        d.cb.bg.wt_ready = Some(ready);
                                        d.send(&wake);
                                    }
                                    Err(error) => d.notice(error, true),
                                }
                            });
                            return;
                        }
                    }
                }
                self.threads.push(Thread {
                    id: id.clone(),
                    title: threads::title_from(&request),
                    project: self.project.clone(),
                    target,
                    cwd,
                    worktree_from,
                    verify_command: std::mem::take(&mut self.t3.new_verify_command),
                    edit: self.access != "read",
                    access: self.access.clone(),
                    mode: mode.clone(),
                    session: None,
                    created: stamp.clone(),
                    updated: stamp,
                    messages: Vec::new(),
                    adds: 0,
                    dels: 0,
                    effort: self.t3.effort.clone(),
                    plan: mode == "plan",
                    model: self.t3.model.clone(),
                    account: String::new(),
                    notice_next: String::new(),
                    queue: Vec::new(),
                    mcp: self.t3.mcp,
                    titled: false,
                    watch_pr: String::new(),
                    watch_fix: false,
                    watch_seen: Vec::new(),
                    pinned: false,
                    archived: false,
                    forked_from: String::new(),
                    group: String::new(),
                    import_metadata: None,
                });
                self.current = Some(id);
                let index = self.threads.len() - 1;
                self.request_title(ctx, index, &request);
                index
            }
        };
        let contexts = std::mem::take(&mut self.contexts);
        let images = std::mem::take(&mut self.ag.images);
        self.composer.clear();
        let running = self.threads[index].running() || self.runs.contains_key(&self.threads[index].id);
        if running || !self.threads[index].queue.is_empty() {
            self.threads[index].queue.push(threads::Queued { text: request, contexts, images });
            self.save_threads();
            let message = if running { "Na fila: sai quando o turno atual terminar." } else { "Na fila. Use Retomar fila para enviar." };
            self.notice(message, false);
            return;
        }
        self.dispatch_turn(ctx, index, request, contexts, images);
    }

    pub(super) fn steer_turn(&mut self, index: usize) {
        let text = self.composer.trim().to_owned();
        let thread = &self.threads[index];
        let Some(session) = self.runs.get(&thread.id).and_then(|run| run.session.as_ref()) else { return; };
        match session.steer(&text) {
            Ok(()) => {
                if let Some(message) = self.threads[index].messages.last_mut() {
                    message.pending_orientation = Some(text);
                }
                self.composer.clear();
                self.save_threads();
                self.t3.focus_composer = true;
            }
            Err(error) => self.notice(error, true),
        }
    }

    /// Manda um pedido para a thread `index`: grava a mensagem, tira o ponto de restauração (com edição e git) e
    /// começa a sessão do CLI ou a entrega ao bot.
    pub(super) fn dispatch_turn(&mut self, ctx: &egui::Context, index: usize, request: String, contexts: Vec<Context>, images: Vec<String>) {
        let mentions = crate::t3::composer::mentions(&request);
        let mut prompt = threads::prompt_with(&request, &contexts, &mentions, &self.threads[index].project);
        let notice = std::mem::take(&mut self.threads[index].notice_next);
        if !notice.is_empty() {
            prompt = format!("{notice}\n\n{prompt}");
        }
        let stamp = crate::local::now_stamp();
        let mut shown = request.clone();
        for context in &contexts {
            shown.push_str(&format!("\n\n[Contexto: {} — {}]", context.title, context.source));
        }
        for image in &images {
            shown.push_str(&format!("\n\n[Imagem: {image}]"));
        }
        let is_current = self.current.as_deref() == Some(self.threads[index].id.as_str());
        let screen = threads::TurnSettings { access: self.access.clone(), mode: self.work_mode(), effort: self.t3.effort.clone(), model: self.t3.model.clone() };
        let settings = threads::turn_settings(is_current, screen, &self.threads[index]);
        // Troca de modelo no meio da thread: um divisor na linha do tempo, como o `modelSwitch` do t3code.
        let previous = self.threads[index].messages.iter().rev().find(|m| m.role == Role::Agent && !m.model.is_empty()).map(|m| m.model.clone());
        if !settings.model.is_empty()
            && let Some(previous) = previous
            && !previous.eq_ignore_ascii_case(&settings.model)
            && crate::t3::models::versioned_label(&previous, "") != crate::t3::models::versioned_label(&settings.model, "")
        {
            let label = crate::t3::models::versioned_label(&settings.model, "");
            self.threads[index].messages.push(Message { role: Role::Note, text: format!("Modelo trocado para {label}"), at: stamp.clone(), ok: Some(true), ..Default::default() });
        }
        if matches!(&self.threads[index].target, Target::Cli { label } | Target::Agent { cli: label, .. } if label == "Claude Code") && self.threads[index].account.is_empty() {
            self.threads[index].account = self.ag.account.clone();
        }
        settings.apply(&mut self.threads[index]);
        // Faixa de palavras pedida (ou a do pedido original, num turno de autocorreção): conferida sem chamar modelo.
        let words = threads::requested_words(&self.threads[index], &request);
        self.threads[index].messages.push(Message { role: Role::User, text: shown, at: stamp.clone(), ok: Some(true), ..Default::default() });
        let idle_ms = self.threads[index].messages.iter().rev().find(|message| message.finished_ms > 0)
            .map(|message| threads::now_ms().saturating_sub(message.finished_ms));
        self.threads[index].messages.push(Message { role: Role::Agent, at: stamp.clone(), ok: None, idle_ms, ..Default::default() });
        self.threads[index].updated = stamp;
        // Ponto de restauração antes de um turno que pode editar (o checkpoint do t3code). O git da pasta (que pode estar
        // no Drive) roda em segundo plano e o turno só começa depois dele.
        let editing = !matches!(self.threads[index].target, Target::Bot { .. }) && self.threads[index].access_kind() != "read" && self.threads[index].work_mode() != "plan";
        if editing {
            let id = self.threads[index].id.clone();
            let reference = crate::t3::checkpoint::ref_name(&id, self.threads[index].messages.len());
            let cwd = PathBuf::from(&self.threads[index].cwd);
            let wake = ctx.clone();
            self.background(ctx, move || crate::t3::checkpoint::capture(&cwd, &reference), move |d, point| {
                let Some(index) = d.thread_index(&id) else { return };
                if let Ok(Some(point)) = point
                    && let Some(message) = d.threads[index].messages.last_mut()
                {
                    message.checkpoint = point;
                }
                d.launch_turn(&wake, index, prompt, images, words, editing);
            });
            return;
        }
        self.launch_turn(ctx, index, prompt, images, words, editing);
    }

    /// A segunda metade de `dispatch_turn`: monta o pedido e inicia a sessão do CLI ou a entrega ao bot.
    fn launch_turn(&mut self, ctx: &egui::Context, index: usize, prompt: String, images: Vec<String>, words: Option<(usize, usize)>, editing: bool) {
        let now = ctx.input(|i| i.time);
        let thread = &self.threads[index];
        let launch = match &thread.target {
            Target::Bot { id, .. } => Ok(("".into(), id.clone(), prompt, String::new(), String::new(), String::new(), true)),
            Target::Cli { label } => Ok((label.clone(), String::new(), prompt, thread.model.clone(), thread.effort.clone(), String::new(), false)),
            Target::Agent { id, .. } => match self.agents.iter().find(|agent| &agent.id == id) {
                Some(agent) => Ok((
                    agent.cli.clone(),
                    String::new(),
                    prompt,
                    if thread.model.is_empty() { agent.model.clone() } else { thread.model.clone() },
                    if thread.effort.is_empty() { agent.effort.clone() } else { thread.effort.clone() },
                    agent.instructions.clone(),
                    false,
                )),
                None => Err("Este agente do Rizoma não está mais salvo.".into()),
            },
        };
        let result: Result<Run> = match launch {
            Err(error) => Err(error),
            Ok((_, id, prompt, _, _, _, true)) => match self.local.clone() {
                Some(local) => Ok(Run {
                    events: follow_bot(local, id, prompt, ctx.clone()),
                    session: None,
                    started: now,
                    restart_queue: false, pause_queue: false, verifying: false,
                }),
                None => Err("Rizoma indisponível.".into()),
            },
            Ok((label, _, prompt, model, effort, instructions, false)) => {
                match self.cli_request(thread, &label, prompt, model, effort, instructions) {
                    Some(mut request) => {
                        let wake = ctx.clone();
                        request.telemetry = true;
                        if editing || !thread.verify_command.is_empty() || words.is_some() {
                            request.verification = Some(crate::verify::Checks {
                                checkpoint: thread.messages.last().map(|m| m.checkpoint.clone()).filter(|s| !s.is_empty()),
                                command: thread.verify_command.clone(),
                                words,
                            });
                        }
                        request.images = images.iter().map(PathBuf::from).collect();
                        // O turno roda num executor fora do app: fechar a janela não para o trabalho
                        // (`RIZOMA_SEM_EXECUTOR=1` volta a rodar dentro do app).
                        let run_dir = self.local.as_ref().filter(|_| std::env::var_os("RIZOMA_SEM_EXECUTOR").is_none())
                            .map(|l| l.data_path("turnos").join(format!("{}-{}", thread.id, thread.messages.len())));
                        // Gravar o pedido e abrir o processo (com a pasta no Drive) ficam fora da thread da janela.
                        let (id, title) = (thread.id.clone(), thread.title.clone());
                        self.background(ctx, move || {
                            let w = wake.clone();
                            let started = match run_dir.as_ref().map(|dir| (dir, crate::runner::start(dir, &request, &title, move || w.request_repaint()))) {
                                Some((dir, Ok(session))) => Ok((session, Some(dir.to_string_lossy().into_owned()))),
                                _ => sessions::spawn(request, move || wake.request_repaint()).map(|session| (session, None)),
                            };
                            started.map_err(|error| error.to_string())
                        }, move |d, started| {
                            let Some(index) = d.thread_index(&id) else { return };
                            match started {
                                Ok((session, dir)) => {
                                    let (_, idle) = mpsc::channel();
                                    d.runs.insert(id, Run { events: idle, session: Some(session), started: now, restart_queue: false, pause_queue: false, verifying: false });
                                    if let Some(dir) = dir
                                        && let Some(message) = d.threads[index].messages.last_mut()
                                    {
                                        message.run_dir = dir;
                                    }
                                }
                                Err(error) => {
                                    if let Some(message) = d.threads[index].messages.last_mut() {
                                        message.ok = Some(false);
                                        message.run_errors += 1;
                                        message.text = format!("Não consegui começar: {error}");
                                    }
                                }
                            }
                            d.save_threads();
                        });
                        self.save_threads();
                        return;
                    }
                    None => Err(format!("{label} não está instalado neste computador.").into()),
                }
            }
        };
        match result {
            Ok(run) => {
                self.runs.insert(thread.id.clone(), run);
            }
            Err(error) => {
                if let Some(message) = self.threads[index].messages.last_mut() {
                    message.ok = Some(false);
                    message.run_errors += 1;
                    message.text = format!("Não consegui começar: {error}");
                }
            }
        }
        self.save_threads();
    }
}

impl Desktop {
    fn registrar_atividade(&mut self, ok: bool, titulo: &str, destino: &str) {
        let Some(path) = self.local.as_ref().map(|l| l.data_path("atividades.jsonl")) else { return };
        let carimbo = crate::local::now_stamp();
        let (dia, hora) = carimbo.split_once(' ').map(|(d, h)| (d.to_string(), h.chars().take(5).collect())).unwrap_or((carimbo, String::new()));
        let texto = crate::atividades::fato_turno(ok, titulo, destino);
        std::thread::spawn(move || {
            let _ = crate::atividades::registrar(&path, &dia, &hora, &texto);
        });
        self.atividade_pronta = false;
    }

    /// O pedido ao CLI de uma thread, com tudo o que muda os argumentos do processo. O envio e o pré-aquecimento usam
    /// esta mesma função: assim o processo aberto antes serve exatamente para o turno.
    pub(super) fn cli_request(&self, thread: &Thread, label: &str, prompt: String, model: String, effort: String, instructions: String) -> Option<Request> {
        let found = self.harnesses.iter().find(|h| h.label == label)?;
        let (harness::Delivery::Cli { exe, .. }, Some(provider)) = (&found.delivery, provider_of(label)) else { return None };
        let mut request = Request::new(provider, exe.clone(), prompt, PathBuf::from(&thread.cwd));
        request.resume = thread.session.clone();
        request.access = match thread.access_kind() {
            "full" => Access::Full,
            "edit" => Access::EditFiles,
            "approve" => Access::Approve,
            _ => Access::ReadOnly,
        };
        request.isolated = self.isolated;
        request.plan = thread.work_mode() == "plan";
        request.create = thread.work_mode() == "create";
        request.interactive = true;
        request.lean = !thread.mcp;
        request.stable_instructions = crate::projetos::merge_instructions(&instructions, &self.project_config(&thread.project).instructions);
        request.effort = (!effort.is_empty()).then_some(effort);
        if provider == Provider::ClaudeCode {
            request.extra_env = self.account_env(thread);
        }
        if !model.is_empty() {
            request.model_provider = self
                .t3
                .catalog(label)
                .and_then(|c| c.models.iter().find(|m| m.id == model).and_then(|m| m.model_provider.clone()));
            request.model = Some(model);
        }
        Some(request)
    }
}

/// Nome do plano do Codex como a OpenAI mostra.
pub(super) fn plan_name(plan: &str) -> String {
    match plan {
        "" => "sem dado".into(),
        "plus" => "Plus".into(),
        "pro" => "Pro".into(),
        "team" => "Team".into(),
        "business" => "Business".into(),
        "enterprise" => "Enterprise".into(),
        "free" => "Free".into(),
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug visto na primeira conversa real: a resposta mostrava `**`, crases e asteriscos em vez de negrito,
    /// código e itálico.
    #[test]
    fn markdown_da_resposta_vira_negrito_codigo_e_italico() {
        let blocks = md::parse("- **Início virou um harness** com `cargo test` e *Ferramentas e modelos*");
        let Block::List { items, .. } = &blocks[0] else { panic!("lista") };
        let Block::Paragraph(inlines) = &items[0].blocks[0] else { panic!("parágrafo") };
        let job = inline_job(inlines, 15.0, false);
        assert_eq!(job.text, "Início virou um harness com cargo test e Ferramentas e modelos");
        assert!(job.sections.iter().any(|s| s.format.italics), "o trecho entre asteriscos fica em itálico");
        assert!(job.sections.iter().any(|s| s.format.font_id == font(15.0, "dm-bold")), "negrito");
        assert!(job.sections.iter().any(|s| s.format.font_id == FontId::monospace(13.5)), "código");
    }

    /// Bug visto na captura: a resposta em Markdown não quebrava linha e passava da largura da conversa.
    #[test]
    fn markdown_quebra_dentro_da_largura() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut used = 0.0;
        let text = "- **Início virou um harness agêntico** (inspirado no t3code e no OpenBot). Agora tem threads por projeto e conversa com Claude Code, Codex, OpenCode, Hermes ou bots do OpenBot, com resposta ao vivo e diff.\n\nTexto comum também longo o bastante para precisar quebrar em mais de uma linha dentro da conversa.";
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui(vec2(320.0, 2000.0), |ui| {
                    ui.set_width(320.0);
                    let mut no_link = |_: &str| {};
                    markdown(ui, text, &mut no_link);
                    used = ui.min_rect().width();
                });
            });
        });
        assert!(used > 100.0 && used <= 321.0, "largura usada {used}");
    }


    /// Bug: o espaço entre itens de lista era grande demais; no T3 a lista é compacta.
    #[test]
    fn lista_do_markdown_e_compacta() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut altura = 0.0;
        let text = "- um\n- dois\n- tres\n- quatro\n- cinco\n- seis\n- sete\n- oito\n- nove\n- dez";
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.allocate_ui(vec2(400.0, 2000.0), |ui| {
                    ui.set_width(400.0);
                    let mut no_link = |_: &str| {};
                    markdown(ui, text, &mut no_link);
                    altura = ui.min_rect().height();
                });
            });
        });
        assert!(altura / 10.0 < 25.0, "altura por item {}", altura / 10.0);
    }
    #[test]
    fn so_os_clis_com_motor_de_sessao_viram_destino() {
        assert!(provider_of("Claude Code").is_some());
        assert!(provider_of("Codex CLI").is_some());
        assert!(provider_of("OpenCode CLI").is_some());
        assert!(provider_of("Hermes Agent").is_some());
        assert!(provider_of("Grok CLI").is_some());
        assert!(provider_of("Grok Bot").is_none(), "app sem entrada externa");
        let aviso = destinos_do_seletor(&[
            harness::Harness { label: "Claude Code".into(), delivery: harness::Delivery::Cli { exe: PathBuf::from("claude.exe"), style: harness::Style::Claude } },
            harness::Harness { label: "OpenCode CLI".into(), delivery: harness::Delivery::Cli { exe: PathBuf::from("opencode.exe"), style: harness::Style::OpenCode } },
            harness::Harness { label: "Gemini CLI".into(), delivery: harness::Delivery::Cli { exe: PathBuf::from("gemini.cmd"), style: harness::Style::Gemini } },
            harness::Harness { label: "Antigravity CLI".into(), delivery: harness::Delivery::Cli { exe: PathBuf::from("agy.exe"), style: harness::Style::Antigravity } },
        ]);
        assert_eq!(aviso[0].texto, "Claude Code");
        assert!(aviso[0].enabled);
        assert_eq!(aviso[1].texto, "OpenCode CLI");
        assert!(aviso[1].enabled);
        assert_eq!(aviso[2].texto, "Gemini CLI");
        assert!(!aviso[2].enabled, "detectado, sem motor de sessão");
        assert_eq!(aviso[3].texto, "Cursor CLI · não instalado");
        assert!(!aviso[3].enabled);
        assert_eq!(aviso.len(), 4, "Antigravity continua fora do seletor de conversa");
        assert_eq!(plan_name("plus"), "Plus");
        assert_eq!(plan_name(""), "sem dado");
    }
}
