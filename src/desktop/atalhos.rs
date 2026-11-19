//! Janela "Atalhos de teclado": mostra a tecla de cada comando do Início, deixa trocar (clique em Mudar e aperte a nova
//! combinação), recusa conflito e tecla solta, e grava só o que difere do padrão em `atalhos.json`. A lógica (padrões,
//! conflitos, arquivo) fica em `t3::atalhos`; aqui só a leitura das teclas do egui e o desenho.

use super::*;
use eframe::egui::{Key, Modifiers};
use crate::t3::atalhos::{CONFIGURABLE, key_string};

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
        other => {
            let mut chars = other.chars();
            let first = chars.next()?;
            Key::from_name(&(first.to_uppercase().collect::<String>() + chars.as_str()))?
        }
    };
    Some((modifiers, key))
}

impl Desktop {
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
            for (command, label) in CONFIGURABLE {
                ui.horizontal(|ui| {
                    ui.add_sized([280.0, 24.0], egui::Label::new(RichText::new(*label).size(14.0).color(c_ink())).halign(Align::LEFT));
                    let waiting = self.t3.keys_capture.as_deref() == Some(*command);
                    let shown = if waiting { "Aperte as teclas…".to_owned() } else { self.t3.keys.label_for(command) };
                    ui.add_sized([150.0, 24.0], egui::Label::new(RichText::new(shown).monospace().size(13.5).color(if waiting { AMBER } else { TEAL })));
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
                ui.label(RichText::new(&self.t3.keys_note).size(13.0).color(if self.t3.keys_note.starts_with("Pronto") || self.t3.keys_note.contains("voltou") { TEAL } else { CORAL }));
            }
        });
        if !open {
            self.t3.keys_open = false;
            self.t3.keys_capture = None;
            self.t3.keys_note.clear();
        }
    }
}
