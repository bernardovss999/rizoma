//! Barra lateral › marcar (fixar, arquivar, concluir, adiar, lida), desfazer, renomear e o cabeçalho das threads.

use super::*;

impl Desktop {
    /// Fixar, arquivar, concluir, adiar e marcar como lida: uma ou várias threads, com o aviso de desfazer.
    pub(in crate::desktop) fn apply_mark(&mut self, ctx: &egui::Context, ids: &[String], what: &str) {
        use crate::t3::navegacao::{ClosedView, UndoKind, UndoNotice};
        let now = ctx.input(|i| i.time);
        let mut done: Vec<String> = Vec::new();
        for id in ids {
            let running = self.runs.contains_key(id);
            let Some(thread) = self.threads.iter_mut().find(|t| t.id == *id) else { continue };
            match what {
                "lida" => {
                    thread.marked_unread = false;
                    self.t3.side.seen.insert(id.clone(), logica::stamp_to_ms(&thread.updated));
                }
                "naolida" => thread.marked_unread = true,
                "concluir" => {
                    thread.settled = true;
                    done.push(id.clone());
                }
                "reabrir" => thread.settled = false,
                "acordar" => thread.snoozed_until = 0,
                "retitular" => {
                    if let Some(title) = logica::regenerated_title(thread) {
                        thread.title = title;
                        thread.titled = true;
                    }
                }
                "arquivar" if running => continue,
                _ => {
                    self.mark_thread(id, what);
                    if what == "arquivar" {
                        self.t3.side.closed.remember(ClosedView::Thread(id.clone()));
                        done.push(id.clone());
                    }
                    continue;
                }
            }
        }
        if !done.is_empty() {
            let kind = if what == "arquivar" { UndoKind::Archived } else { UndoKind::Settled };
            self.t3.side.undo = Some(UndoNotice::new(kind, done, now));
        }
        self.t3.side.sel.remove(&[]);
        self.save_threads();
    }

    pub(in crate::desktop) fn undo_last(&mut self, ctx: &egui::Context) {
        use crate::t3::navegacao::UndoKind;
        let Some(notice) = self.t3.side.undo.take() else { return };
        for id in &notice.ids {
            match notice.kind {
                UndoKind::Archived => self.mark_thread(id, "desarquivar"),
                UndoKind::Settled => {
                    if let Some(thread) = self.threads.iter_mut().find(|t| t.id == *id) {
                        thread.settled = false;
                    }
                }
                UndoKind::Snoozed => {
                    if let Some(thread) = self.threads.iter_mut().find(|t| t.id == *id) {
                        thread.snoozed_until = 0;
                    }
                }
            }
        }
        self.notice(super::super::desfazer_aviso::desfeito(&notice), false); // ENCAIXE paridade-c: "Desfeito: …" (showThreadUndoNotice)
        self.save_threads();
        ctx.request_repaint();
    }

    /// A confirmação de "Apagar" (uma ou várias threads).
    pub(super) fn undo_and_confirm(&mut self, ctx: &egui::Context) {
        let Some(ids) = self.t3.side.confirm.clone() else { return };
        let title = ids.first().and_then(|id| self.threads.iter().find(|t| t.id == *id)).map(|t| t.title.clone()).unwrap_or_default();
        let mut decision: Option<bool> = None;
        egui::Window::new("Apagar thread").title_bar(false).collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.set_max_width(320.0);
                ui.add(egui::Label::new(RichText::new(crate::t3::navegacao::delete_confirmation(ids.len(), &title)).size(tipo::CORPO)).wrap());
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Apagar").clicked() {
                        decision = Some(true);
                    }
                    if ui.button("Cancelar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        decision = Some(false);
                    }
                });
            });
        match decision {
            Some(true) => {
                for id in &ids {
                    if let Some(run) = self.runs.remove(id)
                        && let Some(session) = &run.session
                    {
                        session.cancel();
                    }
                    self.compositor_limpar_fila(id);
                    self.automacoes_apagar_da_conversa(id);
                }
                let order = logica::visible_order(&self.threads, self.t3.side.sort);
                let next = self.current.as_deref().and_then(|now| logica::fallback_after_delete(&order, &ids, now));
                self.threads.retain(|t| !ids.contains(&t.id));
                if self.current.as_ref().is_some_and(|id| ids.contains(id)) {
                    match next {
                        Some(id) => self.open_thread(&id),
                        None => self.current = None,
                    }
                }
                self.t3.side.sel.remove(&ids);
                self.t3.side.confirm = None;
                self.save_threads();
            }
            Some(false) => self.t3.side.confirm = None,
            None => {}
        }
    }

    pub(super) fn save_sidebar_name(&mut self, ctx: &egui::Context, edit: Rename) {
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

    /// Linha "Threads" com a ordenação e o filtro, como o cabeçalho de threads da barra lateral do t3code.
    pub(super) fn threads_header(&mut self, ui: &mut Ui, width: f32) {
        // Cabeçalho de seção do t3code (`CollapsibleSectionHeader`): 28 px, rótulo pequeno em negrito cinza e os botões
        // de ícone de 24 px à direita.
        let (rect, _) = ui.allocate_exact_size(vec2(width, altura::CONTROLE), Sense::hover());
        ui.painter().text(pos2(rect.left() + RECUO, rect.center().y), Align2::LEFT_CENTER, "Threads", font(tipo::SECUNDARIO, "dm-bold"), SIDE_MUTED);
        let size = Vec2::splat(altura::PEQUENO);
        let filter_rect = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), size);
        let sort_rect = Rect::from_center_size(pos2(rect.right() - 42.0, rect.center().y), size);
        let filter_hit = ui.interact(filter_rect, ui.id().with("filtrar"), Sense::click());
        let sort_hit = ui.interact(sort_rect, ui.id().with("ordenar"), Sense::click());
        let open = self.t3.side.filter.is_some();
        for (hit, rect, which, on) in [(&filter_hit, filter_rect, Icon::Search, open), (&sort_hit, sort_rect, Icon::Sort, false)] {
            let hover = motion::toggle(ui.ctx(), hit.id.with("h"), hit.hovered(), estado::TRANSICAO);
            ui.painter().rect_filled(rect, raio::LINHA, PAPER.gamma_multiply(0.08 * hover + if on { 0.1 } else { 0.0 }));
            icon(ui.painter(), rect.shrink(5.0), which, if hit.hovered() || on { PAPER } else { PALE });
        }
        if labeled(filter_hit.clone(), "Filtrar threads").on_hover_text("Filtrar threads").clicked() {
            if open {
                self.t3.side.filter = None;
            } else {
                self.t3.side.filter = Some(String::new());
                self.t3.side.focus_filter = true;
            }
        }
        let sort_hit = labeled(sort_hit, "Ordenar threads").on_hover_text("Ordenar threads");
        egui::Popup::menu(&sort_hit).show(|ui| {
            for option in Sort::ALL {
                if ui.selectable_label(self.t3.side.sort == option, option.label()).clicked() {
                    self.t3.side.sort = option;
                    ui.close();
                }
            }
            // `SavedViewsMenu.tsx`: visões salvas (ordenação, projeto e busca).
            ui.separator();
            ui.label(RichText::new("Visões salvas").size(tipo::SECUNDARIO).color(c_muted()));
            let mut apply: Option<crate::t3::navegacao::SavedView> = None;
            let mut remove: Option<String> = None;
            for view in self.t3.side.prefs.views.clone() {
                ui.horizontal(|ui| {
                    if ui.button(&view.name).clicked() {
                        apply = Some(view.clone());
                    }
                    if ui.small_button("×").on_hover_text("Apagar a visão").clicked() {
                        remove = Some(view.name.clone());
                    }
                });
            }
            if ui.button("Salvar a visão atual").clicked() {
                let sort_index = Sort::ALL.iter().position(|s| *s == self.t3.side.sort).unwrap_or(0);
                let query = self.t3.side.filter.clone().unwrap_or_default();
                let name = crate::t3::navegacao::view_name(Sort::ALL[sort_index].label(), &self.t3.side.prefs.scope, &query);
                self.t3.side.prefs.save_view(crate::t3::navegacao::SavedView { name, sort: sort_index, scope: self.t3.side.prefs.scope.clone(), query });
                self.save_nav_prefs();
                ui.close();
            }
            if let Some(name) = remove {
                self.t3.side.prefs.delete_view(&name);
                self.save_nav_prefs();
            }
            if let Some(view) = apply {
                self.t3.side.sort = Sort::ALL.get(view.sort).copied().unwrap_or_default();
                self.t3.side.prefs.scope = view.scope;
                self.t3.side.filter = if view.query.is_empty() { None } else { Some(view.query) };
                self.save_nav_prefs();
                ui.close();
            }
            // `filterSidebarProjectScopeItems`: limitar a lista a um projeto.
            ui.separator();
            ui.label(RichText::new("Projeto").size(tipo::SECUNDARIO).color(c_muted()));
            let mut scope: Option<String> = None;
            // T3 #33057: o seletor de projetos também adiciona um (abre a paleta em "Adicionar projeto").
            if ui.button("Adicionar projeto").clicked() {
                let index = super::super::barra_logica::indice_adicionar_projeto(&self.palette_items(""));
                self.t3.palette = Some(Palette { query: String::new(), index, focus: true });
                ui.close();
            }
            if ui.selectable_label(self.t3.side.prefs.scope.is_empty(), "Todos os projetos").clicked() {
                scope = Some(String::new());
            }
            let mut ids: Vec<String> = Vec::new();
            for thread in self.threads.iter().filter(|t| !t.archived && !t.project.is_empty()) {
                // O vazio é o próprio "Todos os projetos" do filtro.
                if !ids.contains(&thread.project) {
                    ids.push(thread.project.clone());
                }
            }
            for id in ids {
                let name = self.t3.project_titles.get(&id).cloned().or_else(|| self.projects.iter().find(|p| p.id == id).map(|p| p.title.clone())).unwrap_or_else(|| id.clone());
                if ui.selectable_label(self.t3.side.prefs.scope == id, name).clicked() {
                    scope = Some(id);
                }
            }
            if let Some(scope) = scope {
                self.t3.side.prefs.scope = scope;
                self.save_nav_prefs();
                ui.close();
            }
        });
        let focus = std::mem::take(&mut self.t3.side.focus_filter);
        let mut close = false;
        if let Some(query) = &mut self.t3.side.filter {
            let field = ui.add(egui::TextEdit::singleline(query).hint_text("Filtrar por título, projeto ou conteúdo")
                .desired_width(width).margin(vec2(10.0, 6.0)));
            if focus {
                field.request_focus();
            }
            if !query.is_empty() {
                let x = Rect::from_center_size(pos2(field.rect.right() - 14.0, field.rect.center().y), Vec2::splat(altura::PEQUENO));
                let hit = ui.interact(x, field.id.with("limpar"), Sense::click());
                icon(ui.painter(), x.shrink(6.0), Icon::Close, if hit.hovered() { PAPER } else { PALE });
                if labeled(hit.on_hover_text("Limpar a busca"), "Limpar a busca").clicked() {
                    query.clear();
                    field.request_focus();
                }
            }
            close = field.has_focus() && ui.input(|i| i.key_pressed(Key::Escape));
        }
        if close {
            self.t3.side.filter = None;
        }
    }
}
