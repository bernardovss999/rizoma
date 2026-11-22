//! Os diálogos da janela: projeto, escrita no Vault e o selo de envio.

use super::*;

impl Desktop {
    pub(in crate::desktop) fn project_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.new_project.take() else {
            return;
        };
        let choices: Vec<String> =
            std::iter::once("Obsidian".to_owned()).chain(self.harnesses.iter().map(|h| h.label.clone())).collect();
        let mut open = true;
        let mut submit = false;
        egui::Window::new("Novo projeto")
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(580.0)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label("Nome");
                let named = ui
                    .add(egui::TextEdit::singleline(&mut draft.title).hint_text("Ex.: Sabor na Brasa").desired_width(f32::INFINITY))
                    .changed();
                if named && !draft.id_touched {
                    draft.id = slugify(&draft.title);
                }
                ui.label("Identificador no AI Memory");
                if ui.add(egui::TextEdit::singleline(&mut draft.id).desired_width(f32::INFINITY)).changed() {
                    draft.id_touched = true;
                }
                ui.label(
                    RichText::new(format!(
                        "As memórias ficam em local/{}. Letras, números, hífen ou sublinhado.",
                        if draft.id.is_empty() { "…" } else { &draft.id }
                    ))
                    .size(12.5)
                    .color(c_muted()),
                );
                ui.add_space(4.0);
                ui.label("Onde o trabalho acontece");
                ui.horizontal_wrapped(|ui| {
                    for choice in &choices {
                        let on = draft.origins.contains(choice);
                        if chip(ui, choice, on).clicked() {
                            if on {
                                draft.origins.retain(|o| o != choice);
                            } else {
                                draft.origins.push(choice.clone());
                            }
                        }
                    }
                });
                ui.add_space(4.0);
                ui.label("Descrição (opcional)");
                ui.add(
                    egui::TextEdit::multiline(&mut draft.description)
                        .hint_text("De onde vem o projeto e o que ele cobre.")
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                let ready = !self.saving && !draft.title.trim().is_empty() && !draft.id.trim().is_empty();
                ui.horizontal(|ui| {
                    submit = ui.add_enabled_ui(ready, |ui| primary(ui, "Criar projeto")).inner.clicked();
                    if self.saving {
                        ui.spinner();
                    }
                });
            });
        if submit {
            let (title, id, origins, description) =
                (draft.title.trim().to_owned(), draft.id.trim().to_owned(), draft.origins.clone(), draft.description.clone());
            if self.start(ctx, move |local| Ok(Outcome::ProjectCreated(local.create_project(&title, &id, &origins, &description)?))) {
                self.saving = true;
            }
        }
        if open {
            self.new_project = Some(draft);
        }
    }

    pub(in crate::desktop) fn write_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let mut open = true;
        let mut submit = false;
        egui::Window::new(if draft.memory { "Guardar no AI Memory" } else { "Nova nota no Rizoma" })
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(550.0)
            .collapsible(false)
            .show(ctx, |ui| {
                if draft.memory {
                    ui.horizontal(|ui| {
                        ui.label("Projeto");
                        if let Some(project) = &draft.memory_project {
                            ui.strong(project);
                        } else {
                            self.project_picker(ui);
                            ui.text_edit_singleline(&mut self.project);
                        }
                    });
                }
                ui.label("Título");
                ui.add(egui::TextEdit::singleline(&mut draft.title).desired_width(f32::INFINITY));
                ui.label("Conteúdo em Markdown");
                ui.add(egui::TextEdit::multiline(&mut draft.body).desired_rows(9).desired_width(f32::INFINITY));
                ui.label("Origem");
                ui.add(egui::TextEdit::singleline(&mut draft.source).desired_width(f32::INFINITY));
                let label = if draft.memory { "Guardar memória" } else { "Salvar rascunho" };
                submit = ui
                    .add_enabled_ui(!self.saving && !draft.title.trim().is_empty() && !draft.body.trim().is_empty(), |ui| {
                        primary(ui, label).clicked()
                    })
                    .inner;
            });
        if submit {
            let project = draft.memory_project.clone().unwrap_or_else(|| self.project.clone());
            let memory = draft.memory;
            let title = draft.title.clone();
            let mut body = draft.body.clone();
            let source = draft.source.clone();
            if self.start(ctx, move |local| {
                let path = if memory {
                    if !source.trim().is_empty() {
                        body.push_str(&format!("\n\nOrigem: {source}"));
                    }
                    local.memory_write(&project, &title, &body, "fact")?
                } else {
                    local.capture(&title, &body, &source)?
                };
                Ok(Outcome::Saved(format!(
                    "Salvo em {}",
                    if memory { format!("AI Memory / {project} / {path}") } else { path }
                )))
            }) {
                self.saving = true;
            }
        }
        if open {
            self.draft = Some(draft);
        }
    }

    /// Selo de confirmação: o círculo cresce passando um pouco do tamanho e o visto se desenha.
    pub(in crate::desktop) fn sent_badge(&mut self, ui: &mut Ui) {
        let Some(at) = self.sent_at else {
            return;
        };
        let m = motion::get(ui.ctx());
        if m.now - at > 6.0 {
            self.sent_at = None;
            return;
        }
        let (grow, draw, text) = if m.on {
            (
                ease_out_back(progress(m.now, at, 0.5)),
                ease_out_cubic(progress(m.now, at + 0.18, 0.35)),
                ease_out_cubic(progress(m.now, at + 0.25, 0.4)),
            )
        } else {
            (1.0, 1.0, 1.0)
        };
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
        let center = rect.center();
        let painter = ui.painter();
        painter.circle_filled(center, 13.0 * grow, c_destaque());
        let points = [vec2(-5.5, 0.5), vec2(-1.5, 4.5), vec2(6.0, -4.0)].map(|p| center + p);
        let first = (draw * 2.0).min(1.0);
        let second = (draw * 2.0 - 1.0).max(0.0);
        let stroke = Stroke::new(2.6_f32, c_ink());
        if first > 0.0 {
            painter.line_segment([points[0], points[0] + (points[1] - points[0]) * first], stroke);
        }
        if second > 0.0 {
            painter.line_segment([points[1], points[1] + (points[2] - points[1]) * second], stroke);
        }
        ui.scope(|ui| {
            ui.multiply_opacity(text);
            ui.label(bold("Enviado", 14.0, c_ink()));
        });
    }
}
