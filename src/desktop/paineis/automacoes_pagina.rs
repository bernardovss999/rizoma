//! A aba Bots e automações: rotinas, esteiras e modelos.

use super::*;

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
        ui.add_space(6.0);
    }

    pub(in crate::desktop) fn automations(&mut self, ui: &mut Ui) {
        masthead(ui, "Bots e", "automações", "Rotinas, execuções e entregas entre os bots da Sett, lidas ao vivo do OpenBot.", 3);
        content(ui, |ui| {
            self.bots_sections(ui);
            // opus-auto (rodada 4): as automações locais do Rizoma no topo da aba.
            card(ui, |ui| self.agenda_area(ui));
            ui.horizontal_wrapped(|ui| {
                live_badge(ui, self);
                if secondary(ui, "Abrir o OpenBot").clicked() {
                    self.open_harness(&ui.ctx().clone(), "OpenBot");
                }
            });
            card(ui, |ui| {
                ui.label(bold("Criar aqui", 16.0, c_ink()));
                ui.label(
                    RichText::new("Aqui a gente cria agentes do Rizoma, rotinas e esteiras. Os bots do OpenBot continuam lá e são operados daqui: modelo, esforço, chat novo, rotina e ligação. Nada é copiado para fora do OpenBot.")
                        .size(13.0)
                        .color(c_muted()),
                );
                if !self.t3.agent_draft && ui.button("Novo agente do Rizoma").clicked() {
                    self.t3.agent_draft = true;
                    if self.t3.agent_cli.is_empty() {
                        self.t3.agent_cli = "Claude Code".into();
                    }
                }
                if self.t3.agent_draft {
                    self.agent_card(ui);
                }
            });
            self.changes_panel(ui);
            let Some(fontes) = self.fontes.clone() else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Lendo o OpenBot…");
                });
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
            section_title(ui, "Esteiras entre bots", "Quem entregou trabalho para quem nos últimos 30 dias. Clique num bot para ver só as esteiras dele e configurar: modelo, esforço, rotinas e ligações.");
            self.flow_section(ui, &fontes);
            ui.add_space(6.0);
            for chain in fontes.chains.iter().take(12) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(format!("{}{ARROW}{}", fontes.bot_label(&chain.from), fontes.bot_label(&chain.to)), 14.0, c_ink()));
                    tag(ui, &format!("{} mensagens", chain.count), PALE.gamma_multiply(0.7), DEEP);
                    ui.label(RichText::new(format!("última {}", chain.last_at)).size(12.5).color(c_muted()));
                })
                .response
                .on_hover_text(&chain.sample);
            }
            section_title(ui, "Cadeias de rotina configuradas", "Quando a rotina roda, o resultado passa de um bot para o outro sozinho.");
            if fontes.flow_links.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "Nenhuma cadeia configurada no OpenBot e {} destinos externos de resultado. As esteiras acima são delegações feitas por mensagem.",
                        fontes.destinations
                    ))
                    .size(13.0)
                    .color(c_muted()),
                );
            }
            for link in &fontes.flow_links {
                let routine = fontes.routines.iter().find(|r| r.id == link.routine_id).map(|r| r.name.clone()).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.label(bold(format!("{}{ARROW}{}", fontes.bot_label(&link.from), fontes.bot_label(&link.to)), 14.0, c_ink()));
                    if !routine.is_empty() {
                        tag(ui, &routine, PALE.gamma_multiply(0.7), DEEP);
                    }
                    ui.label(RichText::new(&link.instruction).size(12.5).color(c_muted()));
                });
            }
            section_title(ui, "Rotinas por bot", "Agenda, próxima execução, último resultado e saldo de 7 dias. Editar, pausar, retomar e ligar a outro bot passam pelo Sett, que aplica com as ferramentas oficiais do OpenBot; Rodar agora usa a API local. Tudo pede confirmação.");
            ui.horizontal_wrapped(|ui| {
                for (index, label) in ["Todas", "Ativas", "Pausadas", "Com falha"].into_iter().enumerate() {
                    if chip(ui, label, self.auto_filter == index as u8).clicked() {
                        self.auto_filter = index as u8;
                    }
                }
            });
            let filter = self.auto_filter;
            for bot in &fontes.bots {
                let routines: Vec<_> = fontes
                    .routines_of(&bot.id)
                    .into_iter()
                    .filter(|r| match filter {
                        1 => r.active,
                        2 => !r.active,
                        3 => r.failed7 > 0 || status_ok(&r.last_status) == Some(false),
                        _ => true,
                    })
                    .collect();
                if routines.is_empty() {
                    continue;
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let (tile, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    crate::ecosystem::draw_logo(ui.painter(), &self.logos, crate::ecosystem::vendor(&bot.model).1, tile, 1.0);
                    ui.label(bold(&bot.name, 17.0, c_ink()));
                    ui.label(RichText::new(format!("{} · {} rotinas", crate::ecosystem::pretty(&bot.model), routines.len())).size(13.0).color(c_muted()));
                    if small_btn(ui, "Conversar").clicked() {
                        self.talk_to(Target::Bot { id: bot.id.clone(), name: bot.name.clone() });
                    }
                });
                for routine in routines {
                    card(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if routine.active {
                                tag(ui, "ativa", TEAL.gamma_multiply(0.3), DEEP);
                            } else {
                                tag(ui, "pausada", c_line().gamma_multiply(0.7), c_muted());
                            }
                            ui.label(bold(&routine.name, 15.0, c_ink()));
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(describe_schedule(&routine.schedule)).size(13.0));
                            if !routine.next_run.is_empty() {
                                ui.label(RichText::new(format!("· próxima {}", routine.next_run)).size(13.0).color(c_muted()));
                            }
                            ui.label(RichText::new("· última:").size(13.0).color(c_muted()));
                            status_tag(ui, &routine.last_status);
                            if !routine.last_at.is_empty() {
                                ui.label(RichText::new(&routine.last_at).size(12.5).color(c_muted()));
                            }
                            ui.label(RichText::new(format!("· 7 dias: {} ok, {} com falha", routine.ok7, routine.failed7)).size(12.5).color(c_muted()));
                        });
                        if !routine.last_error.is_empty() {
                            ui.label(RichText::new(format!("Erro: {}", routine.last_error)).size(12.5).color(CORAL));
                        }
                        if !routine.last_output.is_empty() {
                            ui.add(egui::Label::new(RichText::new(format!("Último resultado: {}", routine.last_output)).size(12.5).color(c_muted())).truncate())
                                .on_hover_text(&routine.last_output);
                        }
                        ui.add(egui::Label::new(RichText::new(&routine.instruction).size(12.0).color(c_muted())).truncate()).on_hover_text(&routine.instruction);
                        self.routine_actions(ui, &fontes, routine);
                    });
                    ui.add_space(3.0);
                }
            }
            section_title(ui, "Workflows", "Os fluxos visuais do OpenBot, com o gatilho e a última execução.");
            if fontes.workflows.is_empty() {
                ui.label(RichText::new("Nenhum workflow criado.").color(c_muted()));
            }
            for flow in &fontes.workflows {
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(bold(&flow.title, 15.0, c_ink()));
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
                    ui.label(RichText::new(line.join(" · ")).size(13.0).color(c_muted()));
                    let agents: Vec<&str> = flow.agents.iter().map(|a| fontes.bot_name(a)).collect();
                    ui.label(
                        RichText::new(if agents.is_empty() { "Sem bot ligado: só o gatilho.".to_owned() } else { format!("Bots: {}", agents.join(", ")) })
                            .size(12.5)
                            .color(c_muted()),
                    );
                });
            }
            if !fontes.channel_routines.is_empty() {
                section_title(ui, "Rotinas de canal", "Rotinas que rodam num canal com vários bots.");
                for routine in &fontes.channel_routines {
                    ui.horizontal_wrapped(|ui| {
                        if routine.archived {
                            tag(ui, "canal arquivado", c_line().gamma_multiply(0.7), c_muted());
                        } else if routine.active {
                            tag(ui, "ativa", TEAL.gamma_multiply(0.3), DEEP);
                        } else {
                            tag(ui, "pausada", c_line().gamma_multiply(0.7), c_muted());
                        }
                        ui.label(bold(&routine.name, 14.0, c_ink()));
                        ui.label(RichText::new(format!("{} · {}", routine.channel, describe_schedule(&routine.schedule))).size(12.5).color(c_muted()));
                    });
                }
            }
        });
    }
}
