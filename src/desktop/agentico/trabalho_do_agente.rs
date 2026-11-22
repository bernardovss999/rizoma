//! O raciocínio ("Pensando" / "Pensou") e a lista de tarefas do agente.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/TimelineWorkEntryRow.tsx, TodoListCard.tsx).

use super::*;

impl Desktop {
    /// O bloco "Pensando…" / "Pensou": recolhido, mostra a primeira linha do raciocínio.
    pub(in crate::desktop) fn thinking_ui(&mut self, ui: &mut Ui, key: &str, message: &Message, live: bool) {
        if message.thinking.trim().is_empty() {
            return;
        }
        let id = Id::new(("pensou", key));
        let open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let flat: String = message.thinking.split_whitespace().collect::<Vec<_>>().join(" ");
        let head = if live && message.text.is_empty() { "Pensando" } else { "Pensou" };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), altura::PEQUENO), Sense::click());
        let hover = motion::toggle(ui.ctx(), id.with("h"), response.hovered(), estado::TRANSICAO);
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 8.0, rect.center().y), Vec2::splat(icone::MINI)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, c_muted());
        // v0.1.6: brilho num cosseno liso a 30 fps (o `|sin|` de antes tinha quina e redesenhava a 16 fps).
        let shine = if live && message.text.is_empty() { movimento::brilho_vivo(ui.ctx(), 1.2, 0.55) } else { 1.0 };
        let head_rect = ui.painter().text(pos2(rect.left() + 20.0, rect.center().y), Align2::LEFT_CENTER, head, FontId::proportional(tipo::CORPO), mix(c_muted(), c_ink(), hover).gamma_multiply(shine));
        if !open {
            let room = rect.right() - head_rect.right() - 12.0;
            let mut preview = flat.clone();
            while preview.chars().count() > 10 && ui.painter().layout_no_wrap(preview.clone(), FontId::proportional(tipo::CORPO), c_muted()).size().x > room {
                let keep = preview.chars().count() * 4 / 5;
                preview = format!("{}…", preview.chars().take(keep).collect::<String>().trim_end_matches('…'));
            }
            ui.painter().text(pos2(head_rect.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, preview, FontId::proportional(tipo::CORPO), c_muted());
        }
        if response.clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(id, !open));
        }
        if open {
            let shown = ui.ctx().animate_bool_with_time(id.with("abre"), true, if motion::get(ui.ctx()).on { 0.18 } else { 0.0 });
            Frame::new().inner_margin(Margin { left: 20, right: 0, top: 0, bottom: 4 }).show(ui, |ui| {
                ui.multiply_opacity(shown);
                ui.add(egui::Label::new(RichText::new(message.thinking.trim()).size(tipo::CONTROLE).color(c_muted()).italics()).wrap().selectable(true));
            });
        }
        if live {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
    }

    /// O plano do agente (`TodoWrite` / `todo_list`): título com o progresso e cada passo com o estado.
    pub(in crate::desktop) fn todos_ui(&mut self, ui: &mut Ui, message: &Message) {
        if message.todos.is_empty() {
            return;
        }
        let done = message.todos.iter().filter(|t| t.status == "completed").count();
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(margem(espaco::M + espaco::XXS, espaco::S)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(bold("Plano", tipo::CORPO, c_ink()));
                ui.label(RichText::new(format!("{done} de {}", message.todos.len())).size(tipo::SECUNDARIO).color(c_muted()));
                let (bar, _) = ui.allocate_exact_size(vec2(90.0, 6.0), Sense::hover());
                ui.painter().rect_filled(bar, 3, c_line().gamma_multiply(0.6));
                let f = ui.ctx().animate_value_with_time(ui.id().with(("plano", message.at.as_str())), done as f32 / message.todos.len().max(1) as f32, 0.3);
                ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * f, bar.height())), 3, c_destaque_texto());
            });
            for todo in &message.todos {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), altura::PEQUENO), Sense::hover());
                let mark = Rect::from_center_size(pos2(rect.left() + 9.0, rect.center().y), Vec2::splat(13.0));
                match todo.status.as_str() {
                    "completed" => {
                        ui.painter().rect_filled(mark, 4, c_destaque_texto());
                        icon(ui.painter(), mark.shrink(1.5), Icon::Check, Color32::WHITE);
                    }
                    "in_progress" => {
                        ui.painter().rect_stroke(mark, 4, Stroke::new(1.4_f32, c_destaque_texto()), StrokeKind::Inside);
                        ui.painter().rect_filled(mark.shrink(4.0), 2, c_destaque_texto());
                    }
                    _ => {
                        ui.painter().rect_stroke(mark, 4, Stroke::new(1.2_f32, c_muted()), StrokeKind::Inside);
                    }
                }
                let color = if todo.status == "completed" { c_muted() } else { c_ink() };
                ui.painter().text(pos2(rect.left() + 26.0, rect.center().y), Align2::LEFT_CENTER, &todo.text, FontId::proportional(tipo::CORPO), color);
            }
        });
        ui.add_space(4.0);
    }
}
