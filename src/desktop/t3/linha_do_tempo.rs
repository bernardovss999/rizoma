//! A linha do tempo da conversa (`chat/MessagesTimeline.tsx`): bolha do usuário, resposta do agente e grupos de trabalho.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/components/chat/MessagesTimeline.tsx).

use super::*;

impl Desktop {
    /// A conversa, como a timeline do t3code (`MessagesTimeline`): só as mensagens perto da área visível são
    /// desenhadas; as outras ocupam a altura medida da última vez. A thread não é mais copiada inteira a cada quadro:
    /// copia-se o cabeçalho dela e só as mensagens desenhadas.
    pub(in crate::desktop) fn t3_timeline(&mut self, ui: &mut Ui, index: usize) {
        let messages = std::mem::take(&mut self.threads[index].messages);
        let mut thread = self.threads[index].clone();
        self.threads[index].messages = messages;
        let count = self.threads[index].messages.len();
        // `mark_seen` só olha o id e quantas mensagens há: uma sonda sem conteúdo basta.
        thread.messages = vec![crate::threads::Message::default(); count];
        self.mark_seen(&thread);
        thread.messages.clear();
        let run_started = self.runs.get(&thread.id).map(|r| r.started);
        let now = motion::get(ui.ctx()).now;
        let mut drawn = 0;
        egui::ScrollArea::vertical()
            .id_salt(("t3-conversa", &thread.id))
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                self.note_glide(ui);
                let top = ui.max_rect().top();
                // Uma margem acima e abaixo da área visível: a rolagem não mostra buraco antes do quadro seguinte.
                let wanted = viewport.expand2(vec2(0.0, 600.0));
                let full = ui.available_width();
                let lane = (full - 40.0).min(LANE);
                ui.horizontal_top(|ui| {
                    ui.add_space(((full - lane) / 2.0).max(0.0));
                    ui.vertical(|ui| {
                        ui.set_width(lane);
                        ui.add_space(10.0);
                        self.group_tabs(ui, index);
                        if count == 0 {
                            ui.label(RichText::new("Envie uma mensagem para começar a conversa.").color(c_muted()));
                        }
                        for at in 0..count {
                            let key = format!("{}#{at}", thread.id);
                            let last = at + 1 == count;
                            let sig = timeline_sig(&self.threads[index].messages[at], lane);
                            let y = ui.cursor().top() - top;
                            let cached = self.t3.heights.get(&key).filter(|(s, _)| *s == sig).map(|(_, h)| *h);
                            if let Some(height) = cached
                                && at + 2 < count
                                && (y + height < wanted.top() || y > wanted.bottom())
                            {
                                ui.allocate_space(vec2(lane, height));
                                ui.add_space(14.0);
                                continue;
                            }
                            drawn += 1;
                            let message = self.threads[index].messages[at].clone();
                            let before = ui.cursor().top();
                            // Cada mensagem nova sobe e aparece (as que já estavam na tela não animam).
                            let t = self.appear(ui, &thread.id, &key);
                            ui.scope(|ui| {
                                ui.multiply_opacity(t);
                                ui.add_space(10.0 * (1.0 - t));
                                match message.role {
                                    Role::User => self.user_bubble(ui, &message, lane, if run_started.is_none() { Some(at) } else { None }),
                                    Role::Note => {
                                        // Aviso do sistema (ex.: "Conversa passada de X para Y"): quebra a linha dentro da coluna.
                                        ui.horizontal_top(|ui| {
                                            let (r, _) = ui.allocate_exact_size(vec2((lane * 0.12).min(56.0), 18.0), Sense::hover());
                                            ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, c_line()));
                                            ui.add(egui::Label::new(RichText::new(&message.text).italics().size(13.0).color(c_muted())).wrap());
                                        });
                                    }
                                    Role::Agent => self.agent_message(ui, &thread, at, &message, last, lane, if last { run_started.map(|s| (now - s).max(0.0)) } else { None }),
                                }
                            });
                            if t >= 1.0 {
                                self.t3.heights.insert(key, (sig, ui.cursor().top() - before));
                            }
                            ui.add_space(14.0);
                        }
                        ui.add_space(6.0);
                    });
                });
            });
        self.t3.drawn = drawn;
    }

    /// A mensagem de quem pede: bolha à direita, com no máximo 80% da coluna.
    /// `editable`: a posição do pedido quando dá para editar ("Editar daqui", como o t3code).
    pub(in crate::desktop) fn user_bubble(&mut self, ui: &mut Ui, message: &crate::threads::Message, lane: f32, editable: Option<usize>) {
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            Frame::new().fill(crate::tema::c_bubble()).corner_radius(CornerRadius { nw: 16, ne: 16, sw: 16, se: 6 }).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_max_width(lane * 0.8 - 28.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.add(egui::Label::new(RichText::new(&message.text).size(15.0).color(c_ink())).wrap().selectable(true));
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        ui.label(RichText::new(clock(&message.at)).size(11.5).color(crate::tema::c_link()));
                        if let Some(at) = editable
                            && labeled(ui.add(egui::Button::new(RichText::new("Editar").size(11.5).color(crate::tema::c_link())).frame(false)), "Editar este pedido").on_hover_text("Editar este pedido e refazer a conversa a partir dele").clicked()
                        {
                            self.start_edit(at);
                        }
                    });
                });
            });
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::desktop) fn agent_message(&mut self, ui: &mut Ui, thread: &Thread, at: usize, message: &crate::threads::Message, last: bool, lane: f32, running: Option<f64>) {
        let key = format!("{}#{at}", thread.id);
        let live = running.is_some() && message.ok.is_none();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (tile, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            ui.painter().circle_filled(tile.center(), 18.0, MINT);
            crate::desktop::icones::logo(ui.painter(), &self.logos, target_logo(&thread.target), tile.shrink(6.0), 1.0);
            ui.vertical(|ui| {
                ui.set_width(lane - 48.0);
                ui.horizontal(|ui| {
                    ui.label(bold(thread.target.label(), 15.5, c_ink()));
                    ui.label(RichText::new(clock(&message.at)).size(12.5).color(c_muted()));
                    if message.ok == Some(false) {
                        tag(ui, "com erro", CORAL.gamma_multiply(0.22), DEEP);
                    }
                    if !message.model.is_empty() {
                        tag(ui, &crate::t3::models::versioned_label(&message.model, ""), PALE.gamma_multiply(0.6), DEEP);
                    }
                    if message.reverted {
                        tag(ui, "desfeito", AMBER.gamma_multiply(0.25), DEEP);
                    }
                });
                self.thinking_ui(ui, &key, message, live);
                // Grupo de trabalho: recolhido depois de pronto, aberto enquanto trabalha.
                let steps = message.tools.len();
                if self.t3.rec.tools.shows_thinking_label(live) {
                    ui.label(RichText::new("Pensando…").size(13.5).color(c_muted()));
                }
                if self.t3.rec.tools.shows_group(steps, live, message.ok) {
                    let open = if live { !self.t3.closed_groups.contains(&key) } else { self.t3.open_groups.contains(&key) };
                    let label = if live {
                        let secs = running.unwrap_or(0.0) as u64;
                        if steps > 0 {
                            format!("Trabalhando há {} · {}", elapsed_label(secs), passos(steps))
                        } else {
                            format!("Trabalhando há {}", elapsed_label(secs))
                        }
                    } else if message.secs > 0.0 {
                        format!("Trabalhou por {} · {}", duration_label((message.secs * 1000.0) as u64), passos(steps))
                    } else {
                        format!("Trabalhou · {}", passos(steps))
                    };
                    let galley = ui.painter().layout_no_wrap(label, FontId::proportional(13.5), c_ink());
                    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 48.0, 32.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect_filled(rect, CONTROL_RADIUS, mix(c_card(), c_bright(), hover));
                    ui.painter().rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0_f32, mix(c_line(), TEAL, hover)), StrokeKind::Inside);
                    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(12.0)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, c_ink());
                    let shine = if live { 0.55 + 0.45 * ((ui.ctx().input(|i| i.time) * 3.0) as f32).sin().abs() } else { 1.0 };
                    ui.painter().galley(pos2(rect.left() + 32.0, rect.center().y - galley.size().y / 2.0), galley, c_ink().gamma_multiply(shine));
                    if response.clicked() {
                        let (set, other) = if live { (&mut self.t3.closed_groups, open) } else { (&mut self.t3.open_groups, !open) };
                        if other {
                            set.insert(key.clone());
                        } else {
                            set.remove(&key);
                        }
                    }
                    if open {
                        let skip = steps.saturating_sub(60);
                        for (i, tool) in message.tools.iter().enumerate().skip(skip) {
                            let (name, detail) = tool.split_once(" · ").unwrap_or((tool.as_str(), ""));
                            let active = live && i + 1 == steps;
                            let (kind, title) = step_title(name, detail, active);
                            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::hover());
                            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(14.0)), step_icon(kind), c_muted());
                            let mut title = title;
                            let max = rect.width() - 44.0;
                            while title.chars().count() > 8 && ui.painter().layout_no_wrap(title.clone(), FontId::proportional(13.5), c_muted()).size().x > max {
                                title = format!("{}…", title.chars().take(title.chars().count().saturating_sub(4)).collect::<String>().trim_end());
                            }
                            ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(13.5), if active { c_ink() } else { c_muted() });
                            if !detail.is_empty() {
                                response.on_hover_text(detail);
                            }
                        }
                    }
                    ui.add_space(4.0);
                }
                self.subagents_ui(ui, &key, message, live);
                self.todos_ui(ui, message);
                if message.text.is_empty() && live {
                    if steps == 0 && message.thinking.is_empty() {
                        ui.label(RichText::new("Esperando a primeira resposta…").size(14.0).color(c_muted()));
                    }
                } else {
                    let context = ui.ctx().clone();
                    let cwd = thread.cwd.clone();
                    let mut open_link = |href: &str| {
                        let Some(target) = crate::t3::markdown::resolve_link_target(href, &cwd) else { return };
                        let context = context.clone();
                        self.background(
                            &context,
                            move || super::inicio::open_markdown_target(target),
                            |desktop, result| {
                                if let Err(error) = result {
                                    desktop.notice(format!("Não consegui abrir o link: {error}"), true);
                                }
                            },
                        );
                    };
                    markdown(ui, &message.text, &mut open_link);
                }
                // Arquivos alterados, com +/− quando há diff.
                let (files, diff_total) = self.parsed_diff_total(&key, &message.diff);
                let mut paths: Vec<String> = files.iter().map(|f| f.path().to_owned()).collect();
                for file in &message.files {
                    let short = file.replace('\\', "/");
                    if !paths.iter().any(|p| short.ends_with(p.as_str()) || p.ends_with(short.as_str())) {
                        paths.push(short);
                    }
                }
                if !paths.is_empty() {
                    ui.add_space(6.0);
                    Frame::new().fill(c_card()).stroke(Stroke::new(1.0_f32, c_line())).corner_radius(CONTROL_RADIUS).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                            icon(ui.painter(), r, Icon::File, c_ink());
                            ui.label(bold(if paths.len() == 1 { "1 arquivo alterado".to_owned() } else { format!("{} arquivos alterados", paths.len()) }, 15.0, c_ink()));
                            let total = diff_total;
                            if !total.is_zero() {
                                stat_text(ui, total.additions, total.deletions, 12.5);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if !files.is_empty() && ghost_button(ui, Icon::Branch, "Abrir diff").clicked() {
                                    self.t3.diff_open = true;
                                    self.t3.diff.live = false;
                                }
                            });
                        });
                        for path in paths.iter().take(14) {
                            let stat = files.iter().find(|f| f.path() == path).map(|f| (f.additions, f.deletions));
                            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::click());
                            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.1);
                            ui.painter().rect_filled(rect, 7, c_ink().gamma_multiply(0.05 * hover));
                            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 12.0, rect.center().y), Vec2::splat(14.0)), Icon::File, c_muted());
                            ui.painter().text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, path, FontId::monospace(13.0), c_ink());
                            if let Some((adds, dels)) = stat {
                                let del = ui.painter().text(pos2(rect.right() - 6.0, rect.center().y), Align2::RIGHT_CENTER, format!("−{dels}"), FontId::monospace(12.5), crate::tema::c_del_fg());
                                ui.painter().text(pos2(del.left() - 8.0, rect.center().y), Align2::RIGHT_CENTER, format!("+{adds}"), FontId::monospace(12.5), crate::tema::c_add_fg());
                            }
                            if response.clicked() && stat.is_some() {
                                self.t3.diff_open = true;
                                self.t3.diff.live = false;
                                self.t3.diff.picked = Some(path.clone());
                            }
                        }
                        if paths.len() > 14 {
                            ui.label(RichText::new(format!("mais {} no diff completo", paths.len() - 14)).size(12.5).color(c_muted()));
                        }
                    });
                }
                if message.ok.is_some() {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if ghost_button(ui, Icon::Copy, "Copiar").clicked() {
                            ui.ctx().copy_text(message.text.clone());
                            self.notice("Resposta copiada.", false);
                        }
                        if ghost_button(ui, Icon::Branch, "Bifurcar").on_hover_text("Abre uma conversa nova com o histórico até esta mensagem; a original não muda.").clicked()
                            && let Some(index) = self.threads.iter().position(|t| t.id == thread.id)
                        {
                            self.fork_thread(index, at);
                        }
                        if ghost_button(ui, Icon::Copy, "Citar").on_hover_text("Cita esta resposta no compositor").clicked() {
                            self.composer = crate::t3::rascunho::quote_into(&self.composer, &message.text, 40);
                            self.t3.focus_composer = true;
                        }
                        if last && ghost_button(ui, Icon::Memory, "Guardar na memória").clicked() {
                            self.draft = Some(Draft {
                                memory: true,
                                memory_project: Some(thread.project.clone()),
                                title: format!("{} — {}", thread.title, thread.target.label()),
                                body: message.text.clone(),
                                source: format!("Rizoma / Início / thread {}", thread.id),
                            });
                        }
                        if let Some(index) = self.threads.iter().position(|t| t.id == thread.id) {
                            self.revert_button(ui, index, at);
                        }
                        if !message.usage.is_empty() {
                            ui.add_space(8.0);
                            ui.label(RichText::new(&message.usage).size(12.0).color(c_muted()));
                        }
                    });
                }
            });
        });
    }
}
