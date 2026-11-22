//! A janela de Automação do Início.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/ChatView.tsx).

use super::*;

impl Desktop {
    pub(in crate::desktop) fn automation_body(&mut self, ui: &mut Ui) {
        self.agenda_section(ui);
        let Some(fontes) = self.fontes.clone() else {
            ui.label(RichText::new("Lendo o OpenBot…").color(c_muted()));
            return;
        };
        if self.wizard_inline(ui, &fontes) {
            return;
        }
        let mut bots: Vec<_> = fontes.bots.to_vec();
        bots.sort_by_key(|b| std::cmp::Reverse(fontes.routines_of(&b.id).len()));
        if self.ag.auto_bot.is_none() {
            self.ag.auto_bot = bots.first().map(|b| b.id.clone());
        }
        let Some(bot) = self.ag.auto_bot.clone().and_then(|id| fontes.bots.iter().find(|b| b.id == id).cloned()) else {
            crate::desktop::gravuras::vazio(ui, crate::desktop::gravuras::Placa::Maos, RichText::new("Nenhum bot com rotina.").color(c_muted()));
            return;
        };
        // Bot escolhido e "+ Nova rotina", como no mockup.
        ui.horizontal(|ui| {
            let pick = select_box(ui, &self.logos, Some(crate::ecosystem::Logo::OpenBot), &bot.name, 210.0);
            Popup::menu(&pick).align(egui::RectAlign::BOTTOM_START).gap(4.0).show(|ui| {
                ui.set_min_width(240.0);
                for b in &bots {
                    let n = fontes.routines_of(&b.id).len();
                    if menu_row(ui, &self.logos, Some(crate::ecosystem::Logo::OpenBot), &format!("{} · {n} rotina{}", b.name, if n == 1 { "" } else { "s" }), b.id == bot.id).clicked() {
                        self.ag.auto_bot = Some(b.id.clone());
                        ui.close();
                    }
                }
            });
            ui.add_space(6.0);
            let (sep, _) = ui.allocate_exact_size(vec2(1.0, 30.0), Sense::hover());
            ui.painter().line_segment([sep.center_top(), sep.center_bottom()], Stroke::new(1.0_f32, c_line()));
            ui.add_space(6.0);
            if mint_button(ui, Icon::Plus, "Nova rotina").clicked() {
                self.creator = Some(esteiras_view::Creator::new(bot.clone(), true));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Margem à direita para a barra de rolagem não cortar o rótulo no canto.
                ui.add_space(14.0);
                let text = format!("{} · {}", crate::ecosystem::pretty(&bot.model), if bot.effort.is_empty() { "esforço padrão".into() } else { crate::t3::models::effort_label(&bot.effort).to_lowercase() });
                let room = ui.available_width().max(60.0);
                ui.label(RichText::new(fit_text(ui, &text, FontId::proportional(12.5), room)).size(12.5).color(c_muted()));
            });
        });
        ui.add_space(10.0);
        // Tabela: rotina, próxima execução, estado e ações.
        let routines: Vec<_> = fontes.routines_of(&bot.id).into_iter().cloned().collect();
        let now_stamp = crate::local::now_stamp();
        Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(0, 4)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let width = ui.available_width();
            let button_w = |label: &str| ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink()).size().x + 48.0;
            let actions_w = button_w("Editar") + button_w("Rodar agora") + 30.0 + 18.0;
            let (next_x, state_x, name_room, next_room) = routine_columns(width, actions_w);
            let cols = [16.0, next_x, state_x];
            let (head, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
            for (x, text) in cols.iter().zip(["Rotina", "Próxima execução", "Estado"]) {
                ui.painter().text(pos2(head.left() + x, head.center().y), Align2::LEFT_CENTER, text, font(13.0, "dm-bold"), c_muted());
            }
            for routine in &routines {
                let (row, _) = ui.allocate_exact_size(vec2(width, 58.0), Sense::hover());
                ui.painter().line_segment([pos2(row.left() + 12.0, row.top()), pos2(row.right() - 12.0, row.top())], Stroke::new(1.0_f32, c_line().gamma_multiply(0.7)));
                let left = row.left() + cols[0];
                icon(ui.painter(), Rect::from_center_size(pos2(left + 8.0, row.center().y), Vec2::splat(17.0)), Icon::Calendar, c_ink());
                let name = fit_text(ui, &routine.name, font(14.5, "dm-bold"), name_room);
                ui.painter().text(pos2(left + 26.0, row.center().y - 9.0), Align2::LEFT_CENTER, name, font(14.5, "dm-bold"), c_ink());
                let agenda = fit_text(ui, &fontes::describe_schedule(&routine.schedule), FontId::proportional(12.5), name_room);
                ui.painter().text(pos2(left + 26.0, row.center().y + 10.0), Align2::LEFT_CENTER, agenda, FontId::proportional(12.5), c_muted());
                let next = if !routine.active { "Próxima: —".to_string() } else { format!("Próxima: {}", friendly_next(&routine.next_run, &now_stamp)) };
                let next = fit_text(ui, &next, FontId::proportional(13.0), next_room);
                ui.painter().text(pos2(row.left() + cols[1], row.center().y), Align2::LEFT_CENTER, next, FontId::proportional(13.0), c_ink());
                // Chave Ativa/Pausada: pede confirmação, como Pausar/Retomar na aba Automações.
                let switch = Rect::from_min_size(pos2(row.left() + cols[2], row.center().y - 10.0), vec2(36.0, 20.0));
                let response = ui.interact(switch, ui.id().with(("chave", &routine.id)), Sense::click());
                let on = motion::toggle(ui.ctx(), response.id.with("v"), routine.active, 0.2);
                ui.painter().rect_filled(switch, 10, mix(c_line(), c_destaque(), on));
                ui.painter().circle_filled(pos2(switch.left() + 10.0 + 16.0 * on, switch.center().y), 7.5, Color32::WHITE);
                ui.painter().text(pos2(switch.right() + 8.0, row.center().y), Align2::LEFT_CENTER, if routine.active { "Ativa" } else { "Pausada" }, FontId::proportional(13.0), c_ink());
                if response.on_hover_text(if routine.active { "Pausar (pede confirmação)" } else { "Retomar (pede confirmação)" }).clicked() {
                    self.confirm = Some(esteiras_view::Confirm::Toggle(routine.clone()));
                }
                // Ações à direita: Rodar agora, Editar e o resto no "…".
                let mut x = row.right() - 12.0;
                let more = Rect::from_min_max(pos2(x - 30.0, row.center().y - 15.0), pos2(x, row.center().y + 15.0));
                x = more.left() - 6.0;
                let more_r = ui.interact(more, ui.id().with(("mais", &routine.id)), Sense::click());
                draw_outline(ui, more, more_r.hovered(), None, "", Some(Icon::More));
                Popup::menu(&more_r).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                    ui.set_min_width(200.0);
                    if ui.button("Ligar a outro bot…").clicked() {
                        self.linker = Some(esteiras_view::Linker { routine: routine.clone(), to: None, instruction: String::new() });
                        ui.close();
                    }
                    for link in fontes.flow_links.iter().filter(|l| l.routine_id == routine.id) {
                        if ui.button(format!("Desligar de {}", fontes.bot_label(&link.to))).clicked() {
                            self.confirm = Some(esteiras_view::Confirm::Unlink(routine.clone(), link.clone()));
                            ui.close();
                        }
                    }
                });
                for (label, which) in [("Editar", Icon::Pencil), ("Rodar agora", Icon::Play)] {
                    let w = ui.painter().layout_no_wrap(label.to_owned(), font(13.0, "dm-bold"), c_ink()).size().x + 48.0;
                    let r = Rect::from_min_max(pos2(x - w, row.center().y - 15.0), pos2(x, row.center().y + 15.0));
                    x = r.left() - 6.0;
                    let resp = ui.interact(r, ui.id().with((label, &routine.id)), Sense::click());
                    draw_outline(ui, r, resp.hovered(), Some(which), label, None);
                    let resp = labeled(resp, label);
                    if resp.clicked() {
                        if label == "Editar" {
                            self.open_editor(&fontes, routine);
                        } else {
                            self.confirm = Some(esteiras_view::Confirm::Run(routine.clone()));
                        }
                    }
                }
            }
        });
        // Esteiras do bot, em pílulas.
        let chains: Vec<_> = fontes.chains.iter().filter(|c| c.from == bot.id || c.to == bot.id).take(6).cloned().collect();
        if !chains.is_empty() {
            ui.add_space(10.0);
            Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(display("Esteiras", 19.0, c_ink()));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for chain in chains {
                        let text = format!("{}{ARROW}{}", fontes.bot_label(&chain.from), fontes.bot_label(&chain.to));
                        let galley = ui.painter().layout_no_wrap(text, font(13.0, "dm-bold"), c_ink());
                        let (r, resp) = ui.allocate_exact_size(galley.size() + vec2(30.0, 14.0), Sense::hover());
                        ui.painter().rect_filled(r, CONTROL_RADIUS, c_bright());
                        ui.painter().rect_stroke(r, CONTROL_RADIUS, Stroke::new(1.0_f32, c_line()), StrokeKind::Inside);
                        ui.painter().galley(r.center() - galley.size() / 2.0, galley, c_ink());
                        resp.on_hover_text(format!("{} mensagens em 30 dias", chain.count));
                    }
                });
            });
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Rodar agora usa a API local do OpenBot. Pausar, editar, criar e ligar viram um pedido ao Sett, com confirmação.").size(11.5).color(c_muted()));
    }
}
