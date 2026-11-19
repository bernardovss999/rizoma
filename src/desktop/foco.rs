//! D3: o teclado como o do T3 Code (docs/user/keyboard-focus.md). F6 e Shift+F6 trocam de área (barra de threads,
//! conversa, campo de mensagem, painel de diff, terminal), pulando as escondidas e dando a volta. Na barra de threads,
//! Cima e Baixo andam entre as threads sem abri-las e Enter abre a que está marcada. A escolha das áreas e do cursor
//! está em `crate::t3::keys`; aqui ficam só as teclas e o foco da janela.

use super::*;
use crate::t3::keys::{self, Area};
use eframe::egui::{Key, Modifiers};

#[derive(Default)]
pub(super) struct Foco {
    pub area: Option<Area>,
    /// A thread marcada na barra lateral (ainda não aberta).
    pub thread: Option<String>,
}

impl Foco {
    /// A barra lateral deve desenhar o contorno nesta thread?
    pub fn marks(&self, id: &str) -> bool {
        self.area == Some(Area::Sidebar) && self.thread.as_deref() == Some(id)
    }
}

impl Desktop {
    fn foco_visible(&self) -> Vec<Area> {
        let mut areas = Vec::new();
        if self.t3.side_open {
            areas.push(Area::Sidebar);
        }
        if self.current.is_some() {
            areas.push(Area::Conversation);
        }
        areas.push(Area::Composer);
        if self.t3.diff_open && self.current.is_some() {
            areas.push(Area::Diff);
        }
        if self.t3.term_open {
            areas.push(Area::Terminal);
        }
        areas
    }

    /// As threads que a barra lateral mostra, de cima para baixo (grupos recolhidos ficam de fora).
    fn foco_threads(&self) -> Vec<String> {
        crate::threads::by_project(&self.threads)
            .into_iter()
            .filter(|(project, _)| !self.t3.collapsed.contains(project))
            .flat_map(|(_, list)| list)
            .map(|i| self.threads[i].id.clone())
            .collect()
    }

    pub(super) fn foco_keys(&mut self, ctx: &egui::Context) {
        if self.t3.keys_capture.is_some() || self.t3.palette.is_some() {
            return;
        }
        let typing = ctx.wants_keyboard_input();
        let sidebar = self.t3.foco.area == Some(Area::Sidebar) && !typing;
        let (back, forward, up, down, enter) = ctx.input_mut(|i| {
            let back = i.consume_key(Modifiers::SHIFT, Key::F6);
            let forward = !back && i.consume_key(Modifiers::NONE, Key::F6);
            let (up, down, enter) = if sidebar {
                (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::Enter))
            } else {
                (false, false, false)
            };
            (back, forward, up, down, enter)
        });
        if back || forward {
            let visible = self.foco_visible();
            // Quem clicou no campo de mensagem ou no terminal já está nessa área, mesmo sem ter usado F6.
            let current = if typing && self.t3.foco.area.is_none() { Some(Area::Composer) } else { self.t3.foco.area };
            let Some(next) = keys::next_area(current, &visible, back) else { return };
            self.foco_enter(ctx, next);
            return;
        }
        if up || down {
            let order = self.foco_threads();
            let at = self.t3.foco.thread.as_ref().and_then(|id| order.iter().position(|t| t == id));
            if let Some(index) = keys::step_cursor(order.len(), at, down) {
                self.t3.foco.thread = Some(order[index].clone());
            }
        }
        if enter && let Some(id) = self.t3.foco.thread.clone() {
            self.open_thread(&id);
            self.t3.foco.area = Some(Area::Composer);
        }
    }

    fn foco_enter(&mut self, ctx: &egui::Context, area: Area) {
        // Sai de qualquer campo de texto: as teclas voltam a ser da área nova.
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        self.t3.foco.area = Some(area);
        match area {
            Area::Sidebar => {
                let order = self.foco_threads();
                let known = self.t3.foco.thread.as_ref().is_some_and(|id| order.contains(id));
                if !known {
                    self.t3.foco.thread = self.current.clone().filter(|id| order.contains(id)).or_else(|| order.first().cloned());
                }
            }
            Area::Composer => self.t3.focus_composer = true,
            Area::Terminal => self.t3.abas.focus = true,
            Area::Conversation | Area::Diff => {}
        }
        ctx.request_repaint();
    }
}
