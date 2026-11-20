//! A conversa nova (rascunho) e o pulso de "trabalhando" (`chat/ChatView.tsx`, estado vazio e rascunhos).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/ChatView.tsx).

use super::*;

impl Desktop {
    /// Clique na faixa da direita da rolagem, ou o botão do meio, desce sozinho. A roda do mouse para.
    pub(in crate::desktop) fn note_glide(&mut self, ui: &mut Ui) {
        let clip = ui.clip_rect();
        let track = Rect::from_min_max(pos2(clip.right() - 16.0, clip.top()), clip.right_bottom());
        let (pos, primary, middle, wheel) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_clicked(),
                i.pointer.button_clicked(egui::PointerButton::Middle),
                i.raw_scroll_delta.y != 0.0,
            )
        });
        if wheel {
            self.t3.glide = false;
        }
        if let Some(pos) = pos {
            let on_track = primary && track.contains(pos);
            let on_middle = middle && clip.contains(pos);
            if on_track || on_middle {
                self.t3.glide = !self.t3.glide;
            }
        }
        if self.t3.glide {
            ui.scroll_with_delta(vec2(0.0, -18.0));
            ui.ctx().request_repaint();
        }
    }

    pub(in crate::desktop) fn agent_card(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.label(bold("Agente do Rizoma", 15.0, c_ink()));
            ui.label(RichText::new("Ele roda num CLI deste computador, com a instrução na frente de cada pedido. O bot do OpenBot continua no OpenBot.").size(12.5).color(c_muted()));
            ui.horizontal(|ui| {
                ui.label("Nome");
                ui.add(egui::TextEdit::singleline(&mut self.t3.agent_name).margin(Margin::symmetric(10, 7)).desired_width(220.0).hint_text("Revisor"));
            });
            let clis: Vec<String> = self.harnesses.iter().filter(|h| provider_of(&h.label).is_some()).map(|h| h.label.clone()).collect();
            ui.horizontal(|ui| {
                ui.label("CLI");
                egui::ComboBox::from_id_salt("agente-cli")
                    .selected_text(if self.t3.agent_cli.is_empty() { "Claude Code" } else { self.t3.agent_cli.as_str() })
                    .show_ui(ui, |ui| {
                        for cli in clis {
                            ui.selectable_value(&mut self.t3.agent_cli, cli.clone(), cli);
                        }
                    });
            });
            ui.add(egui::TextEdit::multiline(&mut self.t3.agent_text).desired_rows(3).desired_width(f32::INFINITY).hint_text("O que este agente deve fazer."));
            ui.horizontal(|ui| {
                if primary(ui, "Criar agente").clicked() {
                    self.create_agent();
                }
                if secondary(ui, "Cancelar").clicked() {
                    self.t3.agent_draft = false;
                }
            });
        });
    }

    pub(in crate::desktop) fn create_agent(&mut self) {
        let name = self.t3.agent_name.trim().to_owned();
        if name.is_empty() {
            self.notice("Dê um nome ao agente.", true);
            return;
        }
        let cli = if self.t3.agent_cli.is_empty() { "Claude Code".into() } else { self.t3.agent_cli.clone() };
        let id = format!("ag{}", crate::local::now_stamp().replace([' ', ':', '-'], ""));
        self.agents.push(crate::agentes::Agent {
            id: id.clone(),
            name: name.clone(),
            instructions: self.t3.agent_text.trim().to_owned(),
            cli: cli.clone(),
            model: self.t3.model.clone(),
            effort: self.t3.effort.clone(),
        });
        self.save_agents();
        self.target = Some(Target::Agent { id, name: name.clone(), cli });
        self.t3.agent_draft = false;
        self.t3.agent_name.clear();
        self.t3.agent_text.clear();
        self.page = Page::Home;
        self.notice(format!("“{name}” está pronto. A conversa usa o CLI dele."), false);
    }

    /// Thread nova: a chamada grande no centro, o compositor e o estado do ecossistema.
    pub(in crate::desktop) fn t3_draft(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        egui::ScrollArea::vertical().id_salt("t3-rascunho").auto_shrink([false, false]).show(ui, |ui| {
            self.note_glide(ui);
            let full = ui.available_width();
            let lane = (full - 40.0).min(LANE);
            ui.horizontal_top(|ui| {
                ui.add_space(((full - lane) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(lane);
                    ui.horizontal(|ui| self.sidebar_toggle(ui));
                    ui.add_space((height * 0.10).clamp(12.0, 90.0));
                    let m = motion::get(ui.ctx());
                    let shown = |delay: f64| if m.on { ease_out_cubic(progress(m.now, self.page_at + delay, 0.55)) } else { 1.0 };
                    // Chamada do t3code (`DraftHeroHeadline`): uma linha, peso normal, sem cor de destaque.
                    let (rect, _) = ui.allocate_exact_size(vec2(lane, 40.0), Sense::hover());
                    let t = shown(0.0);
                    ui.painter().text(pos2(rect.center().x, rect.center().y + 6.0 * (1.0 - t)), Align2::CENTER_CENTER, "Em que vamos trabalhar?", font(26.0, "dm"), c_ink().gamma_multiply(t));
                    let project = self.projects.iter().find(|p| p.id == self.project).map(|p| p.title.clone()).unwrap_or_else(|| self.project.clone());
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(project.clone()).size(13.0).color(c_muted()));
                    });
                    ui.add_space(14.0);
                    self.t3_composer(ui, None);
                    ui.add_space(8.0);
                    self.welcome_card(ui);
                    // Faixa de contexto: projeto e pasta da thread nova.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let pill = dropdown_pill(ui, &self.logos, None, Some(Icon::Memory), &project, true);
                        Popup::menu(&pill).align(RectAlign::BOTTOM_START).gap(6.0).show(|ui| {
                            ui.set_min_width(260.0);
                            ui.label(bold("Projeto do AI Memory", 12.0, c_muted()));
                            ui.label(RichText::new("Uma pasta do computador muda o lugar de trabalho. O projeto do AI Memory continua o selecionado.").size(12.0).color(c_muted()));
                            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                for entry in self.projects.clone() {
                                    if ui.selectable_label(self.project == entry.id, &entry.title).clicked() {
                                        self.project = entry.id;
                                        self.apply_project_defaults();
                                        ui.close();
                                    }
                                }
                            });
                            if ui.button("Configurar este projeto…").on_hover_text("Instruções fixas, verificação, destino, modelo, conta, MCP, pasta e prévia do site").clicked() {
                                let id = self.project.clone();
                                self.open_project_settings(ui.ctx(), &id);
                                ui.close();
                            }
                            if let Some(fontes) = &self.fontes {
                                for option in fontes.cwds.clone() {
                                    let name = std::path::Path::new(&option).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(option.clone());
                                    if ui.selectable_label(false, format!("Computador · {name}")).on_hover_text(&option).clicked() {
                                        self.cwd = option;
                                        ui.close();
                                    }
                                }
                            }
                            if ui.selectable_label(self.sem_projeto_ativo(), "Sem projeto (pasta própria)").on_hover_text("Cada thread sem projeto trabalha numa pasta nova, sem git. Ctrl+Alt+N").clicked() {
                                self.escolher_sem_projeto();
                                ui.close();
                            }
                            if ui.button("Escolher pasta do computador").clicked() {
                                self.pick_in_background(ui.ctx(), super::segundo_plano::Dialog::Folder, |d, path| d.cwd = path);
                                ui.close();
                            }
                        });
                        if matches!(self.target, Some(Target::Cli { .. } | Target::Agent { .. })) {
                            let name = if self.sem_projeto_ativo() { "Sem projeto".to_owned() } else { std::path::Path::new(&self.cwd).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.cwd.clone()) };
                            let pill = dropdown_pill(ui, &self.logos, None, Some(Icon::Folder), &name, true);
                            Popup::menu(&pill).align(RectAlign::BOTTOM_START).gap(6.0).show(|ui| {
                                ui.set_min_width(420.0);
                                ui.label(bold("Pasta onde o agente trabalha", 12.0, c_muted()));
                                let mut options: Vec<String> = Vec::new();
                                if let Some(local) = &self.local {
                                    options.push(local.vault().display().to_string());
                                }
                                if let Some(fontes) = &self.fontes {
                                    options.extend(fontes.cwds.iter().cloned());
                                }
                                options.dedup();
                                for option in options {
                                    if ui.selectable_label(self.cwd == option, &option).clicked() {
                                        self.cwd = option;
                                        ui.close();
                                    }
                                }
                                if ui.button("Escolher no computador").clicked() {
                                    self.pick_in_background(ui.ctx(), super::segundo_plano::Dialog::Folder, |d, path| d.cwd = path);
                                    ui.close();
                                }
                            });
                            if let Some(branch) = self.t3.git.get(&self.cwd).cloned().flatten().and_then(|g| g.branch) {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                icon(ui.painter(), r, Icon::Branch, c_muted());
                                ui.label(RichText::new(branch).size(13.0).color(c_muted()));
                            }
                        }
                    });
                    ui.add_space(26.0);
                    self.t3_pulse(ui);
                    ui.add_space(20.0);
                });
            });
        });
    }

    /// Agora no ecossistema: assinaturas, próximas rotinas e esteiras recentes.
    pub(in crate::desktop) fn t3_pulse(&mut self, ui: &mut Ui) {
        let Some(fontes) = self.fontes.clone() else {
            return;
        };
        ui.columns(3, |columns| {
            card_equal(&mut columns[0], "pulso-inicio", |ui| {
                ui.label(bold("Assinaturas", 15.0, c_ink()));
                if let Some(claude) = &fontes.subs.claude {
                    ui.label(RichText::new(format!("Claude Code · {}", fontes::claude_plan(claude))).size(13.0));
                    if let Some(week) = &claude.week {
                        usage_bar(ui, week.pct, ui.available_width());
                        ui.label(RichText::new(crate::t3::limits::used_in(week.pct, "semana")).size(11.5).color(c_muted()));
                    }
                }
                if let Some(desktop) = &fontes.subs.desktop {
                    ui.label(RichText::new("Claude Desktop").size(13.0));
                    if let Some(five) = &desktop.five {
                        ui.label(RichText::new(format!("{} · {}", crate::t3::limits::used_in(five.pct, "5 h"), crate::t3::limits::used_in(desktop.week.as_ref().map(|w| w.pct).unwrap_or(0.0), "semana"))).size(11.5).color(c_muted()));
                    }
                }
                if let Some(codex) = &fontes.subs.codex {
                    ui.label(RichText::new(format!("ChatGPT · {}", plan_name(&codex.plan))).size(13.0));
                    if let Some(window) = &codex.primary {
                        usage_bar(ui, window.pct, ui.available_width());
                        ui.label(RichText::new(crate::t3::limits::used_in(window.pct, &fontes::window_name(window, "uso"))).size(11.5).color(c_muted()));
                    }
                }
                if small_btn(ui, "Abrir Uso").clicked() {
                    self.open_overlay(ui.ctx(), super::agentico::Overlay::Uso);
                }
            });
            card_equal(&mut columns[1], "pulso-inicio", |ui| {
                ui.label(bold("Próximas rotinas", 15.0, c_ink()));
                let mut next: Vec<_> = fontes.routines.iter().filter(|r| r.active && !r.next_run.is_empty()).collect();
                next.sort_by_key(|r| fontes::stamp_key(&r.next_run));
                if next.is_empty() {
                    ui.label(RichText::new("Nenhuma rotina ativa com horário.").size(13.0).color(c_muted()));
                }
                for routine in next.into_iter().take(3) {
                    ui.add(egui::Label::new(RichText::new(&routine.name).size(13.0)).truncate());
                    ui.label(RichText::new(format!("{} · {}", fontes.bot_name(&routine.agent_id), routine.next_run)).size(11.5).color(c_muted()));
                }
                if small_btn(ui, "Abrir Automações").clicked() {
                    self.open_overlay(ui.ctx(), super::agentico::Overlay::Automacao);
                }
            });
            card_equal(&mut columns[2], "pulso-inicio", |ui| {
                ui.label(bold("Esteiras · 30 dias", 15.0, c_ink()));
                if fontes.chains.is_empty() {
                    ui.label(RichText::new("Nenhuma mensagem entre bots.").size(13.0).color(c_muted()));
                }
                for chain in fontes.chains.iter().take(4) {
                    ui.label(RichText::new(format!("{}{ARROW}{}", fontes.bot_label(&chain.from), fontes.bot_label(&chain.to))).size(13.0));
                    ui.label(RichText::new(format!("{} mensagens", chain.count)).size(11.5).color(c_muted()));
                }
            });
        });
    }
}
