//! A aba Bots e automações: rotinas, esteiras e modelos.

use super::*;
use crate::desktop::esteiras_view::{Confirm, Linker};
use crate::fontes::Routine;

impl Desktop {
    /// As duas seções da aba "Bots e automações": o que era "Automações" e o que era "Modelos".
    pub(in crate::desktop) fn bots_sections(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if chip(ui, "Rotinas e esteiras", self.page == Page::Auto).clicked() {
                self.page = Page::Auto;
            }
            if chip(ui, "Modelos e ferramentas", self.page == Page::Graph).clicked() {
                self.page = Page::Graph;
            }
        });
        ui.add_space(espaco::LINHA);
    }

    pub(in crate::desktop) fn automations(&mut self, ui: &mut Ui) {
        masthead_placa(ui, "Bots e", "automações", "Crie, rode e acompanhe.", gravuras::Placa::Maos);
        content(ui, |ui| {
            self.bots_sections(ui);
            // 1. O que está acontecendo: rodando agora e o que falhou, cada um leva à lista filtrada.
            self.automation_status_strip(ui);
            ui.add_space(espaco::M);
            // 2. As automações do Rizoma (criar, rodar, pausar, editar).
            self.agenda_area(ui);
            ui.add_space(espaco::XL);
            self.issues_section(ui);
            ui.add_space(espaco::XL);
            // 3. As rotinas dos bots, uma linha por rotina, com as ações na própria linha.
            self.bot_routines_list(ui);
            self.changes_panel(ui);
            // 4. O resto (números, mapa das esteiras, workflows) fica recolhido.
            ui.add_space(espaco::L);
            egui::CollapsingHeader::new(RichText::new("Esteiras, números e workflows").size(tipo::CORPO).color(c_muted())).id_salt("auto-detalhes").default_open(false).show(ui, |ui| {
                self.automation_details(ui);
            });
        });
    }

    /// Faixa do topo: quantas coisas rodam agora e quantas falharam, como botões que filtram a lista.
    fn automation_status_strip(&mut self, ui: &mut Ui) {
        let running_local = self.agenda.active.len();
        let (failing, active, total) = match &self.fontes {
            Some(f) => (
                f.routines.iter().filter(|r| routine_failed(r)).count(),
                f.routines.iter().filter(|r| r.active).count(),
                f.routines.len(),
            ),
            None => (0, 0, 0),
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let running = if running_local == 0 { "Nada rodando agora".to_owned() } else { format!("{running_local} rodando agora") };
            ui.label(RichText::new(running).size(tipo::CONTROLE).color(if running_local > 0 { c_destaque_texto() } else { c_muted() }));
            ui.label(RichText::new("·").color(c_muted()));
            ui.label(RichText::new(format!("{active} de {total} rotinas ativas")).size(tipo::CONTROLE).color(c_muted()));
            ui.label(RichText::new("·").color(c_muted()));
            let fail_text = match failing {
                0 => "nenhuma falha em 7 dias".to_owned(),
                1 => "1 com falha".to_owned(),
                n => format!("{n} com falha"),
            };
            if failing > 0 {
                if ui.add(egui::Label::new(RichText::new(fail_text).size(tipo::CONTROLE).color(c_perigo()).underline()).sense(Sense::click())).on_hover_text("Mostrar só as rotinas com falha").clicked() {
                    self.auto_filter = 3;
                }
            } else {
                ui.label(RichText::new(fail_text).size(tipo::CONTROLE).color(c_muted()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                live_badge(ui, self);
            });
        });
    }

    /// As rotinas dos bots do OpenBot numa lista densa: estado, nome, agenda, próxima, última e as ações.
    fn bot_routines_list(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(display("Rotinas dos bots", tipo::TITULO_SECAO, c_ink()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if secondary(ui, "Abrir o OpenBot").clicked() {
                    self.open_harness(&ui.ctx().clone(), "OpenBot");
                }
            });
        });
        let Some(fontes) = self.fontes.clone() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Lendo o OpenBot…").size(tipo::CONTROLE).color(c_muted()));
            });
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for (index, label) in ["Todas", "Ativas", "Pausadas", "Com falha"].into_iter().enumerate() {
                if chip(ui, label, self.auto_filter == index as u8).clicked() {
                    self.auto_filter = index as u8;
                }
            }
        });
        ui.add_space(4.0);
        let filter = self.auto_filter;
        let mut shown = 0;
        let line = |ui: &mut Ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
        };
        for bot in &fontes.bots {
            for routine in fontes.routines_of(&bot.id) {
                if !routine_matches(routine, filter) {
                    continue;
                }
                shown += 1;
                if shown == 1 {
                    line(ui);
                }
                self.bot_routine_row(ui, &fontes, bot, routine);
                line(ui);
            }
        }
        if shown == 0 {
            let empty = match filter {
                3 => "Nenhuma rotina falhou nos últimos 7 dias.",
                2 => "Nenhuma rotina pausada.",
                1 => "Nenhuma rotina ativa.",
                _ => "Os bots do OpenBot ainda não têm rotinas. Crie uma pelo OpenBot ou converse com um bot.",
            };
            ui.label(RichText::new(empty).size(tipo::CONTROLE).color(c_muted()));
        }
    }

    fn bot_routine_row(&mut self, ui: &mut Ui, fontes: &Fontes, bot: &BotInfo, routine: &Routine) {
        ui.horizontal(|ui| {
            ui.set_min_height(44.0);
            // Bolinha de estado: verde ativa, vazia pausada, coral com falha.
            let (dot, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            let color = if routine_failed(routine) { c_perigo() } else if routine.active { c_sucesso() } else { c_muted() };
            if routine.active {
                ui.painter().circle_filled(dot.center(), 4.5, color);
            } else {
                ui.painter().circle_stroke(dot.center(), 4.5, Stroke::new(1.5_f32, color));
            }
            let width = ui.available_width();
            let actions_w = 250.0;
            let side_w = 150.0;
            let name_w = (width - actions_w - side_w - 16.0).max(160.0);
            ui.allocate_ui_with_layout(vec2(name_w, 40.0), Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(name_w);
                ui.add(egui::Label::new(bold(&routine.name, tipo::CORPO, if routine.active { c_ink() } else { c_muted() })).truncate()).on_hover_text(&routine.instruction);
                ui.add(egui::Label::new(RichText::new(format!("{} · {}", bot.name, describe_schedule(&routine.schedule))).size(tipo::SECUNDARIO).color(c_muted())).truncate());
            });
            ui.allocate_ui_with_layout(vec2(side_w, 40.0), Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(side_w);
                let next = if !routine.active { "pausada".to_owned() } else if routine.next_run.is_empty() { "sem próxima".to_owned() } else { format!("próxima {}", routine.next_run) };
                ui.add(egui::Label::new(RichText::new(next).size(tipo::SECUNDARIO).color(c_ink())).truncate());
                let last = if routine.last_status.is_empty() { "nunca rodou".to_owned() } else { format!("última: {}", status_pt(&routine.last_status)) };
                let tone = match status_ok(&routine.last_status) {
                    Some(false) => c_perigo(),
                    _ => c_muted(),
                };
                let mut tip = format!("7 dias: {} ok, {} com falha", routine.ok7, routine.failed7);
                if !routine.last_at.is_empty() {
                    tip = format!("{} · {tip}", routine.last_at);
                }
                if !routine.last_error.is_empty() {
                    tip.push_str(&format!("\nErro: {}", routine.last_error));
                }
                if !routine.last_output.is_empty() {
                    tip.push_str(&format!("\nResultado: {}", routine.last_output));
                }
                ui.add(egui::Label::new(RichText::new(last).size(tipo::SECUNDARIO).color(tone)).truncate()).on_hover_text(tip);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (more_rect, more) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                if more.hovered() {
                    ui.painter().rect_filled(more_rect, CONTROL_RADIUS - 2, c_line().gamma_multiply(0.6));
                }
                super::icones::icon(ui.painter(), Rect::from_center_size(more_rect.center(), Vec2::splat(14.0)), Icon::More, c_ink());
                let more = more.on_hover_text("Mais ações");
                egui::Popup::menu(&more).align(egui::RectAlign::BOTTOM_END).gap(4.0).show(|ui| {
                    ui.set_min_width(180.0);
                    if ui.button("Ligar a outro bot").clicked() {
                        self.linker = Some(Linker { routine: routine.clone(), to: None, instruction: String::new() });
                        ui.close();
                    }
                    for link in fontes.flow_links.iter().filter(|l| l.routine_id == routine.id) {
                        if ui.button(format!("Desligar de {}", fontes.bot_label(&link.to))).clicked() {
                            self.confirm = Some(Confirm::Unlink(routine.clone(), link.clone()));
                            ui.close();
                        }
                    }
                    if ui.button(format!("Conversar com {}", bot.name)).clicked() {
                        self.talk_to(Target::Bot { id: bot.id.clone(), name: bot.name.clone() });
                        ui.close();
                    }
                });
                if small_btn(ui, "Editar").clicked() {
                    self.open_editor(fontes, routine);
                }
                if small_btn(ui, if routine.active { "Pausar" } else { "Retomar" }).clicked() {
                    self.confirm = Some(Confirm::Toggle(routine.clone()));
                }
                if small_btn(ui, "Rodar agora").clicked() {
                    self.confirm = Some(Confirm::Run(routine.clone()));
                }
            });
        });
    }

    /// O que não é ação direta: criar agente, números, mapa das esteiras, cadeias, workflows e rotinas de canal.
    fn automation_details(&mut self, ui: &mut Ui) {
        {
            if !self.t3.agent_draft && secondary(ui, "Novo agente do Rizoma").on_hover_text("Um agente do Rizoma com CLI, modelo e instruções próprios. Os bots do OpenBot continuam no OpenBot.").clicked() {
                self.t3.agent_draft = true;
                if self.t3.agent_cli.is_empty() {
                    self.t3.agent_cli = "Claude Code".into();
                }
            }
            if self.t3.agent_draft {
                self.agent_card(ui);
            }
            let Some(fontes) = self.fontes.clone() else {
                return;
            };
            let active = fontes.routines.iter().filter(|r| r.active).count();
            let ok7: u32 = fontes.routines.iter().map(|r| r.ok7).sum();
            let bad7: u32 = fontes.routines.iter().map(|r| r.failed7).sum();
            let mut next: Vec<_> = fontes.routines.iter().filter(|r| r.active && !r.next_run.is_empty()).collect();
            next.sort_by_key(|r| fontes::stamp_key(&r.next_run));
            let messages: u32 = fontes.chains.iter().map(|c| c.count).sum();
            ui.add_space(6.0);
            ui.columns(5, |cols| {
                stat(&mut cols[0], &fontes.bots.len().to_string(), "bots", "no OpenBot");
                stat(&mut cols[1], &format!("{active}/{}", fontes.routines.len()), "rotinas ativas", "as outras estão pausadas");
                stat(&mut cols[2], &format!("{ok7} · {bad7}"), "execuções em 7 dias", "concluídas · com falha");
                match next.first() {
                    Some(r) => stat(&mut cols[3], r.next_run.rsplit(' ').next().unwrap_or(""), "próxima execução", &format!("{} · {}", r.name, r.next_run.split(' ').next().unwrap_or(""))),
                    None => stat(&mut cols[3], "—", "próxima execução", "nenhuma rotina ativa"),
                }
                stat(&mut cols[4], &messages.to_string(), "mensagens entre bots", &format!("{} esteiras em 30 dias · {} webhooks", fontes.chains.len(), fontes.webhooks));
            });
            sub_title(ui, "Esteiras entre bots", "Quem entregou trabalho para quem nos últimos 30 dias. Clique num bot para ver as esteiras dele.");
            self.flow_section(ui, &fontes);
            ui.add_space(6.0);
            for chain in fontes.chains.iter().take(12) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(format!("{}{ARROW}{}", fontes.bot_label(&chain.from), fontes.bot_label(&chain.to)), tipo::CORPO, c_ink()));
                    tag(ui, &format!("{} mensagens", chain.count), PALE.gamma_multiply(0.7), DEEP);
                    ui.label(RichText::new(format!("última {}", chain.last_at)).size(tipo::SECUNDARIO).color(c_muted()));
                })
                .response
                .on_hover_text(&chain.sample);
            }
            sub_title(ui, "Cadeias de rotina", "Quando a rotina roda, o resultado passa de um bot para o outro sozinho.");
            if fontes.flow_links.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "Nenhuma cadeia configurada · {} destinos externos.",
                        fontes.destinations
                    ))
                    .size(tipo::CONTROLE)
                    .color(c_muted()),
                );
            }
            for link in &fontes.flow_links {
                let routine = fontes.routines.iter().find(|r| r.id == link.routine_id).map(|r| r.name.clone()).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(format!("{}{ARROW}{}", fontes.bot_label(&link.from), fontes.bot_label(&link.to)), tipo::CORPO, c_ink()));
                    if !routine.is_empty() {
                        tag(ui, &routine, PALE.gamma_multiply(0.7), DEEP);
                    }
                    ui.label(RichText::new(&link.instruction).size(tipo::SECUNDARIO).color(c_muted()));
                });
            }
            sub_title(ui, "Workflows", "Os fluxos visuais do OpenBot.");
            if fontes.workflows.is_empty() {
                gravuras::vazio(ui, gravuras::Placa::Maos, RichText::new("Nenhum workflow criado.").color(c_muted()));
            }
            for flow in &fontes.workflows {
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold(&flow.title, tipo::CORPO, c_ink()));
                        tag(ui, &format!("{} nós", flow.nodes), PALE.gamma_multiply(0.7), DEEP);
                        status_tag(ui, &flow.last_status);
                    });
                    let mut line = vec![describe_schedule(&flow.schedule), format!("{} execuções", flow.runs)];
                    if !flow.last_at.is_empty() {
                        line.push(format!("última {}", flow.last_at));
                    }
                    if !flow.next_run.is_empty() {
                        line.push(format!("próxima {}", flow.next_run));
                    }
                    ui.label(RichText::new(line.join(" · ")).size(tipo::CONTROLE).color(c_muted()));
                    let agents: Vec<&str> = flow.agents.iter().map(|a| fontes.bot_name(a)).collect();
                    ui.label(
                        RichText::new(if agents.is_empty() { "Sem bot ligado: só o gatilho.".to_owned() } else { format!("Bots: {}", agents.join(", ")) })
                            .size(tipo::SECUNDARIO)
                            .color(c_muted()),
                    );
                });
            }
            if !fontes.channel_routines.is_empty() {
                sub_title(ui, "Rotinas de canal", "Rodam num canal com vários bots.");
                for routine in &fontes.channel_routines {
                    ui.horizontal_wrapped(|ui| {
                        if routine.archived {
                            tag(ui, "canal arquivado", c_line().gamma_multiply(0.7), c_muted());
                        } else if routine.active {
                            tag(ui, "ativa", c_destaque().gamma_multiply(0.3), DEEP);
                        } else {
                            tag(ui, "pausada", c_line().gamma_multiply(0.7), c_muted());
                        }
                        ui.label(bold(&routine.name, tipo::CORPO, c_ink()));
                        ui.label(RichText::new(format!("{} · {}", routine.channel, describe_schedule(&routine.schedule))).size(tipo::SECUNDARIO).color(c_muted()));
                    });
                }
            }
        }
    }
}

/// Título pequeno dentro da área recolhida; a explicação vai no hover.
fn sub_title(ui: &mut Ui, title: &str, note: &str) {
    ui.add_space(12.0);
    ui.label(bold(title, tipo::CORPO, c_ink())).on_hover_text(note);
    ui.add_space(2.0);
}

/// A rotina falhou na última execução ou teve falha nos últimos 7 dias.
pub(in crate::desktop) fn routine_failed(routine: &Routine) -> bool {
    routine.failed7 > 0 || status_ok(&routine.last_status) == Some(false)
}

/// Filtro da lista de rotinas: 0 todas, 1 ativas, 2 pausadas, 3 com falha.
pub(in crate::desktop) fn routine_matches(routine: &Routine, filter: u8) -> bool {
    match filter {
        1 => routine.active,
        2 => !routine.active,
        3 => routine_failed(routine),
        _ => true,
    }
}

#[cfg(test)]
mod testes_automacoes {
    use super::*;

    // Bug original: a aba só listava conteúdo; o filtro "Com falha" e o resumo do topo não batiam.
    #[test]
    fn filtro_com_falha_pega_ultima_execucao_e_semana() {
        let ok = Routine { active: true, last_status: "completed".into(), ..Default::default() };
        let semana = Routine { active: true, failed7: 2, last_status: "completed".into(), ..Default::default() };
        let pausada = Routine { active: false, ..Default::default() };
        assert!(!routine_failed(&ok));
        assert!(routine_failed(&semana));
        assert!(routine_matches(&ok, 1) && !routine_matches(&ok, 2) && !routine_matches(&ok, 3));
        assert!(routine_matches(&semana, 3));
        assert!(routine_matches(&pausada, 2) && !routine_matches(&pausada, 1));
        assert!([&ok, &semana, &pausada].iter().all(|r| routine_matches(r, 0)));
    }
}