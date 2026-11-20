//! A fila de mensagens do compositor, com "enviar agora".
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/ComposerQueuedMessages.tsx).

use super::*;

impl Desktop {
    /// Edita a fila sem usar o compositor nem disparar um turno.
    pub(in crate::desktop) fn queue_ui(&mut self, ui: &mut Ui, index: usize) {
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
    pub(in crate::desktop) fn drain_queue(&mut self, ctx: &egui::Context, id: &str) {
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
}
