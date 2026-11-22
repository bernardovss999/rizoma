//! Cartões dos subagentes na timeline (lógica em `src/t3/subagentes.rs`), no desenho do `ProviderSubagentBar` do
//! t3code: ícone do provedor, nome, modelo, estado ("Rodando há 12s"), "Roda sozinho" e, ao abrir, a tarefa, os passos
//! e o começo da resposta. Enquanto algum roda, a conversa diz "Aguardando 2 subagentes".

use super::*;
use crate::t3::subagentes::{self, Status};
use crate::threads::Message;
use super::icones::{Icon, icon};
use super::t3::step_icon;
use crate::t3::timeline::step_title;

impl Desktop {
    pub(super) fn subagents_ui(&mut self, ui: &mut Ui, key: &str, message: &Message, live: bool) {
        if message.subagents.is_empty() {
            return;
        }
        let now_ms = crate::threads::now_ms();
        let running = subagentes::running(&message.subagents);
        if live && running > 0 {
            ui.label(RichText::new(subagentes::waiting_label(running)).size(tipo::CORPO).color(c_muted()));
        }
        for sub in &message.subagents {
            let card = format!("{key}#sub#{}", sub.id);
            let open = self.t3.open_groups.contains(&card);
            let frame = Frame::new()
                .fill(c_card())
                .stroke(Stroke::new(1.0_f32, if sub.status.live() { c_destaque_texto().gamma_multiply(0.6) } else { c_line() }))
                .corner_radius(raio::BOLHA)
                .inner_margin(margem(espaco::M + espaco::XXS, espaco::S))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let head = ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        icon(ui.painter(), Rect::from_center_size(ui.cursor().min + vec2(7.0, 10.0), Vec2::splat(12.0)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, c_ink());
                        ui.add_space(16.0);
                        ui.add(egui::Label::new(bold(&sub.name, tipo::CORPO, c_ink())).truncate());
                        if !sub.model.is_empty() {
                            tag(ui, &crate::t3::models::versioned_label(&sub.model, &sub.model), PALE.gamma_multiply(0.6), c_ink());
                        }
                        let (color, text) = match sub.status {
                            Status::Running => (c_destaque_texto(), subagentes::status_label(sub, now_ms)),
                            Status::Failed | Status::Stopped => (c_perigo(), subagentes::status_label(sub, now_ms)),
                            Status::Done => (c_muted(), subagentes::status_label(sub, now_ms)),
                        };
                        ui.label(RichText::new(text).size(tipo::SECUNDARIO).color(color));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("Roda sozinho").size(tipo::SECUNDARIO).color(c_muted()));
                            if !sub.steps.is_empty() {
                                ui.label(RichText::new(subagentes::steps_label(sub.steps.len())).size(tipo::SECUNDARIO).color(c_muted()));
                            }
                        });
                    });
                    if !sub.task.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&sub.task).size(tipo::CONTROLE).color(c_muted())).wrap());
                    }
                    if open {
                        let skip = sub.steps.len().saturating_sub(40);
                        for (i, step) in sub.steps.iter().enumerate().skip(skip) {
                            let (name, detail) = step.split_once(" · ").unwrap_or((step.as_str(), ""));
                            let active = sub.status.live() && i + 1 == sub.steps.len();
                            let (kind, title) = step_title(name, detail, active);
                            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), altura::PEQUENO), Sense::hover());
                            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(icone::PEQUENO)), step_icon(kind), c_muted());
                            ui.painter().with_clip_rect(rect).text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(tipo::CONTROLE), if active { c_ink() } else { c_muted() });
                            if !detail.is_empty() {
                                response.on_hover_text(detail);
                            }
                        }
                        if !sub.summary.is_empty() {
                            ui.add_space(4.0);
                            ui.add(egui::Label::new(RichText::new(&sub.summary).size(tipo::CONTROLE).color(c_ink())).wrap().selectable(true));
                        }
                    }
                    head.response
                });
            let response = frame.response.interact(Sense::click());
            let response = response.on_hover_ui(|ui| super::t3::atividade_ui::dica_do_subagente(ui, sub, now_ms));
            let response = labeled(response, &format!("Subagente {}", sub.name));
            if response.clicked() {
                if open {
                    self.t3.open_groups.remove(&card);
                } else {
                    self.t3.open_groups.insert(card);
                }
            }
            ui.add_space(4.0);
        }
    }
}
