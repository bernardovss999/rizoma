//! D2: o terminal interativo com abas, como o do T3 Code (docs/user/terminal.md). Cada aba é um shell que continua
//! aberto: `cd`, variáveis e programas que pedem resposta (prompts) funcionam entre um comando e outro. A saída
//! guarda até 5.000 linhas por aba e apresenta o buffer ANSI do PTY em uma tela de células.

use super::icones::{Icon, icon};
use super::*;
use eframe::egui::{Id, Key};
#[path = "terminal_powerline.rs"]
pub(super) mod powerline; // ENCAIXE paridade-c: separadores Powerline (T3 #24888)

const SIDE_MUTED: Color32 = Color32::from_rgb(150, 150, 150); // ENCAIXE o-voz-ui: cinza neutro.

pub(super) struct Aba {
    pub id: u64,
    pub title: String,
    pub session: Option<crate::term::Session>,
    pub shell: crate::term::ShellChoice,
    pub size: Option<(u16, u16)>,
    pub error: Option<String>,
    /// O shell está sendo aberto (em segundo plano).
    pub starting: bool,
    pub ended: bool,
    pub cwd: String,
    /// Comando a enviar assim que a sessão abrir (script do projeto).
    pub pending: Option<String>,
}

#[derive(Default)]
pub(super) struct Abas {
    pub tabs: Vec<Aba>,
    pub active: usize,
    next_id: u64,
    pub focus: bool,
    /// Aba mostrada ao lado da ativa (terminal dividido).
    pub split: Option<u64>,
    pub default_shell: crate::term::ShellChoice,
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
            session: None,
            shell: self.default_shell.clone(),
            size: None,
            error: None,
            starting: false,
            ended: false,
            cwd: cwd.to_owned(),
            pending: None,
        });
        self.active = self.tabs.len() - 1;
        self.focus = true;
        id
    }

    /// Fecha a aba (o shell dela termina junto). A ativa continua sendo uma aba que existe.
    pub fn close(&mut self, index: usize) {
        if index < self.tabs.len() {
            if self.split == Some(self.tabs[index].id) {
                self.split = None;
            }
            self.tabs.remove(index);
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        } else if index < self.active {
            self.active -= 1;
        }
        self.focus = true;
    }

    /// Divide a tela: abre uma aba nova ao lado da ativa, que continua ativa. Se já está dividida, une de volta.
    pub fn alternar_divisao(&mut self, cwd: &str) {
        if self.split.take().is_some() {
            return;
        }
        let atual = self.active;
        let id = self.add(cwd);
        self.split = Some(id);
        self.active = atual;
    }

    /// Posição da aba que aparece dividida ao lado da `ativa`, se houver.
    pub fn posicao_dividida(&self, ativa: usize) -> Option<usize> {
        let id = self.split?;
        self.tabs.iter().position(|t| t.id == id).filter(|i| *i != ativa)
    }

    /// Traz a saída que chegou. Devolve `true` se algo mudou.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for tab in &mut self.tabs {
            let Some(session) = &tab.session else { continue };
            if let Some(command) = tab.pending.take() {
                session.send_line(&command);
            }
            changed |= session.take_changed();
            while let Ok(event) = session.events.try_recv() {
                if let crate::term::Event::Err(error) = event {
                    tab.error = Some(error);
                }
            }
            if let Some(code) = session.exit_status() {
                tab.error = Some(match code {
                    Some(0) => "sessão encerrada".to_owned(),
                    Some(code) => format!("sessão encerrada com código {code}"),
                    None => "sessão encerrada".to_owned(),
                });
                tab.ended = true;
            }
        }
        changed
    }
}

/// v0.2.2: altura da faixa de abas do terminal (64 px de vídeo ≈ 42).
const ALTURA_ABA: f32 = 40.0;

impl Desktop {
    /// Abre o shell da aba `id` fora da thread da janela.
    fn abas_start(&mut self, ctx: &egui::Context, id: u64) {
        let Some(tab) = self.t3.abas.tabs.iter_mut().find(|t| t.id == id) else { return };
        tab.starting = true;
        tab.ended = false;
        let (dir, shell, wake) = (PathBuf::from(&tab.cwd), tab.shell.program().to_owned(), ctx.clone());
        self.background(ctx, move || crate::term::start_session_with(Some(shell), &dir, move || wake.request_repaint()).map_err(|e| e.to_string()), move |d, result| {
            let Some(tab) = d.t3.abas.tabs.iter_mut().find(|t| t.id == id) else { return };
            tab.starting = false;
            match result {
                Ok(session) => tab.session = Some(session),
                Err(error) => {
                    tab.error = Some(error);
                    tab.ended = true;
                }
            }
        });
    }

    /// Gaveta com abas e um emulador ANSI ligado a um PTY/ConPTY real.
    pub(super) fn t3_terminal_abas(&mut self, ui: &mut Ui, cwd: &str) {
        self.t3.abas.poll();
        super::atalhos_extra::marcar_terminal_focado(ui.ctx(), false);
        if self.t3.abas.tabs.is_empty() { self.t3.abas.add(cwd); }
        let to_start: Vec<u64> = self.t3.abas.tabs.iter()
            .filter(|tab| tab.session.is_none() && !tab.starting && !tab.ended)
            .map(|tab| tab.id).collect();
        for id in to_start { self.abas_start(ui.ctx(), id); }
        let active = self.t3.abas.active.min(self.t3.abas.tabs.len() - 1);
        self.t3.abas.active = active;

        let top = ui.max_rect().top() - 10.0;
        let handle = Rect::from_min_max(pos2(ui.max_rect().left(), top), pos2(ui.max_rect().right(), top + 8.0));
        let drag = ui.interact(handle, Id::new("t3-terminal-alca"), Sense::drag());
        if drag.hovered() || drag.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            ui.painter().rect_filled(Rect::from_center_size(handle.center(), vec2(46.0, 3.0)), 2, PALE.gamma_multiply(0.6));
        }
        if drag.dragged() { self.t3.term_height -= drag.drag_delta().y; }

        let mut close_tab = None;
        let mut select = None;
        let mut new_tab = false;
        let mut restart = false;
        let mut clear = false;
        let mut close_all = false;
        let mut toggle_split = false;
        let dividido = self.t3.abas.posicao_dividida(active).is_some();
        let mut interrupt = false;
        let mut chosen_shell = None;
        let running = self.t3.abas.tabs[active].session.is_some() && !self.t3.abas.tabs[active].ended;
        let active_shell = self.t3.abas.tabs[active].shell.clone();
        // v0.2.2: as abas do terminal do vídeo (q_045–049): faixa de 40 px, aba escolhida na tinta com sublinhado
        // branco de 2 px, as outras em cinza sem fundo, "+" cinza e um divisor fino embaixo. As ações viram chips
        // discretos de contorno à direita.
        let faixa_topo = ui.cursor().top();
        ui.horizontal(|ui| {
            ui.set_min_height(ALTURA_ABA);
            ui.spacing_mut().item_spacing.x = 2.0;
            let tabs_width = (ui.available_width() - 400.0).max(120.0);
            let (_, title) = ui.allocate_exact_size(vec2(0.0, ALTURA_ABA), Sense::hover());
            title.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "Terminal"));
            ui.allocate_ui_with_layout(vec2(tabs_width, ALTURA_ABA), Layout::left_to_right(Align::Center), |ui| {
                egui::ScrollArea::horizontal().id_salt("t3-abas").auto_shrink([true, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (index, tab) in self.t3.abas.tabs.iter().enumerate() {
                            let selected = index == active;
                            let galley = ui.painter().layout_no_wrap(tab.title.clone(), FontId::proportional(tipo::CORPO), c_ink());
                            let (rect, response) = ui.allocate_exact_size(vec2(12.0 + 16.0 + 7.0 + galley.size().x + 8.0 + 16.0 + 6.0, ALTURA_ABA), Sense::click());
                            response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &tab.title));
                            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                            let liga = motion::toggle(ui.ctx(), response.id.with("on"), selected, 0.16);
                            let tinta = mix(mix(c_muted(), c_ink(), 0.5 * hover), c_ink(), liga);
                            // O estado pela forma: o ícone do terminal; a aba encerrada ganha um ponto vermelho discreto.
                            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 12.0 + 8.0, rect.center().y), Vec2::splat(icone::PADRAO)), Icon::Terminal, tinta);
                            if tab.ended {
                                ui.painter().circle_filled(pos2(rect.left() + 12.0 + 15.0, rect.center().y - 6.0), 2.5, crate::tema::papeis_lateral().perigo);
                            }
                            ui.painter().galley_with_override_text_color(pos2(rect.left() + 12.0 + 16.0 + 7.0, rect.center().y - galley.size().y / 2.0), galley, tinta);
                            if liga > 0.01 {
                                let meia = rect.width() / 2.0 * liga;
                                ui.painter().rect_filled(Rect::from_min_max(pos2(rect.center().x - meia, rect.bottom() - 2.0), pos2(rect.center().x + meia, rect.bottom())), 1, c_ink());
                            }
                            let close = Rect::from_center_size(pos2(rect.right() - 6.0 - 8.0, rect.center().y), Vec2::splat(16.0));
                            let close_response = ui.interact(close, response.id.with("x"), Sense::click());
                            let mostra_x = hover.max(liga) * 0.7;
                            icon(ui.painter(), close.shrink(4.0), Icon::Close, if close_response.hovered() { c_ink() } else { c_muted().gamma_multiply(mostra_x) });
                            if close_response.on_hover_text("Fechar esta aba").clicked() { close_tab = Some(index); }
                            else if response.clicked() { select = Some(index); }
                        }
                        let (rect, response) = ui.allocate_exact_size(vec2(30.0, ALTURA_ABA), Sense::click());
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Nova aba de terminal"));
                        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                        icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(icone::PADRAO)), Icon::Plus, mix(c_muted(), c_ink(), hover));
                        if response.on_hover_text("Nova aba de terminal").clicked() { new_tab = true; }
                    });
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.menu_button(RichText::new(active_shell.label()).size(tipo::SECUNDARIO).color(c_muted()), |ui| {
                    for shell in [crate::term::ShellChoice::PowerShell, crate::term::ShellChoice::Cmd, crate::term::ShellChoice::Bash] {
                        if ui.selectable_label(active_shell == shell, shell.label()).clicked() { chosen_shell = Some(shell); }
                    }
                });
                for (label, id) in [("Fechar", 0), ("Limpar", 1), (if running { "Ctrl+C" } else { "Reiniciar" }, 2), (if dividido { "Unir" } else { "Dividir" }, 3)] {
                    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(tipo::SECUNDARIO), c_ink());
                    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 22.0, 26.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect(rect, 13, camada(estado::HOVER, hover), Stroke::new(1.0_f32, super::t3::c_contorno()), StrokeKind::Inside);
                    ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, mix(c_muted(), c_ink(), hover));
                    if labeled(response, label).clicked() {
                        match id { 0 => close_all = true, 1 => clear = true, 3 => toggle_split = true, _ if running => interrupt = true, _ => restart = true }
                    }
                }
            });
        });
        let linha_y = faixa_topo + ALTURA_ABA;
        ui.painter().hline(ui.max_rect().x_range(), linha_y, Stroke::new(1.0_f32, c_line()));
        ui.add_space(4.0);

        self.terminal_paineis(ui, active, cwd, interrupt);

        if let Some(shell) = chosen_shell {
            self.t3.abas.default_shell = shell.clone();
            self.t3.abas.tabs[active].shell = shell;
            restart = true;
        }
        if clear { if let Some(session) = &self.t3.abas.tabs[active].session { session.clear(); } }
        if restart {
            let tab = &mut self.t3.abas.tabs[active];
            if let Some(session) = tab.session.take() { session.kill(); }
            tab.error = None;
            tab.size = None;
            let id = tab.id;
            self.abas_start(ui.ctx(), id);
            self.t3.abas.focus = true;
        }
        if let Some(index) = select { self.t3.abas.active = index; self.t3.abas.focus = true; }
        if new_tab { self.t3.abas.add(cwd); }
        if let Some(index) = close_tab {
            self.t3.abas.close(index);
            if self.t3.abas.tabs.is_empty() { self.t3.term_open = false; }
        }
        if toggle_split { self.t3.abas.alternar_divisao(cwd); }
        if close_all { self.t3.term_open = false; }
    }

}

impl Desktop {
    /// Uma tela, ou duas lado a lado quando o terminal está dividido.
    fn terminal_paineis(&mut self, ui: &mut Ui, active: usize, cwd: &str, interrupt: bool) {
        match self.t3.abas.posicao_dividida(active) {
            None => self.terminal_tela(ui, active, cwd, interrupt),
            Some(outra) => {
                ui.columns(2, |cols| {
                    self.terminal_tela(&mut cols[0], active, cwd, interrupt);
                    self.terminal_tela(&mut cols[1], outra, cwd, false);
                });
            }
        }
    }

    /// Uma tela de terminal (a aba `active`): saída, links, rolagem e teclado. `interrupt` pede Ctrl+C vindo da barra.
    fn terminal_tela(&mut self, ui: &mut Ui, active: usize, cwd: &str, mut interrupt: bool) {
        let output_height = (ui.available_height() - 34.0).max(50.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), output_height), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Tela do terminal"));
        // v0.2.2: o corpo do terminal do vídeo é o próprio cartão (sem caixa preta dentro dele).
        ui.painter().rect_filled(rect, 4, c_card());
        if response.clicked() { response.request_focus(); }
        if response.has_focus() { super::atalhos_extra::marcar_terminal_focado(ui.ctx(), true); }
        if self.t3.abas.focus && self.t3.abas.tabs[active].session.is_some() && !self.t3.abas.tabs[active].ended {
            response.request_focus();
            self.t3.abas.focus = false;
        }

        // v0.2.2: mono 14 com entrelinha mais solta (o vídeo usa 16/28; 1,45 ainda serve a programas de tela cheia).
        let font_size = 14.0;
        let font_id = FontId::monospace(font_size);
        let char_width = ui.painter().layout_no_wrap("M".to_owned(), font_id.clone(), PAPER).size().x.max(1.0);
        let line_height = font_size * 1.45;
        let cols = ((rect.width() - 14.0) / char_width).floor().clamp(2.0, 300.0) as u16;
        let rows = ((rect.height() - 12.0) / line_height).floor().clamp(2.0, 150.0) as u16;
        let mut paste = None;
        let tab = &mut self.t3.abas.tabs[active];
        if let Some(session) = &tab.session {
            if tab.size != Some((cols, rows)) { session.resize(cols, rows); tab.size = Some((cols, rows)); }
            let frame = session.screen_frame();
            let focused = response.has_focus();
            draw_terminal(ui.painter(), rect, &frame, font_id, font_size, char_width, line_height, focused);
            let (ctrl, command) = ui.input(|i| (i.modifiers.ctrl, i.modifiers.command));
            if response.hovered() && super::paineis::is_activation(ctrl, command, cfg!(target_os = "macos"))
                && let Some(p) = response.hover_pos()
            {
                let col = ((p.x - rect.left() - 7.0) / char_width).floor();
                let row = ((p.y - rect.top() - 5.0) / line_height).floor();
                if col >= 0.0 && row >= 0.0 && row < f32::from(frame.rows) {
                    let celulas: Vec<String> = (0..frame.cols).map(|c| frame.cell(row as u16, c).map(|x| if x.continuation { String::new() } else { x.text.clone() }).unwrap_or_default()).collect();
                    if let Some(link) = super::paineis::link_na_coluna(&celulas, col as usize) {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        let y = rect.top() + 5.0 + (row + 1.0) * line_height - 1.0;
                        let x0 = rect.left() + 7.0 + link.start as f32 * char_width;
                        ui.painter().line_segment([pos2(x0, y), pos2(x0 + (link.end - link.start) as f32 * char_width, y)], Stroke::new(1.0_f32, PAPER));
                        if response.clicked() {
                            if super::paineis::link_local(&link.text) {
                                super::paineis::abrir_link_na_previa(ui.ctx(), cwd, &link.text);
                                self.t3.diff_open = true;
                            } else {
                                super::paineis::abrir_link(&link, cwd);
                            }
                        }
                    }
                }
            }
            let scroll = if response.hovered() { ui.input(|input| input.smooth_scroll_delta.y) } else { 0.0 };
            if scroll.abs() >= line_height {
                let amount = (scroll / line_height).round() as isize;
                session.scroll(amount);
            }
            if focused && !tab.ended {
                for event in ui.input(|input| input.events.clone()) {
                    match event {
                        egui::Event::Text(text) => { session.send_bytes(&terminal_text_input(&text, frame.bracketed_paste)); }
                        egui::Event::Paste(text) => paste = Some(text),
                        egui::Event::Key { key, pressed: true, modifiers, .. } => {
                            if (modifiers.ctrl || modifiers.command) && key == Key::C { interrupt = true; }
                            else if (modifiers.ctrl || modifiers.command) && key == Key::L { session.clear(); }
                            else if let Some(bytes) = terminal_key_bytes(key, modifiers, frame.application_cursor) { session.send_bytes(&bytes); }
                        }
                        _ => {}
                    }
                }
            }
            if let Some(text) = paste { session.send_bytes(&terminal_text_input(&text, frame.bracketed_paste)); }
            if interrupt { session.interrupt(); }
        } else {
            let hint = if tab.starting { "Abrindo o shell…" } else if tab.ended { "Shell encerrado. Use Reiniciar ou escolha outro shell." } else { "Shell aberto na pasta da thread. Clique na tela para digitar." };
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, hint, font(12.5, "dm"), SIDE_MUTED);
        }
        if let Some(error) = &self.t3.abas.tabs[active].error {
            ui.label(RichText::new(error).size(11.5).color(crate::tema::papeis_lateral().perigo));
        }

    }
}

fn terminal_text_input(text: &str, bracketed: bool) -> Vec<u8> {
    let line_ending = if cfg!(windows) { "\r\n" } else { "\r" };
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', line_ending);
    let payload = normalized.as_bytes();
    if bracketed {
        let mut bytes = b"\x1b[200~".to_vec();
        bytes.extend_from_slice(payload);
        bytes.extend_from_slice(b"\x1b[201~");
        bytes
    } else {
        payload.to_vec()
    }
}

fn terminal_key_bytes(key: Key, modifiers: egui::Modifiers, application_cursor: bool) -> Option<Vec<u8>> {
    let control = modifiers.ctrl || modifiers.command;
    if control {
        let byte = match key {
            Key::A => 1, Key::B => 2, Key::C => 3, Key::D => 4, Key::E => 5, Key::F => 6,
            Key::G => 7, Key::H => 8, Key::I => 9, Key::J => 10, Key::K => 11, Key::L => 12,
            Key::M => 13, Key::N => 14, Key::O => 15, Key::P => 16, Key::Q => 17, Key::R => 18,
            Key::S => 19, Key::T => 20, Key::U => 21, Key::V => 22, Key::W => 23, Key::X => 24,
            Key::Y => 25, Key::Z => 26, Key::Space => 0, _ => return None,
        };
        return Some(vec![byte]);
    }
    let sequence: &[u8] = match key {
        Key::Enter => if cfg!(windows) { b"\r\n" } else { b"\r" },
        Key::Tab if modifiers.shift => b"\x1b[Z",
        Key::Tab => b"\t",
        Key::Escape => b"\x1b",
        Key::Backspace => b"\x7f",
        Key::ArrowUp => if application_cursor { b"\x1bOA" } else { b"\x1b[A" },
        Key::ArrowDown => if application_cursor { b"\x1bOB" } else { b"\x1b[B" },
        Key::ArrowRight => if application_cursor { b"\x1bOC" } else { b"\x1b[C" },
        Key::ArrowLeft => if application_cursor { b"\x1bOD" } else { b"\x1b[D" },
        Key::Home => if application_cursor { b"\x1bOH" } else { b"\x1b[H" },
        Key::End => if application_cursor { b"\x1bOF" } else { b"\x1b[F" },
        Key::Insert => b"\x1b[2~",
        Key::Delete => b"\x1b[3~",
        Key::PageUp => b"\x1b[5~",
        Key::PageDown => b"\x1b[6~",
        Key::F1 => b"\x1bOP", Key::F2 => b"\x1bOQ", Key::F3 => b"\x1bOR", Key::F4 => b"\x1bOS",
        Key::F5 => b"\x1b[15~", Key::F6 => b"\x1b[17~", Key::F7 => b"\x1b[18~", Key::F8 => b"\x1b[19~",
        Key::F9 => b"\x1b[20~", Key::F10 => b"\x1b[21~", Key::F11 => b"\x1b[23~", Key::F12 => b"\x1b[24~",
        _ => return None,
    };
    Some(sequence.to_vec())
}

fn terminal_color(color: vt100::Color, default: Color32) -> Color32 {
    const BASIC: [(u8, u8, u8); 16] = [
        (0, 0, 0), (205, 49, 49), (13, 188, 121), (229, 229, 16),
        (36, 114, 200), (188, 63, 188), (17, 168, 205), (229, 229, 229),
        (102, 102, 102), (241, 76, 76), (35, 209, 139), (245, 245, 67),
        (59, 142, 234), (214, 112, 214), (41, 184, 219), (255, 255, 255),
    ];
    match color {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
        vt100::Color::Idx(index) if index < 16 => {
            let (r, g, b) = BASIC[usize::from(index)];
            Color32::from_rgb(r, g, b)
        }
        vt100::Color::Idx(index) if index < 232 => {
            let value = usize::from(index - 16);
            let channel = |component: usize| if component == 0 { 0 } else { (55 + component as u8 * 40).min(255) };
            Color32::from_rgb(channel(value / 36), channel((value / 6) % 6), channel(value % 6))
        }
        vt100::Color::Idx(index) => {
            let gray = 8 + (index - 232) * 10;
            Color32::from_gray(gray)
        }
    }
}

fn draw_terminal(
    painter: &egui::Painter,
    rect: Rect,
    frame: &crate::term::ScreenFrame,
    font_id: FontId,
    font_size: f32,
    char_width: f32,
    line_height: f32,
    focused: bool,
) {
    let origin = pos2(rect.left() + 7.0, rect.top() + 5.0);
    let default_fg = Color32::from_rgb(224, 224, 224); // ENCAIXE o-voz-ui: cinza neutro.
    let default_bg = Color32::from_rgb(10, 10, 10); // ENCAIXE o-voz-ui: preto neutro.
    for row in 0..frame.rows {
        for col in 0..frame.cols {
            let Some(cell) = frame.cell(row, col) else { continue };
            let cell_rect = Rect::from_min_size(pos2(origin.x + f32::from(col) * char_width, origin.y + f32::from(row) * line_height), vec2(char_width, line_height));
            let mut fg = terminal_color(cell.fg, default_fg);
            let mut bg = terminal_color(cell.bg, default_bg);
            if cell.inverse { std::mem::swap(&mut fg, &mut bg); }
            if bg != default_bg { painter.rect_filled(cell_rect, 0.0, bg); }
            let separador = !cell.continuation && powerline::pintar(painter, cell_rect, &cell.text, if cell.dim { fg.gamma_multiply(0.65) } else { fg });
            if !separador && !cell.continuation && !cell.text.is_empty() {
                if cell.dim { fg = fg.gamma_multiply(0.65); }
                painter.text(cell_rect.left_top(), Align2::LEFT_TOP, &cell.text, font_id.clone(), fg);
            }
            if cell.underline && !cell.continuation {
                painter.line_segment([pos2(cell_rect.left(), cell_rect.bottom() - 2.0), pos2(cell_rect.right(), cell_rect.bottom() - 2.0)], Stroke::new(1.0_f32, fg));
            }
        }
    }
    if focused && let Some((row, col)) = frame.cursor && row < frame.rows && col < frame.cols {
        let cursor = Rect::from_min_size(pos2(origin.x + f32::from(col) * char_width, origin.y + f32::from(row) * line_height), vec2(char_width, line_height));
        painter.rect_stroke(cursor, 0.0, Stroke::new(1.0_f32, crate::tema::papeis_lateral().foco.gamma_multiply(0.85)), StrokeKind::Inside);
    }
    let _ = font_size;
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
    fn novas_abas_herdam_o_shell_escolhido() {
        let mut abas = Abas::default();
        abas.default_shell = crate::term::ShellChoice::Bash;
        abas.add("C:/repo");
        assert_eq!(abas.tabs[0].shell, crate::term::ShellChoice::Bash);
    }

    #[test]
    fn teclas_e_paste_seguem_os_modulos_do_terminal_t3() {
        let plain = egui::Modifiers::default();
        assert_eq!(terminal_key_bytes(Key::ArrowUp, plain, false), Some(b"\x1b[A".to_vec()));
        assert_eq!(terminal_key_bytes(Key::ArrowUp, plain, true), Some(b"\x1bOA".to_vec()));
        assert_eq!(terminal_key_bytes(Key::Backspace, plain, false), Some(vec![0x7f]));
        let line_ending = if cfg!(windows) { b"\r\n".as_slice() } else { b"\r".as_slice() };
        let mut multiline = b"a".to_vec();
        multiline.extend_from_slice(line_ending);
        multiline.push(b'b');
        assert_eq!(terminal_text_input("a\r\nb", false), multiline);
        assert_eq!(terminal_text_input("cole", true), b"\x1b[200~cole\x1b[201~".to_vec());
    }

    #[test]
    fn saida_da_sessao_chega_na_aba_certa() {
        let mut abas = Abas::default();
        abas.add(&std::env::temp_dir().to_string_lossy());
        abas.add(&std::env::temp_dir().to_string_lossy());
        let session = crate::term::start_session_with(Some("cmd.exe".into()), &std::env::temp_dir(), || {}).unwrap();
        session.send_line("echo so na primeira");
        abas.tabs[0].session = Some(session);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let contains_output = |index: usize, abas: &Abas| {
            abas.tabs[index].session.as_ref().is_some_and(|session| {
                let frame = session.screen_frame();
                let text: String = frame.cells.iter().map(|cell| cell.text.as_str()).collect();
                text.contains("so na primeira")
            })
        };
        while std::time::Instant::now() < deadline && !contains_output(0, &abas) {
            abas.poll();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(contains_output(0, &abas), "a resposta deve chegar na tela da primeira aba");
        assert!(abas.tabs[1].session.is_none());
    }
}
