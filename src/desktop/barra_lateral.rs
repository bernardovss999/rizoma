//! Barra lateral do T3: projetos, threads, renomear, ações (`apps/web/src/components/Sidebar.tsx`).

use super::icones::{Icon, icon};
use super::t3::*;
use super::*;
use crate::t3::timeline::relative_time;
use eframe::egui::Key;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum RenameTarget {
    Thread(String),
    Project(String),
}

pub(super) struct Rename {
    pub(super) target: RenameTarget,
    pub(super) draft: String,
    pub(super) focus: bool,
}

impl Rename {
    fn start(target: RenameTarget, title: &str) -> Self {
        Self { target, draft: title.to_owned(), focus: true }
    }
}

fn sidebar_name(
    ui: &mut Ui,
    row: &egui::Response,
    rect: Rect,
    target: RenameTarget,
    title: &str,
    rename: &mut Option<Rename>,
    accepted: &mut Option<Rename>,
) -> bool {
    let field = row.id.with(("renomear", match &target {
        RenameTarget::Thread(id) | RenameTarget::Project(id) => id,
    }));
    if let Some(edit) = rename.as_mut().filter(|edit| edit.target == target) {
        let first_frame = std::mem::take(&mut edit.focus);
        if first_frame {
            ui.memory_mut(|memory| memory.request_focus(field));
        }
        let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        let response = ui.put(rect, egui::TextEdit::singleline(&mut edit.draft)
            .id(field).desired_width(rect.width()));
        if first_frame {
            let mut state = egui::TextEdit::load_state(ui.ctx(), field).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0), egui::text::CCursor::new(edit.draft.chars().count()),
            )));
            state.store(ui.ctx(), field);
        }
        if escape {
            *rename = None;
        } else if !first_frame && enter && (response.has_focus() || response.lost_focus()) {
            *accepted = rename.take();
        } else if !first_frame && !response.has_focus() {
            *rename = None;
        }
        return true;
    }
    if row.double_clicked() && row.interact_pointer_pos().is_some_and(|pos| rect.contains(pos)) {
        *rename = Some(Rename::start(target, title));
        ui.ctx().request_repaint();
        return true;
    }
    false
}

fn toggle_group(collapsed: &mut std::collections::HashSet<String>, project: &str) {
    if !collapsed.remove(project) {
        collapsed.insert(project.to_owned());
    }
}

impl Desktop {
    fn save_sidebar_name(&mut self, ctx: &egui::Context, edit: Rename) {
        let title = edit.draft.trim();
        if title.is_empty() {
            return;
        }
        match edit.target {
            RenameTarget::Thread(id) => {
                if let Some(thread) = self.threads.iter_mut().find(|thread| thread.id == id)
                    && thread.rename(title)
                {
                    self.save_threads();
                }
            }
            RenameTarget::Project(id) => {
                if self.t3.project_titles.get(&id).map(String::as_str)
                    .or_else(|| self.projects.iter().find(|project| project.id == id).map(|project| project.title.as_str()))
                    .unwrap_or(&id) == title
                {
                    return;
                }
                let title = title.to_owned();
                if let Some(local) = &self.local {
                    let path = local.data_path("projetos-nomes.json");
                    self.t3.project_title_busy = true;
                    self.cb.bg.spawn(ctx, move || {
                        // Se a leitura inicial falhou, preserva o arquivo e mostra o erro.
                        let mut stored = crate::projetos::load_titles(&path)?;
                        stored.insert(id, title);
                        crate::projetos::save_titles(&path, &stored)?;
                        Ok(stored)
                    }, Self::finish_project_titles);
                } else {
                    self.t3.project_titles.insert(id, title);
                    self.apply_project_titles();
                }
            }
        }
    }

    pub(super) fn t3_sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let width = ui.available_width();
        // Busca: abre a paleta de comandos.
        let (rect, response) = ui.allocate_exact_size(vec2(width, 40.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
        ui.painter().rect_filled(rect, 11, PAPER.gamma_multiply(0.05 + 0.05 * hover));
        ui.painter().rect_stroke(rect, 11, Stroke::new(1.0_f32, PALE.gamma_multiply(0.35)), StrokeKind::Inside);
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 21.0, rect.center().y), Vec2::splat(15.0)), Icon::Search, PALE);
        ui.painter().text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, "Buscar", FontId::proportional(15.0), SIDE_MUTED);
        let kbd = Rect::from_center_size(pos2(rect.right() - 34.0, rect.center().y), vec2(52.0, 24.0));
        ui.painter().rect_filled(kbd, 6, PAPER.gamma_multiply(0.10));
        ui.painter().text(kbd.center(), Align2::CENTER_CENTER, "Ctrl+K", font(11.5, "dm-bold"), PALE);
        if response.on_hover_text("Buscar threads, projetos e comandos").clicked() {
            self.t3.palette = Some(Palette { query: String::new(), index: 0, focus: true });
        }
        ui.add_space(12.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
        ui.painter().rect_filled(rect, 12, mix(MINT, MINT_LIGHT, hover));
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(15.0)), Icon::Plus, INK);
        ui.painter().text(pos2(rect.left() + 42.0, rect.center().y), Align2::LEFT_CENTER, "Nova thread", font(16.0, "dm-bold"), INK);
        if labeled(response, "Nova thread").on_hover_text("Ctrl+N").clicked() {
            self.new_thread();
        }
        ui.add_space(14.0);
        let footer = 104.0;
        let mut action = None;
        let mut delete = None;
        let mut accepted_name = None;
        // Fixar, desafixar, arquivar ou desarquivar uma thread (id, o que fazer): aplicado depois de desenhar a lista.
        let mut mark: Option<(String, &'static str)> = None;
        let now_ms = stamp_ms(&crate::local::now_stamp());
        let m = motion::get(ui.ctx());
        egui::ScrollArea::vertical()
            .id_salt("t3-threads")
            .max_height((ui.available_height() - footer).max(120.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width();
                if self.threads.is_empty() {
                    ui.add(egui::Label::new(RichText::new("Nenhuma thread ainda. Escreva um pedido ao lado para começar.").size(13.5).color(SIDE_MUTED)).wrap());
                }
                for (project, list) in crate::threads::by_project(&self.threads) {
                    let title = self.t3.project_titles.get(&project).cloned()
                        .or_else(|| self.projects.iter().find(|p| p.id == project).map(|p| p.title.clone()))
                        .unwrap_or_else(|| project.clone());
                    let closed = self.t3.collapsed.contains(&project);
                    let (rect, response) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect_filled(rect, 9, PAPER.gamma_multiply(0.06 * hover));
                    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), Vec2::splat(16.0)), Icon::Folder, PAPER);
                    let name_rect = Rect::from_min_max(
                        pos2(rect.left() + 32.0, rect.top() + 5.0),
                        pos2(rect.right() - 51.0, rect.bottom() - 5.0),
                    );
                    let target = RenameTarget::Project(project.clone());
                    let editing = !self.t3.project_title_busy && sidebar_name(
                        ui, &response, name_rect, target.clone(), &title,
                        &mut self.t3.rename, &mut accepted_name,
                    );
                    if !editing {
                        ui.painter().with_clip_rect(name_rect).text(
                            name_rect.left_center(), Align2::LEFT_CENTER, &title, font(15.0, "dm-bold"), PAPER,
                        );
                    }
                    let response = labeled(response, &title);
                    response.context_menu(|ui| {
                        if ui.add_enabled(!self.t3.project_title_busy, egui::Button::new("Renomear")).clicked() {
                            self.t3.rename = Some(Rename::start(target, &title));
                            ui.close();
                        }
                    });
                    let plus = Rect::from_center_size(pos2(rect.right() - 38.0, rect.center().y), Vec2::splat(22.0));
                    let plus_hit = ui.interact(plus, response.id.with("mais"), Sense::click());
                    if hover > 0.0 || plus_hit.hovered() {
                        icon(ui.painter(), plus.shrink(4.0), Icon::Plus, PALE.gamma_multiply(hover.max(if plus_hit.hovered() { 1.0 } else { 0.0 })));
                    }
                    icon(
                        ui.painter(),
                        Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(13.0)),
                        if closed { Icon::ChevronRight } else { Icon::ChevronDown },
                        PALE,
                    );
                    if plus_hit.on_hover_text("Nova thread neste projeto").clicked() {
                        action = Some(Action::Project(project.clone()));
                    } else if response.double_clicked() {
                        // Duplo clique renomeia: desfaz o recolher/expandir que o primeiro clique acabou de fazer.
                        let key = response.id.with("recolheu");
                        let now = ui.input(|i| i.time);
                        let before: Option<f64> = ui.data(|d| d.get_temp(key));
                        if before.is_some_and(|at| now - at < 0.6) {
                            toggle_group(&mut self.t3.collapsed, &project);
                        }
                        ui.data_mut(|d| d.remove::<f64>(key));
                    } else if response.clicked() && !editing {
                        toggle_group(&mut self.t3.collapsed, &project);
                        let now = ui.input(|i| i.time);
                        ui.data_mut(|d| d.insert_temp(response.id.with("recolheu"), now));
                    }
                    if closed {
                        continue;
                    }
                    for index in list {
                        let thread = &self.threads[index];
                        let selected = self.current.as_deref() == Some(thread.id.as_str());
                        let running = self.runs.contains_key(&thread.id);
                        let (rect, response) = ui.allocate_exact_size(vec2(width, 48.0), Sense::click());
                        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                        if selected || hover > 0.0 {
                            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 10, PAPER.gamma_multiply(if selected { 0.12 } else { 0.06 * hover }));
                        }
                        if self.t3.foco.marks(&thread.id) {
                            ui.painter().rect_stroke(rect.shrink2(vec2(0.0, 1.0)), 10, Stroke::new(1.5_f32, MINT), StrokeKind::Inside);
                        }
                        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 17.0, rect.top() + 17.0), Vec2::splat(15.0)), Icon::Chat, PALE);
                        let text_x = rect.left() + 34.0;
                        let max = rect.right() - text_x - 24.0;
                        let target = RenameTarget::Thread(thread.id.clone());
                        let name_rect = Rect::from_min_size(pos2(text_x, rect.top() + 4.0), vec2(max, 24.0));
                        let editing = sidebar_name(ui, &response, name_rect, target.clone(), &thread.title,
                            &mut self.t3.rename, &mut accepted_name);
                        if !editing {
                            let mut name = thread.title.clone();
                            while name.chars().count() > 4 && ui.painter().layout_no_wrap(name.clone(), FontId::proportional(14.0), PAPER).size().x > max {
                                name = format!("{}…", name.chars().take(name.chars().count().saturating_sub(3)).collect::<String>().trim_end());
                            }
                            ui.painter().text(pos2(text_x, rect.top() + 16.0), Align2::LEFT_CENTER, name, FontId::proportional(14.0), PAPER);
                        }
                        let rel = relative_time(now_ms, stamp_ms(&thread.updated));
                        let rel = if thread.pinned { format!("Fixada · {rel}") } else { rel };
                        let mut x = text_x;
                        let small = FontId::proportional(12.0);
                        let rel_rect = ui.painter().text(pos2(x, rect.top() + 34.0), Align2::LEFT_CENTER, &rel, small.clone(), SIDE_MUTED);
                        x = rel_rect.right();
                        if thread.adds + thread.dels > 0 {
                            let dot = ui.painter().text(pos2(x + 5.0, rect.top() + 34.0), Align2::LEFT_CENTER, "·", small.clone(), SIDE_MUTED);
                            let add = ui.painter().text(pos2(dot.right() + 5.0, rect.top() + 34.0), Align2::LEFT_CENTER, format!("+{}", thread.adds), FontId::monospace(11.5), ADD_SIDE);
                            ui.painter().text(pos2(add.right() + 6.0, rect.top() + 34.0), Align2::LEFT_CENTER, format!("−{}", thread.dels), FontId::monospace(11.5), DEL_SIDE);
                        } else {
                            let dot = ui.painter().text(pos2(x + 5.0, rect.top() + 34.0), Align2::LEFT_CENTER, "·", small.clone(), SIDE_MUTED);
                            ui.painter().text(pos2(dot.right() + 5.0, rect.top() + 34.0), Align2::LEFT_CENTER, thread.target.label(), small, SIDE_MUTED);
                        }
                        let dot = pos2(rect.right() - 12.0, rect.center().y);
                        if running {
                            let pulse = 0.5 + 0.5 * ((m.now * 5.0) as f32).sin();
                            ui.painter().circle_filled(dot, 4.0 + pulse * 1.5, AMBER);
                            ui.ctx().request_repaint_after(Duration::from_millis(60));
                        } else if thread.failed() {
                            ui.painter().circle_filled(dot, 4.0, Color32::from_rgb(255, 120, 100));
                        } else if !thread.messages.is_empty() {
                            ui.painter().circle_filled(dot, 4.0, MINT);
                        }
                        let response = labeled(response, &thread.title);
                        if !editing && response.clicked() {
                            action = Some(Action::OpenThread(thread.id.clone()));
                        }
                        let id = thread.id.clone();
                        let (pinned, busy) = (thread.pinned, running);
                        response.context_menu(|ui| {
                            if ui.button("Renomear").clicked() {
                                self.t3.rename = Some(Rename::start(target, &thread.title));
                                ui.close();
                            }
                            if ui.button(if pinned { "Desafixar" } else { "Fixar no topo do projeto" }).clicked() {
                                mark = Some((id.clone(), if pinned { "desafixar" } else { "fixar" }));
                                ui.close();
                            }
                            if ui.add_enabled(!busy, egui::Button::new("Arquivar")).on_disabled_hover_text("Espere o turno terminar para arquivar.").clicked() {
                                mark = Some((id.clone(), "arquivar"));
                                ui.close();
                            }
                            if ui.button("Apagar esta thread do Rizoma").clicked() {
                                delete = Some(id.clone());
                                ui.close();
                            }
                        });
                    }
                    ui.add_space(8.0);
                }
                let archived = crate::threads::archived_list(&self.threads);
                if !archived.is_empty() {
                    const KEY: &str = "__arquivadas_aberto__";
                    let open = self.t3.collapsed.contains(KEY);
                    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                    ui.painter().rect_filled(rect, 9, PAPER.gamma_multiply(0.06 * hover));
                    ui.painter().text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, format!("Arquivadas ({})", archived.len()), font(13.5, "dm-bold"), SIDE_MUTED);
                    icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(13.0)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, PALE);
                    if labeled(response, "Arquivadas").clicked() {
                        if open {
                            self.t3.collapsed.remove(KEY);
                        } else {
                            self.t3.collapsed.insert(KEY.to_owned());
                        }
                    }
                    if open {
                        for index in archived {
                            let thread = &self.threads[index];
                            let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
                            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
                            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), 9, PAPER.gamma_multiply(0.06 * hover));
                            let target = RenameTarget::Thread(thread.id.clone());
                            let name_rect = rect.shrink2(vec2(16.0, 3.0));
                            let editing = sidebar_name(ui, &response, name_rect, target.clone(), &thread.title,
                                &mut self.t3.rename, &mut accepted_name);
                            if !editing {
                                let mut name = thread.title.clone();
                                while name.chars().count() > 4 && ui.painter().layout_no_wrap(name.clone(), FontId::proportional(13.5), SIDE_MUTED).size().x > rect.width() - 28.0 {
                                    name = format!("{}…", name.chars().take(name.chars().count().saturating_sub(3)).collect::<String>().trim_end());
                                }
                                ui.painter().text(pos2(rect.left() + 16.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.5), SIDE_MUTED);
                            }
                            let response = labeled(response, &thread.title);
                            if !editing && response.clicked() {
                                action = Some(Action::OpenThread(thread.id.clone()));
                            }
                            let id = thread.id.clone();
                            response.context_menu(|ui| {
                                if ui.button("Renomear").clicked() {
                                    self.t3.rename = Some(Rename::start(target, &thread.title));
                                    ui.close();
                                }
                                if ui.button("Desarquivar").clicked() {
                                    mark = Some((id.clone(), "desarquivar"));
                                    ui.close();
                                }
                                if ui.button("Apagar esta thread do Rizoma").clicked() {
                                    delete = Some(id.clone());
                                    ui.close();
                                }
                            });
                        }
                    }
                    ui.add_space(8.0);
                }
            });
        // Rodapé: atalhos para as outras áreas e o estado ao vivo.
        let width = ui.available_width();
        let (line, _) = ui.allocate_exact_size(vec2(width, 9.0), Sense::hover());
        ui.painter().line_segment([pos2(line.left() + 4.0, line.center().y), pos2(line.right() - 4.0, line.center().y)], Stroke::new(1.0_f32, PALE.gamma_multiply(0.25)));
        for (which, label, overlay) in [(Icon::Gear, "Automações", super::agentico::Overlay::Automacao), (Icon::Bars, "Uso", super::agentico::Overlay::Uso)] {
            let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());
            let on = self.ag.overlay == Some(overlay);
            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), 0.12);
            ui.painter().rect_filled(rect, 9, if on { MINT.gamma_multiply(0.22) } else { PAPER.gamma_multiply(0.07 * hover) });
            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(16.0)), which, PAPER);
            ui.painter().text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(15.0), PAPER);
            if labeled(response, label).clicked() {
                self.open_overlay(ui.ctx(), overlay);
            }
        }
        let (rect, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
        let live = self.fontes.is_some();
        ui.painter().circle_filled(pos2(rect.left() + 16.0, rect.center().y), 3.5, if live { MINT } else { SIDE_MUTED });
        let text = match &self.fontes {
            Some(f) => format!("ao vivo · {} bots · {} rotinas ativas", f.bots.len(), f.routines.iter().filter(|r| r.active).count()),
            None => "lendo o ecossistema…".into(),
        };
        ui.painter().text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(11.5), SIDE_MUTED);
        if let Some(edit) = accepted_name {
            self.save_sidebar_name(ui.ctx(), edit);
        }
        if let Some((id, what)) = mark {
            self.mark_thread(&id, what);
        }
        if let Some(id) = delete {
            if let Some(run) = self.runs.remove(&id)
                && let Some(session) = &run.session
            {
                session.cancel();
            }
            self.threads.retain(|t| t.id != id);
            if self.current.as_deref() == Some(id.as_str()) {
                self.current = None;
            }
            self.save_threads();
        }
        if let Some(action) = action {
            self.run_action(ui.ctx(), action);
        }
    }
}
