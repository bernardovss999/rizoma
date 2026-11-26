//! Janela "Atalhos de teclado": mostra a tecla de cada comando do Início, deixa trocar (clique em Mudar e aperte a nova
//! combinação), recusa conflito e tecla solta, e grava só o que difere do padrão em `atalhos.json`. A lógica (padrões,
//! conflitos, arquivo) fica em `t3::atalhos`; aqui só a leitura das teclas do egui e o desenho.

use super::*;
use super::t3::Action;
use eframe::egui::{Key, Modifiers};
use crate::t3::atalhos::key_string;

/// A tecla do egui como o texto do atalho (`k`, `[`, `enter`, `f6`). `None` para as que não servem de atalho.
fn key_name(key: Key) -> Option<String> {
    let name = key.name();
    Some(match name {
        "[" | "OpenBracket" => "[".into(),
        "]" | "CloseBracket" => "]".into(),
        "Enter" => "enter".into(),
        "Space" => "space".into(),
        "Comma" | "," => ",".into(),
        "Period" | "." => ".".into(),
        "Slash" | "/" => "/".into(),
        "Minus" | "-" => "-".into(),
        n if n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_alphanumeric()) => n.to_lowercase(),
        n if n.len() <= 3 && n.starts_with('F') && n[1..].chars().all(|c| c.is_ascii_digit()) => n.to_lowercase(),
        _ => return None,
    })
}

/// Se o atalho pediu o menu desta thread, abre o menu de contexto da linha logo abaixo dela (a linha chama isto antes
/// de `response.context_menu`).
pub(super) fn abrir_menu_pedido(ctx: &egui::Context, response: &egui::Response, thread_id: &str) {
    let key = egui::Id::new("menu_da_thread_pedido");
    if ctx.data(|d| d.get_temp::<String>(key)).as_deref() == Some(thread_id) {
        ctx.data_mut(|d| d.remove::<String>(key));
        let at = egui::pos2(response.rect.left() + 24.0, response.rect.bottom());
        // O egui 0.32 só abre o menu de contexto de um ponto qualquer por `open_popup_at`; o substituto (`Popup`) ancora na resposta.
        #[allow(deprecated)]
        ctx.memory_mut(|m| m.open_popup_at(egui::Popup::default_response_id(response), Some(at)));
    }
}

/// Consome a tecla só se os modificadores forem exatamente esses. O `consume_key` do egui aceita Shift a mais, e
/// `mod+]` engolia `mod+shift+]` (e `mod+d` engolia `mod+shift+d`).
pub(super) fn consumir_exato(i: &mut egui::InputState, modifiers: Modifiers, key: Key) -> bool {
    let mut achou = false;
    let altgr = super::tecla_altgr::digitou_com_altgr(&i.events); // ENCAIXE paridade-c: surfaceShortcutKey do T3
    i.events.retain(|e| match e {
        egui::Event::Key { key: k, pressed: true, modifiers: m, .. } if !achou && *k == key && m.matches_exact(modifiers) && !(altgr && m.ctrl && m.alt) => {
            achou = true;
            false
        }
        _ => true,
    });
    achou
}

/// O atalho (`keys::Shortcut`) como as teclas do egui, para `consume_key`.
pub(super) fn egui_binding(shortcut: &crate::t3::keys::Shortcut) -> Option<(Modifiers, Key)> {
    let mut modifiers = Modifiers::NONE;
    if shortcut.modifier || shortcut.ctrl {
        modifiers = modifiers | Modifiers::COMMAND;
    }
    if shortcut.shift {
        modifiers = modifiers | Modifiers::SHIFT;
    }
    if shortcut.alt {
        modifiers = modifiers | Modifiers::ALT;
    }
    let key = match shortcut.key.as_str() {
        "[" => Key::OpenBracket,
        "]" => Key::CloseBracket,
        "enter" => Key::Enter,
        " " | "space" => Key::Space,
        "," => Key::Comma,
        "." => Key::Period,
        "/" => Key::Slash,
        "-" => Key::Minus,
        "arrowup" => Key::ArrowUp,
        "arrowdown" => Key::ArrowDown,
        "arrowleft" => Key::ArrowLeft,
        "arrowright" => Key::ArrowRight,
        other => {
            let mut chars = other.chars();
            let first = chars.next()?;
            Key::from_name(&(first.to_uppercase().collect::<String>() + chars.as_str()))?
        }
    };
    Some((modifiers, key))
}

/// Navegação do t3code: voltar/avançar, reabrir a visão fechada, salto por número, fixar e nova thread por atalho
/// (`navigationHistory.ts`, `ReopenClosedViewShortcut.tsx`, `threadJumpIndexFromCommand`).
/// Quantas vezes a navegação por teclas resolveu atalhos (só quando há tecla apertada; os testes provam isso).
// Por thread: cada teste conta só o próprio app (os outros apertam teclas em paralelo).
thread_local!(pub(in crate::desktop) static NAV_KEYS_RESOLVIDOS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

impl Desktop {
    /// Lê as preferências da navegação (`navegacao.json`) na primeira vez e registra o lugar e as visões fechadas.
    pub(super) fn nav_sync(&mut self) {
        let side = &mut self.t3.side;
        let first_load = !side.prefs_loaded;
        if !side.prefs_loaded {
            side.prefs_loaded = true;
            if let Some(local) = &self.local
                && let Ok(raw) = std::fs::read_to_string(local.data_path("navegacao.json"))
            {
                side.prefs = crate::t3::navegacao::Prefs::parse(&raw);
            }
            if let Some(local) = &self.local
                && let Ok(raw) = std::fs::read_to_string(local.data_path("ordem-threads.json"))
            {
                side.ordem = crate::t3::ordem_manual::OrdemManual::parse(&raw);
            }
        }
        let mut aviso = None;
        if first_load && let Some(local) = &self.local && let Ok(raw) = std::fs::read_to_string(local.data_path("atalhos.json")) {
            let ignorados = crate::t3::atalhos::Custom::warnings(&raw);
            if !ignorados.is_empty() {
                aviso = Some(format!("Atalhos ignorados, voltaram ao padrão: {}", ignorados.join("; ")));
            }
        }
        let woken = super::barra_logica::wake_due(&mut self.threads, super::t3::stamp_ms(&crate::local::now_stamp()));
        if !woken.is_empty() {
            self.save_threads();
            self.notice(format!("Acordou: {}", woken.join(", ")), false);
        }
        let side = &mut self.t3.side;
        side.nav.visit(self.current.clone());
        if let Some(thread) = self.current.clone().and_then(|id| self.threads.iter_mut().find(|t| t.id == id))
            && thread.marked_unread
        {
            thread.marked_unread = false;
        }
        let side = &mut self.t3.side;
        use crate::t3::navegacao::ClosedView;
        if side.was_diff && !self.t3.diff_open {
            side.closed.remember(ClosedView::Diff);
        }
        if side.was_term && !self.t3.term_open {
            side.closed.remember(ClosedView::Terminal);
        }
        side.was_diff = self.t3.diff_open;
        side.was_term = self.t3.term_open;
        if let Some(texto) = aviso {
            self.notice(texto, true);
        }
    }

    pub(super) fn save_nav_prefs(&self) {
        let Some(local) = &self.local else { return };
        let (path, json) = (local.data_path("navegacao.json"), self.t3.side.prefs.to_json());
        thread::spawn(move || {
            let _ = std::fs::write(path, json);
        });
    }

    /// Voltar ou avançar no histórico das threads abertas.
    pub(super) fn nav_step(&mut self, forward: bool) {
        let ids: std::collections::HashSet<String> = self.threads.iter().filter(|t| !t.archived).map(|t| t.id.clone()).collect();
        let place = if forward { self.t3.side.nav.forward(|id| ids.contains(id)) } else { self.t3.side.nav.back(|id| ids.contains(id)) };
        match place {
            Some(Some(id)) => self.open_thread(&id),
            Some(None) => self.new_thread(),
            None => {}
        }
    }

    /// `view.reopenClosed`: a visão fechada mais recente (diff, terminal ou thread arquivada).
    pub(super) fn reopen_closed(&mut self) {
        use crate::t3::navegacao::ClosedView;
        let (open_diff, open_term) = (self.t3.diff_open, self.t3.term_open);
        let existing: std::collections::HashSet<String> = self.threads.iter().map(|t| t.id.clone()).collect();
        let view = self.t3.side.closed.pop(|view| match view {
            ClosedView::Diff => !open_diff,
            ClosedView::Terminal => !open_term,
            ClosedView::Thread(id) => existing.contains(id),
        });
        match view {
            Some(ClosedView::Diff) => self.t3.diff_open = true,
            Some(ClosedView::Terminal) => {
                self.t3.term_open = true;
                self.t3.abas.focus = true;
            }
            Some(ClosedView::Thread(id)) => {
                self.mark_thread(&id, "desarquivar");
                self.open_thread(&id);
            }
            None => {}
        }
    }

    /// Os atalhos de navegação. Roda antes da leitura geral dos atalhos (consome a tecla que reconhece).
    pub(super) fn nav_keys(&mut self, ctx: &egui::Context) {
        self.nav_sync();
        if self.t3.keys_capture.is_some() {
            return;
        }
        const COMMANDS: &[&str] = &[
            "navigation.back", "navigation.forward", "view.reopenClosed", "thread.pin", "chat.newLocal",
            "chat.newWithoutProject", "thread.copyReference", "filePicker.toggle",
            "thread.jump.1", "thread.jump.2", "thread.jump.3", "thread.jump.4", "thread.jump.5",
            "thread.jump.6", "thread.jump.7", "thread.jump.8", "thread.jump.9",
        ];
        // Sem tecla apertada neste quadro não há o que resolver: antes eram 17 buscas de atalho (com `when` tokenizado) por
        // quadro, mesmo parado.
        if !ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))) {
            return;
        }
        NAV_KEYS_RESOLVIDOS.set(NAV_KEYS_RESOLVIDOS.get() + 1);
        let keys = &self.t3.keys;
        let seletor_aberto = super::atalhos_extra::seletor_aberto(ctx);
        let mut hit: Option<&str> = None;
        ctx.input_mut(|i| {
            for command in COMMANDS {
                if command.starts_with("thread.jump.") && seletor_aberto {
                    continue;
                }
                let Some((modifiers, key)) = keys.shortcut_for(command).and_then(|s| egui_binding(&s)) else { continue };
                if consumir_exato(i, modifiers, key) {
                    hit = Some(command);
                    break;
                }
            }
        });
        let Some(command) = hit else { return };
        match command {
            "navigation.back" => self.nav_step(false),
            "navigation.forward" => self.nav_step(true),
            "view.reopenClosed" => self.reopen_closed(),
            "thread.pin" => {
                if let Some(thread) = self.current.clone().and_then(|id| self.threads.iter().find(|t| t.id == id)) {
                    let what = if thread.pinned { "desafixar" } else { "fixar" };
                    let id = thread.id.clone();
                    self.mark_thread(&id, what);
                }
            }
            "chat.newLocal" => {
                let project = self.project.clone();
                self.run_action(ctx, Action::Project(project));
            }
            "chat.newWithoutProject" => self.run_action(ctx, Action::Project(String::new())),
            "filePicker.toggle" => self.t3.palette = Some(super::t3::Palette { query: "/".into(), index: 0, focus: true }),
            "thread.copyReference" => {
                if let Some(thread) = self.current.as_deref().and_then(|id| self.threads.iter().find(|t| t.id == id)) {
                    ctx.copy_text(format!("{} ({})", thread.title, thread.id));
                }
            }
            jump => {
                if let Some(index) = crate::t3::navegacao::jump_index(jump) {
                    let order = super::barra_logica::visible_order(&self.threads, self.t3.side.sort);
                    // T3 #39968: o rascunho no topo da lista conta como a 1.
                    let rascunho = self.current.is_none() && !self.composer.trim().is_empty();
                    match super::barra_logica::alvo_do_salto(&order, index, rascunho) {
                        Some(Some(id)) => self.open_thread(&id),
                        Some(None) => self.t3.focus_composer = true,
                        None => {}
                    }
                }
            }
        }
        ctx.request_repaint();
    }
}

impl Desktop {
    /// F2 renomeia a thread aberta e Shift+F10 abre o menu dela (como a barra lateral do T3: `Sidebar.tsx`).
    pub(super) fn thread_key_command(&mut self, ctx: &egui::Context, command: &str) {
        if command == "composer.dictate" {
            self.alternar_ditado(ctx);
            return;
        }
        let Some(thread) = self.current.as_deref().and_then(|id| self.threads.iter().find(|t| t.id == id)) else { return };
        let id = thread.id.clone();
        if command == "thread.rename" {
            self.t3.rename = Some(super::barra_lateral::Rename::start(super::barra_lateral::RenameTarget::Thread(id), &thread.title));
        } else {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("menu_da_thread_pedido"), id));
        }
        ctx.request_repaint();
    }

    /// Grava as trocas em `atalhos.json`, em segundo plano (a pasta de dados pode ficar no Drive).
    fn save_keys(&self) {
        let Some(local) = &self.local else { return };
        let (path, json) = (local.data_path("atalhos.json"), self.t3.keys.to_json());
        thread::spawn(move || {
            let _ = std::fs::write(path, json);
        });
    }

    /// Lê a próxima tecla apertada enquanto a janela espera uma nova combinação para `command`.
    fn capture_key(&mut self, ctx: &egui::Context, command: &str) {
        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, modifiers)) = pressed else { return };
        if key == Key::Escape {
            self.t3.keys_capture = None;
            self.t3.keys_note.clear();
            return;
        }
        let Some(name) = key_name(key) else { return }; // tecla que não serve (setas, Tab…): continua esperando
        let text = key_string(&name, modifiers.ctrl || modifiers.command, modifiers.alt, modifiers.shift);
        match text.ok_or_else(|| "Use Ctrl ou Alt junto com a tecla (ou uma tecla F1 a F12).".to_owned()).and_then(|text| self.t3.keys.set(command, &text)) {
            Ok(()) => {
                self.t3.keys_note = format!("Pronto: {}.", self.t3.keys.label_for(command));
                self.t3.keys_capture = None;
                self.save_keys();
            }
            Err(error) => self.t3.keys_note = error,
        }
    }

    /// A janela "Atalhos de teclado" (aberta pela paleta de comandos).
    pub(super) fn keys_window(&mut self, ctx: &egui::Context) {
        if !self.t3.keys_open {
            return;
        }
        if let Some(command) = self.t3.keys_capture.clone() {
            self.capture_key(ctx, &command);
        }
        let mut open = true;
        egui::Window::new("Atalhos de teclado").open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(RichText::new("Clique em Mudar e aperte a nova combinação. Use Ctrl ou Alt junto com a tecla; Esc cancela.").size(13.0).color(c_muted()));
            ui.add_space(6.0);
            // T3 #28612: a busca acha a ação pelo nome ou pelo id do comando.
            let id_busca = egui::Id::new("atalhos-busca-acao");
            let mut busca: String = ui.data(|d| d.get_temp(id_busca)).unwrap_or_default();
            ui.add(egui::TextEdit::singleline(&mut busca).hint_text("Buscar ação").desired_width(f32::INFINITY));
            ui.data_mut(|d| d.insert_temp(id_busca, busca.clone()));
            let acoes = crate::t3::atalhos::buscar_acoes(&busca);
            if acoes.is_empty() {
                ui.label(RichText::new("Nenhum resultado.").size(13.0).color(c_muted()));
            }
            ui.add_space(4.0);
            for (command, label) in &acoes {
                ui.horizontal(|ui| {
                    ui.add_sized([280.0, 24.0], egui::Label::new(RichText::new(*label).size(14.0).color(c_ink())).halign(Align::LEFT));
                    let waiting = self.t3.keys_capture.as_deref() == Some(*command);
                    let shown = if waiting { "Aperte as teclas…".to_owned() } else { self.t3.keys.label_for(command) };
                    ui.add_sized([150.0, 24.0], egui::Label::new(RichText::new(shown).monospace().size(13.5).color(if waiting { c_aviso() } else { c_destaque_texto() })));
                    if ui.button(if waiting { "Cancelar" } else { "Mudar" }).on_hover_text(format!("Trocar o atalho de “{label}”")).clicked() {
                        self.t3.keys_capture = if waiting { None } else { Some((*command).to_owned()) };
                        self.t3.keys_note.clear();
                    }
                    if self.t3.keys.is_custom(command) && ui.button("Restaurar").clicked() {
                        self.t3.keys.reset(command);
                        self.t3.keys_note = format!("{label}: voltou para {}.", self.t3.keys.label_for(command));
                        self.save_keys();
                    }
                });
            }
            if !self.t3.keys_note.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&self.t3.keys_note).size(13.0).color(if self.t3.keys_note.starts_with("Pronto") || self.t3.keys_note.contains("voltou") { c_sucesso() } else { c_perigo() }));
            }
        });
        if !open {
            self.t3.keys_open = false;
            self.t3.keys_capture = None;
            self.t3.keys_note.clear();
        }
    }
}
