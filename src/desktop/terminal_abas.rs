//! D2: o terminal interativo com abas, como o do T3 Code (docs/user/terminal.md). Cada aba é um shell que continua
//! aberto: `cd`, variáveis e programas que pedem resposta (prompts) funcionam entre um comando e outro. A saída
//! guarda até 5.000 linhas por aba. Não é um emulador de tela cheia (sem ConPTY): programas que redesenham a tela
//! (vim, htop) não aparecem direito. A lógica do shell está em `crate::term`; aqui fica só a janela.

use super::icones::{Icon, icon};
use super::*;
use eframe::egui::{Id, Key};

const SIDE_MUTED: Color32 = Color32::from_rgb(148, 188, 196);

pub(super) struct Aba {
    pub id: u64,
    pub title: String,
    /// 0 saída, 1 erro, 2 comando digitado, 3 aviso do terminal.
    pub lines: Vec<(u8, String)>,
    pub partial: String,
    pub input: String,
    pub history: Vec<String>,
    pub cursor: usize,
    pub session: Option<crate::term::Session>,
    /// O shell está sendo aberto (em segundo plano).
    pub starting: bool,
    pub ended: bool,
    pub cwd: String,
}

#[derive(Default)]
pub(super) struct Abas {
    pub tabs: Vec<Aba>,
    pub active: usize,
    next_id: u64,
    pub focus: bool,
}

impl Abas {
    /// Cria uma aba nova e a deixa ativa. Devolve o id.
    pub fn add(&mut self, cwd: &str) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let number = self.tabs.iter().filter_map(|t| t.title.strip_prefix("Terminal ")?.parse::<u64>().ok()).max().unwrap_or(0) + 1;
        self.tabs.push(Aba {
            id,
            title: format!("Terminal {number}"),
            lines: Vec::new(),
            partial: String::new(),
            input: String::new(),
            history: Vec::new(),
            cursor: 0,
            session: None,
            starting: false,
            ended: false,
            cwd: cwd.to_owned(),
        });
        self.active = self.tabs.len() - 1;
        self.focus = true;
        id
    }

    /// Fecha a aba (o shell dela termina junto). A ativa continua sendo uma aba que existe.
    pub fn close(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.tabs.remove(index);
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        } else if index < self.active {
            self.active -= 1;
        }
        self.focus = true;
    }

    /// Traz a saída que chegou. Devolve `true` se algo mudou.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for tab in &mut self.tabs {
            let Some(session) = &tab.session else { continue };
            while let Ok(event) = session.events.try_recv() {
                changed = true;
                match event {
                    crate::term::Event::Out(text) => {
                        tab.partial.clear();
                        tab.lines.push((0, text));
                    }
                    crate::term::Event::Err(text) => tab.lines.push((1, text)),
                    crate::term::Event::Partial(text) => tab.partial = text,
                    crate::term::Event::Exit(code) => {
                        tab.partial.clear();
                        tab.lines.push((
                            3,
                            match code {
                                Some(0) | None => "sessão encerrada".to_owned(),
                                Some(code) => format!("sessão encerrada com código {code}"),
                            },
                        ));
                        tab.ended = true;
                    }
                }
            }
            if tab.ended {
                tab.session = None;
            }
            if tab.lines.len() > crate::term::MAX_LINES {
                let cut = tab.lines.len() - crate::term::MAX_LINES;
                tab.lines.drain(..cut);
            }
        }
        changed
    }
}

impl Desktop {
    /// Abre o shell da aba `id` fora da thread da janela.
    fn abas_start(&mut self, ctx: &egui::Context, id: u64) {
        let Some(tab) = self.t3.abas.tabs.iter_mut().find(|t| t.id == id) else { return };
        tab.starting = true;
        tab.ended = false;
        let (dir, wake) = (PathBuf::from(&tab.cwd), ctx.clone());
        self.background(ctx, move || crate::term::start_session(&dir, move || wake.request_repaint()).map_err(|e| e.to_string()), move |d, result| {
            let Some(tab) = d.t3.abas.tabs.iter_mut().find(|t| t.id == id) else { return };
            tab.starting = false;
            match result {
                Ok(session) => tab.session = Some(session),
                Err(error) => {
                    tab.lines.push((1, error));
                    tab.ended = true;
                }
            }
        });
    }

    /// A gaveta do terminal com abas. Chamada no lugar de `t3_terminal`.
    pub(super) fn t3_terminal_abas(&mut self, ui: &mut Ui, cwd: &str) {
        self.t3.abas.poll();
        if self.t3.abas.tabs.is_empty() {
            self.t3.abas.add(cwd);
        }
        // Uma aba ainda sem shell abre (a que terminou só reabre pelo botão ou com Enter).
        let to_start: Vec<u64> = self.t3.abas.tabs.iter().filter(|t| t.session.is_none() && !t.starting && !t.ended).map(|t| t.id).collect();
        for id in to_start {
            self.abas_start(ui.ctx(), id);
        }
        let active = self.t3.abas.active.min(self.t3.abas.tabs.len() - 1);
        self.t3.abas.active = active;

        // Alça no topo: arrastar muda a altura da gaveta.
        let top = ui.max_rect().top() - 10.0;
        let handle = Rect::from_min_max(pos2(ui.max_rect().left(), top), pos2(ui.max_rect().right(), top + 8.0));
        let drag = ui.interact(handle, Id::new("t3-terminal-alca"), Sense::drag());
        if drag.hovered() || drag.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            ui.painter().rect_filled(Rect::from_center_size(handle.center(), vec2(46.0, 3.0)), 2, PALE.gamma_multiply(0.6));
        }
        if drag.dragged() {
            self.t3.term_height -= drag.drag_delta().y;
        }

        let mut close_tab: Option<usize> = None;
        let mut select: Option<usize> = None;
        let mut new_tab = false;
        let mut restart = false;
        let mut stop = false;
        let mut clear = false;
        let mut close_all = false;
        let running = self.t3.abas.tabs[active].session.is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (r, title) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            icon(ui.painter(), r, Icon::Terminal, PAPER);
            // Rótulo de acessibilidade: a gaveta e as abas eram só desenho, invisíveis aos testes de clique.
            title.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "Terminal"));
            // Os controles da direita têm largura fixa; as abas ficam com o que sobra.
            let tabs_width = (ui.available_width() - 250.0).max(120.0);
            ui.allocate_ui_with_layout(vec2(tabs_width, 26.0), Layout::left_to_right(Align::Center), |ui| {
                egui::ScrollArea::horizontal().id_salt("t3-abas").auto_shrink([true, false]).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (index, tab) in self.t3.abas.tabs.iter().enumerate() {
                            let selected = index == active;
                            let galley = ui.painter().layout_no_wrap(tab.title.clone(), font(12.5, "dm-bold"), PAPER);
                            let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 44.0, 24.0), Sense::click());
                            response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &tab.title));
                            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                            ui.painter().rect_filled(rect, 8, PAPER.gamma_multiply(if selected { 0.16 } else { 0.04 + 0.06 * hover }));
                            let dot = if tab.ended { Color32::from_rgb(255, 170, 150) } else if tab.session.is_some() { MINT } else { SIDE_MUTED };
                            ui.painter().circle_filled(pos2(rect.left() + 11.0, rect.center().y), 3.0, dot);
                            ui.painter().galley(pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0), galley, if selected { PAPER } else { SIDE_MUTED });
                            let close = Rect::from_center_size(pos2(rect.right() - 11.0, rect.center().y), Vec2::splat(16.0));
                            let close_response = ui.interact(close, response.id.with("x"), Sense::click());
                            icon(ui.painter(), close.shrink(4.0), Icon::Close, if close_response.hovered() { PAPER } else { SIDE_MUTED });
                            if close_response.on_hover_text("Fechar esta aba").clicked() {
                                close_tab = Some(index);
                            } else if response.clicked() {
                                select = Some(index);
                            }
                        }
                        let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Nova aba de terminal"));
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "+", font(16.0, "dm-bold"), if response.hovered() { PAPER } else { SIDE_MUTED });
                        if response.on_hover_text("Nova aba de terminal").clicked() {
                            new_tab = true;
                        }
                    });
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (label, id) in [("Fechar", 0), ("Limpar", 1), (if running { "Parar" } else { "Reiniciar" }, 2)] {
                    let galley = ui.painter().layout_no_wrap(label.to_owned(), font(12.5, "dm-bold"), PAPER);
                    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(22.0, 10.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect_filled(rect, 9, PAPER.gamma_multiply(0.06 + 0.08 * hover));
                    ui.painter().rect_stroke(rect, 9, Stroke::new(1.0_f32, PALE.gamma_multiply(0.35)), StrokeKind::Inside);
                    let tint = if id == 2 && running { Color32::from_rgb(255, 170, 150) } else { PAPER };
                    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, tint);
                    if response.clicked() {
                        match id {
                            0 => close_all = true,
                            1 => clear = true,
                            _ if running => stop = true,
                            _ => restart = true,
                        }
                    }
                }
            });
        });
        ui.add_space(4.0);

        let input_height = 28.0;
        let tab = &self.t3.abas.tabs[active];
        egui::ScrollArea::vertical()
            .id_salt(("t3-terminal-saida", tab.id))
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .max_height((ui.available_height() - input_height - 6.0).max(40.0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if tab.lines.is_empty() && tab.partial.is_empty() {
                    let hint = if tab.starting { "Abrindo o shell…" } else { "Shell aberto na pasta da thread. O estado (cd, variáveis) continua entre os comandos." };
                    ui.label(RichText::new(hint).monospace().size(12.5).color(SIDE_MUTED));
                }
                for (kind, text) in &tab.lines {
                    let color = match kind {
                        1 => Color32::from_rgb(255, 170, 150),
                        2 => MINT,
                        3 => SIDE_MUTED,
                        _ => PAPER,
                    };
                    ui.add(egui::Label::new(RichText::new(text).monospace().size(13.0).color(color)).wrap().selectable(true));
                }
                if !tab.partial.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&tab.partial).monospace().size(13.0).color(PAPER)).wrap());
                }
            });

        let mut send: Option<String> = None;
        ui.horizontal(|ui| {
            let tab = &mut self.t3.abas.tabs[active];
            ui.label(RichText::new(">").monospace().size(13.5).color(SIDE_MUTED));
            ui.visuals_mut().override_text_color = Some(PAPER);
            ui.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
            let enabled = !tab.starting;
            let hint = if tab.starting {
                "abrindo…"
            } else if tab.ended {
                "Enter reinicia o shell"
            } else {
                "comando (Ctrl+C para parar, Ctrl+L para limpar)"
            };
            let edit = ui.add_enabled(
                enabled,
                egui::TextEdit::singleline(&mut tab.input)
                    .id(Id::new(("t3-terminal-entrada", tab.id)))
                    .margin(Margin::symmetric(10, 7))
                    .frame(false)
                    .font(FontId::monospace(13.5))
                    .text_color(MINT)
                    .hint_text(RichText::new(hint).color(SIDE_MUTED))
                    .desired_width(f32::INFINITY)
                    .lock_focus(true),
            );
            if self.t3.abas.focus && enabled {
                edit.request_focus();
                self.t3.abas.focus = false;
            }
            let tab = &mut self.t3.abas.tabs[active];
            if edit.has_focus() {
                let (up, down, copy, ctrl_l) = ui.input(|i| {
                    (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown), i.events.iter().any(|e| matches!(e, egui::Event::Copy)), i.modifiers.command && i.key_pressed(Key::L))
                });
                if up && tab.cursor > 0 {
                    tab.cursor -= 1;
                    tab.input = tab.history[tab.cursor].clone();
                } else if down && tab.cursor < tab.history.len() {
                    tab.cursor += 1;
                    tab.input = tab.history.get(tab.cursor).cloned().unwrap_or_default();
                }
                if ctrl_l {
                    clear = true;
                }
                // Ctrl+C sem nada selecionado no campo interrompe, como num terminal.
                if copy && tab.input.is_empty() {
                    stop = true;
                }
            }
            if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                if tab.ended {
                    restart = true;
                } else if !tab.input.trim().is_empty() {
                    send = Some(tab.input.trim_end().to_owned());
                }
            }
        });

        // Ações pedidas na interface (depois de soltar os empréstimos das abas).
        if let Some(line) = send {
            let tab = &mut self.t3.abas.tabs[active];
            tab.input.clear();
            tab.lines.push((2, format!("> {line}")));
            tab.history.push(line.clone());
            tab.cursor = tab.history.len();
            let ok = tab.session.as_ref().is_some_and(|s| s.send_line(&line));
            if !ok {
                tab.lines.push((3, "o shell não está aberto: use Reiniciar".into()));
            }
            self.t3.abas.focus = true;
        }
        if clear {
            let tab = &mut self.t3.abas.tabs[active];
            tab.lines.clear();
            tab.partial.clear();
        }
        if stop {
            let tab = &mut self.t3.abas.tabs[active];
            if let Some(session) = tab.session.take() {
                session.kill();
                tab.lines.push((3, "interrompido".into()));
                tab.ended = true;
                self.t3.abas.focus = true;
            }
        }
        if restart {
            let id = self.t3.abas.tabs[active].id;
            self.abas_start(ui.ctx(), id);
            self.t3.abas.focus = true;
        }
        if let Some(index) = select {
            self.t3.abas.active = index;
            self.t3.abas.focus = true;
        }
        if new_tab {
            self.t3.abas.add(cwd);
        }
        if let Some(index) = close_tab {
            self.t3.abas.close(index);
            if self.t3.abas.tabs.is_empty() {
                self.t3.term_open = false;
            }
        }
        if close_all {
            self.t3.term_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abas_numeram_ativam_e_fecham_sem_perder_a_ativa() {
        let mut abas = Abas::default();
        abas.add("C:/a");
        abas.add("C:/b");
        abas.add("C:/c");
        assert_eq!(abas.tabs.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Terminal 1", "Terminal 2", "Terminal 3"]);
        assert_eq!(abas.active, 2);
        abas.close(0);
        assert_eq!((abas.active, abas.tabs.len()), (1, 2), "fechar uma antes da ativa mantém a mesma aba");
        abas.close(1);
        assert_eq!(abas.active, 0);
        // O número novo nunca repete um título que ainda existe.
        abas.add("C:/d");
        assert_eq!(abas.tabs.last().map(|t| t.title.as_str()), Some("Terminal 3"));
        abas.close(0);
        abas.close(0);
        assert_eq!((abas.tabs.len(), abas.active), (0, 0));
    }

    #[test]
    fn saida_da_sessao_chega_na_aba_certa() {
        let mut abas = Abas::default();
        abas.add(&std::env::temp_dir().to_string_lossy());
        abas.add(&std::env::temp_dir().to_string_lossy());
        let Ok(session) = crate::term::start_session_with(Some("cmd".into()), &std::env::temp_dir(), || {}) else { return };
        session.send_line("echo so na primeira");
        abas.tabs[0].session = Some(session);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while std::time::Instant::now() < deadline && !abas.tabs[0].lines.iter().any(|(_, t)| t.contains("so na primeira")) {
            abas.poll();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(abas.tabs[0].lines.iter().any(|(_, t)| t.contains("so na primeira")), "{:?}", abas.tabs[0].lines);
        assert!(abas.tabs[1].lines.is_empty());
    }
}
