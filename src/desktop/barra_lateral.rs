//! Barra lateral do T3: projetos, threads, renomear, ações (`apps/web/src/components/Sidebar.tsx`).

use super::icones::{Icon, icon};
use super::t3::*;
use super::*;
use super::barra_logica::{self as logica, Sort, Status};
use eframe::egui::Key;
use std::collections::HashMap;

fn font_secondary() -> FontId {
    FontId::proportional(tipo::SECUNDARIO)
}

const VIOLET: Color32 = Color32::from_rgb(176, 150, 250);
/// Recuo dos rótulos de seção e dos textos de vazio (o `--sidebar-row-content-inset` do t3code: 10 + 2 de borda).
const RECUO: f32 = espaco::M;
/// Linha de thread em duas linhas (título de 14 px e meta de 11,5 px): a de 32 px do T3 mais a linha de meta.
const LINHA_DA_THREAD: f32 = altura::PADRAO + espaco::L;

/// Estado da barra lateral que não é das threads: ordenação, filtro e a última visita a cada thread
/// (em memória: ao abrir o app, nada aparece como "não lida").
#[derive(Default)]
pub(super) struct SideState {
    pub(super) sort: Sort,
    /// `Some` com a barra de filtro aberta.
    pub(super) filter: Option<String>,
    focus_filter: bool,
    /// Data (ms) da última vez em que a pessoa viu cada thread.
    seen: HashMap<String, u64>,
    /// Voltar/avançar, visões fechadas, seleção múltipla, aviso de desfazer, preferências (`atalhos.rs`, `navegacao.rs`).
    pub(super) nav: crate::t3::navegacao::NavHistory,
    pub(super) closed: crate::t3::navegacao::ClosedViews,
    pub(super) sel: crate::t3::navegacao::Selection,
    pub(super) undo: Option<crate::t3::navegacao::UndoNotice>,
    pub(super) prefs: crate::t3::navegacao::Prefs,
    pub(super) prefs_loaded: bool,
    pub(super) was_diff: bool,
    pub(super) was_term: bool,
    /// Threads à espera da confirmação de "Apagar".
    pub(super) confirm: Option<Vec<String>>,
    /// Projeto que está sendo arrastado para reordenar.
    pub(super) dragging: Option<String>,
    /// Thread que está sendo arrastada para outro projeto (`planSidebarThreadDrop`).
    pub(super) dragging_thread: Option<String>,
    /// Ordem que a pessoa deu às threads arrastando uma sobre a outra (`ordem-threads.json`).
    pub(super) ordem: crate::t3::ordem_manual::OrdemManual,
}

impl SideState {
    /// A thread aberta conta como vista; as demais, na primeira vez, partem do estado de agora.
    fn observe(&mut self, threads: &[crate::threads::Thread], current: Option<&str>) {
        for thread in threads {
            let updated = logica::stamp_to_ms(&thread.updated);
            if current == Some(thread.id.as_str()) {
                self.seen.insert(thread.id.clone(), updated);
            } else {
                self.seen.entry(thread.id.clone()).or_insert(updated);
            }
        }
    }
}

fn status_color(status: Status) -> Option<Color32> {
    match status {
        Status::Approval | Status::Awaiting | Status::Working => Some(crate::tema::papeis_lateral().aviso),
        Status::Failed => Some(crate::tema::papeis_lateral().perigo),
        Status::PlanReady => Some(VIOLET),
        Status::Unread => Some(crate::tema::papeis_lateral().destaque),
        Status::Ready => None,
    }
}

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
    pub(super) fn start(target: RenameTarget, title: &str) -> Self {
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

/// `ProjectMonogram.tsx`: a inicial do projeto num quadrado de contorno fino, no lugar da pasta genérica.
fn monogram(painter: &egui::Painter, rect: Rect, name: &str) {
    let letter = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect::<String>()).unwrap_or_else(|| "?".into());
    painter.rect_stroke(rect, 4, Stroke::new(1.0_f32, PALE.gamma_multiply(0.7)), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, letter, font(10.5, "dm-bold"), PALE);
}

fn toggle_group(collapsed: &mut std::collections::HashSet<String>, project: &str) {
    if !collapsed.remove(project) {
        collapsed.insert(project.to_owned());
    }
}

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
        self.notice(super::desfazer_aviso::desfeito(&notice), false); // ENCAIXE paridade-c: "Desfeito: …" (showThreadUndoNotice)
        self.save_threads();
        ctx.request_repaint();
    }

    /// A confirmação de "Apagar" (uma ou várias threads).
    fn undo_and_confirm(&mut self, ctx: &egui::Context) {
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

    /// Linha "Threads" com a ordenação e o filtro, como o cabeçalho de threads da barra lateral do t3code.
    fn threads_header(&mut self, ui: &mut Ui, width: f32) {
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
                let index = super::barra_logica::indice_adicionar_projeto(&self.palette_items(""));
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

    pub(super) fn t3_sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let width = ui.available_width();
        // Busca: abre a paleta de comandos.
        // Como a barra lateral do t3code (`SidebarThreadHeader`): busca e "nova thread" de 32 px, discretas, em linha,
        // sem bloco colorido; a tecla de atalho num `kbd` de 20 px.
        // v0.2.2: o campo do vídeo (`#151515`, contorno `#2a2a2a`, raio 10) e a tecla com contorno.
        let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO + 2.0), Sense::click());
        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
        let vl = crate::tema::VISUAL_ESCURO;
        ui.painter().rect_filled(rect, 10, vl.campo);
        ui.painter().rect_stroke(rect, 10, Stroke::new(1.0_f32, mix(vl.campo_contorno, vl.selo_contorno, hover)), StrokeKind::Inside);
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(icone::PADRAO - 1.0)), Icon::Search, vl.texto_3);
        ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, "Buscar", FontId::proportional(tipo::CORPO), vl.texto_3);
        let atalho = self.t3.keys.label_for("commandPalette.toggle");
        let largura_kbd = ui.painter().layout_no_wrap(atalho.clone(), FontId::proportional(12.0), PALE).size().x + 14.0;
        let kbd = Rect::from_center_size(pos2(rect.right() - 8.0 - largura_kbd / 2.0, rect.center().y), vec2(largura_kbd, visual::medida::TECLA));
        // A barra é escura nos dois temas: a tecla usa as cores do escuro.
        ui.painter().rect_stroke(kbd, visual::medida::TECLA_RAIO, Stroke::new(1.0_f32, vl.selo_contorno), StrokeKind::Inside);
        ui.painter().text(kbd.center(), Align2::CENTER_CENTER, &atalho, FontId::proportional(12.0), vl.texto_2);
        if response.on_hover_text("Buscar threads, projetos e comandos").clicked() {
            self.t3.palette = Some(Palette { query: String::new(), index: 0, focus: true });
        }
        ui.add_space(espaco::LINHA);
        let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click());
        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
        ui.painter().rect_filled(rect, CONTROL_RADIUS, PAPER.gamma_multiply(0.07 * hover));
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(icone::PADRAO - 1.0)), Icon::SquarePen, PAPER);
        ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, "Nova thread", font(tipo::CORPO, "dm-bold"), PAPER);
        ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, self.t3.keys.label_for("chat.new"), FontId::proportional(tipo::SELO), PALE.gamma_multiply(0.4 + 0.6 * hover));
        if labeled(response, "Nova thread").on_hover_text(self.t3.keys.label_for("chat.new")).clicked() {
            // `shouldCreateNewThreadInCurrentProject`: Shift+clique começa no projeto da thread aberta.
            let here = self.current_index().map(|i| self.threads[i].project.clone()).filter(|p| !p.is_empty());
            let escopo = self.t3.side.prefs.scope.clone(); // ENCAIXE paridade-c: Nova começa no projeto do escopo (T3 #35185)
            let here = crate::contratos::grupo_projetos::projeto_do_escopo_para_nova(ui.input(|i| i.modifiers.shift), &[escopo.as_str()]).or(here.filter(|_| ui.input(|i| i.modifiers.shift)));
            match here {
                Some(project) => self.run_action(ui.ctx(), Action::Project(project)),
                _ => self.new_thread(),
            }
        }
        ui.add_space(espaco::M);
        self.threads_header(ui, width);
        ui.add_space(espaco::XS);
        let footer = 104.0 + 2.0 * altura::PADRAO;
        let mut action = None;
        let mut soltura: Option<String> = None;
        let mut delete = None;
        let mut accepted_name = None;
        // Fixar, desafixar, arquivar ou desarquivar uma thread (id, o que fazer): aplicado depois de desenhar a lista.
        let mut mark: Option<(String, &'static str)> = None;
        let mut linhas_da_lista: Vec<(String, Rect, bool)> = Vec::new();
        let mut batch_mark: Option<(Vec<String>, &'static str)> = None;
        let mut batch_delete: Option<Vec<String>> = None;
        let mut snooze: Option<(String, String)> = None;
        let mut pin_project: Option<String> = None;
        let mut copy_project: Option<String> = None;
        let mut move_project: Option<(String, String)> = None;
        let mut move_thread: Option<(String, String)> = None;
        let mut reordenar: Option<(String, String)> = None;
        let now_ms = stamp_ms(&crate::local::now_stamp());
        let opcoes_adiar = crate::contratos::opcoes_adiar::normalizar(&self.padroes().extras.opcoes_adiar); // ENCAIXE paridade-c: opções de adiar editáveis (T3 #33279)
        let current_id = self.current.clone();
        self.t3.estado.fixar_marca(current_id.as_deref(), current_id.as_ref().and_then(|id| self.t3.side.seen.get(id).copied()));
        self.t3.side.observe(&self.threads, current_id.as_deref());
        let (sort, query) = (self.t3.side.sort, self.t3.side.filter.clone().unwrap_or_default());
        let busca = logica::busca_em_cache(&self.threads, &query);
        let found = busca.found.clone();
        let groups = logica::groups_with_found(&self.threads, sort, found.as_deref(), &self.t3.side.prefs, now_ms);
        let groups: Vec<(String, Vec<usize>)> = groups
            .into_iter()
            .map(|(p, list)| (p, super::barra_ordem::aplicar_por_secao(&self.threads, list, &self.t3.side.ordem, now_ms)))
            .collect();
        let grupos_para_soltar = groups.clone();
        let ordered: Vec<String> = groups.iter().flat_map(|(_, list)| list.iter().map(|i| self.threads[*i].id.clone())).collect();
        let posicao_do_salto: std::collections::HashMap<&str, usize> = if ui.input(|i| i.modifiers.command) { ordered.iter().enumerate().map(|(n, id)| (id.as_str(), n)).collect() } else { Default::default() };
        let project_order: Vec<String> = groups.iter().map(|(p, _)| p.clone()).collect();
        egui::ScrollArea::vertical()
            .id_salt("t3-threads")
            .max_height((ui.available_height() - footer).max(120.0))
            .auto_shrink([false, false])
            .suave(ui, "t3-threads")
            .show(ui, |ui| {
                let width = ui.available_width();
                // Vazio do t3code: frase curta e cinza, com folga, alinhada ao recuo dos nomes.
                let vazio = |ui: &mut Ui, texto: &str| {
                    // `px-2 py-6 text-center text-xs text-muted-foreground/60` do t3code: centrada, com 24 px acima e abaixo.
                    ui.add_space(espaco::XL);
                    ui.vertical_centered(|ui| {
                        ui.add_space(0.0);
                        ui.add(egui::Label::new(RichText::new(texto).size(tipo::SECUNDARIO).color(SIDE_MUTED.gamma_multiply(0.8))).wrap());
                    });
                    ui.add_space(espaco::XL);
                };
                if self.threads.is_empty() {
                    // `NoProjectsHero.tsx`: sem nada na lista, um convite com o botão de começar.
                    ui.add_space(espaco::L);
                    ui.vertical_centered(|ui| {
                        ui.label(bold("Nenhuma conversa ainda", 14.0, PAPER.gamma_multiply(0.9)));
                        ui.add_space(2.0);
                        ui.label(RichText::new("Escolha uma pasta e escreva o primeiro pedido.").size(tipo::META).color(PALE));
                        ui.add_space(espaco::S);
                        if ui.button("Começar a primeira thread").clicked() {
                            action = Some(Action::NewThread);
                        }
                    });
                }
                if self.threads.iter().any(|t| !t.archived) && groups.is_empty() && found.is_some() {
                    vazio(ui, "Nenhuma thread combina com a busca.");
                }
                if self.current.is_none() && !self.composer.trim().is_empty() {
                    // `SidebarDraftBlock.tsx`: a conversa ainda não enviada aparece na lista, com o botão de descartar.
                    let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click());
                    ui.painter().rect_filled(rect, CONTROL_RADIUS, crate::tema::papeis_lateral().selecao);
                    let close = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(20.0));
                    let ctrl = ui.input(|i| i.modifiers.command);
                    let kbd = Rect::from_center_size(pos2(close.left() - 16.0, rect.center().y), vec2(20.0, altura::MICRO));
                    let text_x = rect.left() + RECUO + 8.0;
                    let right_limit = if ctrl { kbd.left() - 6.0 } else { close.left() - 6.0 };
                    let max = (right_limit - text_x).max(1.0);
                    let preview: String = self.composer.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
                    let galley = ui.painter().layout_job(truncado_em_uma_linha(&format!("Rascunho · {preview}"), FontId::proportional(tipo::CORPO), PAPER, max));
                    ui.painter().galley(pos2(text_x, rect.center().y - galley.size().y / 2.0), galley, PAPER);
                    let hit = ui.interact(close, response.id.with("descartar"), Sense::click());
                    icon(ui.painter(), close.shrink(5.0), Icon::Close, if hit.hovered() { PAPER } else { PALE });
                    if labeled(hit, "Descartar rascunho").on_hover_text("Descartar rascunho").clicked() {
                        self.composer.clear();
                    }
                    // T3 #39968: com Ctrl apertado o rascunho mostra o salto 1 (as threads começam no 2).
                    if ctrl {
                        ui.painter().rect_filled(kbd, raio::SELO, PAPER.gamma_multiply(0.14));
                        ui.painter().text(kbd.center(), Align2::CENTER_CENTER, "1", FontId::proportional(tipo::SELO), PAPER);
                    }
                    ui.add_space(espaco::XS);
                }
                for (project, list) in groups {
                    let title = self.t3.project_titles.get(&project).cloned()
                        .or_else(|| self.projects.iter().find(|p| p.id == project).map(|p| p.title.clone()))
                        .unwrap_or_else(|| crate::threads::rotulo_do_projeto(&project).to_owned());
                    let closed = self.t3.collapsed.contains(&project);
                    // Pasta de projeto do t3code (`SidebarProjectFolderHeader`): 32 px, ícone de 16, nome de 14 px.
                    let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click_and_drag());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                    ui.painter().rect_filled(rect, CONTROL_RADIUS, PAPER.gamma_multiply(0.06 * hover));
                    if (self.t3.side.dragging.as_deref().is_some_and(|from| from != project) || self.t3.side.dragging_thread.is_some()) && response.hovered() {
                        ui.painter().rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.5_f32, PALE.gamma_multiply(0.6)), StrokeKind::Inside);
                    }
                    monogram(ui.painter(), Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), Vec2::splat(icone::PADRAO + 2.0)), &title);
                    let name_rect = Rect::from_min_max(
                        pos2(rect.left() + 32.0, rect.top() + 5.0),
                        pos2(rect.right() - 51.0, rect.bottom() - 5.0),
                    );
                    let target = RenameTarget::Project(project.clone());
                    let editing = !project.is_empty() && !self.t3.project_title_busy && sidebar_name(
                        ui, &response, name_rect, target.clone(), &title,
                        &mut self.t3.rename, &mut accepted_name,
                    );
                    if !editing {
                        ui.painter().with_clip_rect(name_rect).text(
                            name_rect.left_center(), Align2::LEFT_CENTER, &title, font(tipo::CORPO, "dm-bold"), PAPER.gamma_multiply(0.9),
                        );
                    }
                    let response = labeled(response, &title);
                    let project_pinned = self.t3.side.prefs.is_pinned(&project);
                    response.context_menu(|ui| {
                        if ui.button("Nova thread neste projeto").clicked() {
                            action = Some(Action::Project(project.clone()));
                            ui.close();
                        }
                        if ui.button(if project_pinned { "Desafixar projeto" } else { "Fixar projeto no topo" }).clicked() {
                            pin_project = Some(project.clone());
                            ui.close();
                        }
                        if !project.is_empty() && ui.add_enabled(!self.t3.project_title_busy, egui::Button::new("Renomear")).clicked() {
                            self.t3.rename = Some(Rename::start(target, &title));
                            ui.close();
                        }
                        if !project.is_empty() && ui.button("Configurações do projeto").clicked() {
                            action = Some(Action::ProjectSettings(project.clone()));
                            ui.close();
                        }
                        if ui.button("Copiar caminho da pasta").clicked() {
                            copy_project = Some(project.clone());
                            ui.close();
                        }
                    });
                    if project_pinned {
                        icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 62.0, rect.center().y), Vec2::splat(icone::MINI)), Icon::Pin, SIDE_MUTED.gamma_multiply(0.65));
                    }
                    // Arrastar a pasta sobre outra reordena os projetos (`Sidebar.drag.ts`).
                    if response.drag_started() && !editing {
                        self.t3.side.dragging = Some(project.clone());
                    }
                    if let Some(from) = self.t3.side.dragging.clone()
                        && from != project
                        && ui.input(|i| i.pointer.any_released())
                        && ui.input(|i| i.pointer.interact_pos()).is_some_and(|pos| rect.contains(pos))
                    {
                        move_project = Some((from, project.clone()));
                    }
                    if let Some(from) = self.t3.side.dragging_thread.clone()
                        && ui.input(|i| i.pointer.any_released())
                        && ui.input(|i| i.pointer.interact_pos()).is_some_and(|pos| rect.contains(pos))
                    {
                        move_thread = Some((from, project.clone()));
                    }
                    let plus = Rect::from_center_size(pos2(rect.right() - 38.0, rect.center().y), Vec2::splat(altura::PEQUENO));
                    let plus_hit = ui.interact(plus, response.id.with("mais"), Sense::click());
                    if hover > 0.0 || plus_hit.hovered() {
                        icon(ui.painter(), plus.shrink(4.0), Icon::Plus, PALE.gamma_multiply(hover.max(if plus_hit.hovered() { 1.0 } else { 0.0 })));
                    }
                    // Pasta recolhida: quantas threads ficaram escondidas, no lugar do "+" que só aparece no hover
                    // (o `hiddenThreads.length` do `SidebarProjectFolderHeader`).
                    if let Some(count) = logica::hidden_count(closed, list.len())
                        && hover == 0.0 && !plus_hit.hovered()
                    {
                        ui.painter().text(pos2(rect.right() - 30.0, rect.center().y), Align2::RIGHT_CENTER, count.to_string(), font_secondary(), SIDE_MUTED);
                    }
                    icon(
                        ui.painter(),
                        Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(icone::MINI)),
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
                    let mut last_section = crate::t3::navegacao::Section::Active;
                    for index in list {
                        let thread = &self.threads[index];
                        let section = logica::section_of_thread(thread, now_ms);
                        if section != last_section && matches!(section, crate::t3::navegacao::Section::Snoozed | crate::t3::navegacao::Section::Settled) {
                            let (rect, _) = ui.allocate_exact_size(vec2(width, altura::CONTROLE - 4.0), Sense::hover());
                            ui.painter().text(pos2(rect.left() + RECUO + 8.0, rect.center().y), Align2::LEFT_CENTER, section.label(), font(tipo::META, "dm-bold"), SIDE_MUTED.gamma_multiply(0.8));
                        }
                        last_section = section;
                        let selected = self.current.as_deref() == Some(thread.id.as_str());
                        let multi = self.t3.side.sel.contains(&thread.id);
                        let running = self.runs.contains_key(&thread.id);
                        let approval = self.runs.get(&thread.id).and_then(|run| run.session.as_ref()).is_some_and(|s| s.approval().is_some());
                        let mut status = logica::status_of(thread, running, approval, self.t3.side.seen.get(&thread.id).copied());
                        if thread.marked_unread && status == Status::Ready {
                            status = Status::Unread;
                        }
                        let (rect, response) = ui.allocate_exact_size(vec2(width, LINHA_DA_THREAD), Sense::click_and_drag());
                        linhas_da_lista.push((thread.id.clone(), rect, self.runs.contains_key(&thread.id)));
                        if response.drag_started() && !self.runs.contains_key(&thread.id) {
                            self.t3.side.dragging_thread = Some(thread.id.clone());
                        }
                        // Soltar a thread sobre outra do mesmo projeto reordena (`planSidebarThreadReorder`).
                        if let Some(from) = self.t3.side.dragging_thread.clone()
                            && from != thread.id
                            && response.hovered()
                        {
                            ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.5_f32, PALE.gamma_multiply(0.7)));
                            if ui.input(|i| i.pointer.any_released()) {
                                reordenar = Some((from, thread.id.clone()));
                            }
                        }
                        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                        // `ThreadHoverCard.tsx`: título, projeto, destino e a última mensagem, no cartão que abre depois de uma pausa.
                        let response = response.on_hover_ui(|ui| {
                            ui.set_max_width(280.0);
                            ui.label(bold(&thread.title, 13.5, c_ink()));
                            ui.label(RichText::new(format!("{}  ·  {}", crate::threads::rotulo_do_projeto(&thread.project), thread.target.label())).size(tipo::META).color(c_muted()));
                            if let Some(pasta) = crate::t3::paridade_b::worktree_rotulo::linha_do_cartao(&thread.cwd, &thread.worktree_from) { ui.label(RichText::new(format!("Worktree · {pasta}")).size(tipo::META).color(c_muted())).on_hover_text(&thread.cwd); } // ENCAIXE paridade-b: T3 #40736
                            if let Some(last) = thread.messages.iter().rev().find(|m| !m.text.trim().is_empty()) {
                                let preview: String = last.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect();
                                ui.add_space(4.0);
                                ui.label(RichText::new(preview).size(tipo::META).color(c_ink()));
                            }
                        });
                        // T3 #39968: com o rascunho no topo, ele é o 1 e as threads descem um número.
                        let desloca = usize::from(self.current.is_none() && !self.composer.trim().is_empty());
                        let jump_hint = posicao_do_salto.get(thread.id.as_str()).copied().map(|n| n + desloca).filter(|n| *n < 9);
                        if selected || hover > 0.0 {
                            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), CONTROL_RADIUS, if selected { crate::tema::papeis_lateral().selecao } else { PAPER.gamma_multiply(0.06 * hover) });
                        }
                        if multi {
                            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), CONTROL_RADIUS, crate::tema::papeis_lateral().selecao);
                            ui.painter().rect_stroke(rect.shrink2(vec2(0.0, 1.0)), CONTROL_RADIUS, Stroke::new(1.0_f32, PALE.gamma_multiply(0.5)), StrokeKind::Inside);
                        }
                        if self.t3.foco.marks(&thread.id) {
                            ui.painter().rect_stroke(rect.shrink2(vec2(0.0, 1.0)), CONTROL_RADIUS, Stroke::new(1.5_f32, crate::tema::papeis_lateral().foco), StrokeKind::Inside);
                        }
                        // Sem ícone de balão em cada linha (o t3code mostra só o título): o recuo alinha com o nome do projeto.
                        let text_x = rect.left() + 32.0;
                        let max = rect.right() - text_x - 24.0 - if thread.pinned { 16.0 } else { 0.0 };
                        let target = RenameTarget::Thread(thread.id.clone());
                        let name_rect = Rect::from_min_size(pos2(text_x, rect.top() + 4.0), vec2(max, 24.0));
                        let editing = sidebar_name(ui, &response, name_rect, target.clone(), &thread.title,
                            &mut self.t3.rename, &mut accepted_name);
                        if !editing {
                            let font = if status == Status::Unread { font(tipo::CORPO, "dm-bold") } else { FontId::proportional(tipo::CORPO) };
                            let galley = ui.painter().layout_job(truncado_em_uma_linha(&thread.title, font, PAPER, max));
                            ui.painter().galley(pos2(text_x, rect.top() + 16.0 - galley.size().y / 2.0), galley, PAPER);
                        }
                        // Segunda linha: estado (colorido), "Fixada", idade (só com data) e o +/- ou o destino.
                        let small = FontId::proportional(tipo::META);
                        let y = rect.top() + 34.0;
                        let mut x = text_x;
                        let part = |ui: &Ui, x: &mut f32, text: &str, color: Color32| {
                            if *x > text_x {
                                *x = ui.painter().text(pos2(*x + 5.0, y), Align2::LEFT_CENTER, "·", small.clone(), SIDE_MUTED).right();
                                *x += 5.0;
                            }
                            *x = ui.painter().text(pos2(*x, y), Align2::LEFT_CENTER, text, small.clone(), color).right();
                        };
                        let snip = busca.trecho(thread);
                        if let Some(snip) = &snip {
                            let galley = ui.painter().layout_job(truncado_em_uma_linha(snip, small.clone(), SIDE_MUTED, max));
                            ui.painter().galley(pos2(text_x, y - galley.size().y / 2.0), galley, SIDE_MUTED);
                        }
                        if snip.is_none()
                            && let Some(label) = status.label()
                        {
                            part(ui, &mut x, label, status_color(status).unwrap_or(SIDE_MUTED));
                        }
                        if snip.is_none()
                            && let Some(age) = logica::age_label(now_ms, &thread.updated)
                        {
                            part(ui, &mut x, &age, SIDE_MUTED);
                            if let Some(espera) = crate::t3::estado_conversa::menor_repintura(now_ms, &[logica::stamp_to_ms(&thread.updated)]) {
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(espera));
                            }
                        }
                        if snip.is_some() {
                        } else if thread.adds + thread.dels > 0 {
                            if x > text_x {
                                x = ui.painter().text(pos2(x + 5.0, y), Align2::LEFT_CENTER, "·", FontId::proportional(tipo::META), SIDE_MUTED).right() + 5.0;
                            }
                            let add = ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, format!("+{}", thread.adds), FontId::monospace(tipo::META), crate::tema::papeis_lateral().sucesso);
                            ui.painter().text(pos2(add.right() + 6.0, y), Align2::LEFT_CENTER, format!("−{}", thread.dels), FontId::monospace(tipo::META), crate::tema::papeis_lateral().perigo);
                        } else {
                            part(ui, &mut x, thread.target.label(), SIDE_MUTED);
                        }
                        if let Some(n) = jump_hint {
                            // `THREAD_JUMP_HINT`: com Ctrl apertado, o número do salto (Ctrl+1 a Ctrl+9) aparece na linha.
                            let kbd = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(20.0, altura::MICRO));
                            ui.painter().rect_filled(kbd, raio::SELO, PAPER.gamma_multiply(0.14));
                            ui.painter().text(kbd.center(), Align2::CENTER_CENTER, (n + 1).to_string(), FontId::proportional(tipo::SELO), PAPER);
                        }
                        let dot = pos2(rect.right() - 12.0, rect.center().y);
                        let varrendo_daqui = ui.ctx().data(|d| d.get_temp::<String>(egui::Id::new("t3-varredura-origem"))).is_some_and(|o| o == thread.id);
                        let row_hover = (response.hovered() || ui.rect_contains_pointer(rect) || varrendo_daqui) && !editing;
                        if row_hover {
                            // Ações no hover (como o t3code): fixar e arquivar, no lugar da bolinha de estado.
                            let size = Vec2::splat(20.0);
                            let archive = Rect::from_center_size(pos2(rect.right() - 16.0, rect.top() + 17.0), size);
                            let pin = Rect::from_center_size(pos2(rect.right() - 40.0, rect.top() + 17.0), size);
                            let (pin_hit, archive_hit) = (
                                ui.interact(pin, response.id.with("fixar"), Sense::click()),
                                ui.interact(archive, response.id.with("arquivar"), Sense::click_and_drag()),
                            );
                            let glow = |hit: &egui::Response, on: bool| if hit.hovered() || on { PAPER } else { PALE };
                            icon(ui.painter(), pin.shrink(3.0), Icon::Pin, glow(&pin_hit, thread.pinned));
                            icon(ui.painter(), archive.shrink(3.0), Icon::Archive, glow(&archive_hit, false));
                            if labeled(pin_hit, if thread.pinned { "Desafixar" } else { "Fixar" }).clicked() {
                                mark = Some((thread.id.clone(), if thread.pinned { "desafixar" } else { "fixar" }));
                            }
                            if archive_hit.drag_started() && !running {
                                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("t3-varredura-origem"), thread.id.clone())); // `startActionSweep`
                            }
                            if !running && labeled(archive_hit, "Arquivar").clicked() {
                                mark = Some((thread.id.clone(), "arquivar"));
                            }
                        }
                        if thread.pinned && !row_hover {
                            // Fixada: o alfinete de 12 px, cinza, na linha do título (`pinIndicator` do `SidebarThreadRow`).
                            icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 30.0, rect.top() + 17.0), Vec2::splat(icone::MINI)), Icon::Pin, SIDE_MUTED.gamma_multiply(0.65));
                        }
                        if let Some(color) = status_color(status) {
                            if status == Status::Working {
                                // v0.1.6: o orbe vivo (respira a 30 fps e reage quando a thread muda), no lugar do pulso a 16 fps.
                                movimento::orbe(ui, response.id.with("orbe"), dot, 4.5, color, thread.messages.len() as u64);
                            } else if matches!(status, Status::Approval | Status::Awaiting) {
                                ui.painter().circle_stroke(dot, 5.0, Stroke::new(2.0_f32, color));
                            } else if !row_hover {
                                ui.painter().circle_filled(dot, 4.0, color);
                            }
                        }
                        let response = labeled(response, &super::barra_logica::row_label(&thread.title, status, thread.pinned));
                        if response.hovered() && ui.input(|i| i.raw.dropped_files.iter().any(|f| f.path.is_some())) {
                            soltura = Some(thread.id.clone());
                        }
                        if !editing && response.clicked() && mark.is_none() {
                            let modifiers = ui.input(|i| i.modifiers);
                            if modifiers.command {
                                self.t3.side.sel.toggle(&thread.id);
                            } else if modifiers.shift {
                                self.t3.side.sel.range_to(&thread.id, &ordered);
                            } else {
                                self.t3.side.sel.clear();
                                action = Some(Action::OpenThread(thread.id.clone()));
                            }
                        }
                        let id = thread.id.clone();
                        let (pinned, busy) = (thread.pinned, running);
                        super::atalhos::abrir_menu_pedido(ui.ctx(), &response, &id);
                        let batch: Vec<String> = if multi && self.t3.side.sel.len() > 1 { self.t3.side.sel.keys.iter().cloned().collect() } else { Vec::new() };
                        let unread = thread.marked_unread || status == Status::Unread;
                        response.context_menu(|ui| {
                            if !batch.is_empty() {
                                ui.label(RichText::new(format!("{} threads selecionadas", batch.len())).size(tipo::SECUNDARIO).color(SIDE_MUTED));
                                for (label, what) in [("Fixar", "fixar"), ("Desafixar", "desafixar"), ("Marcar como lidas", "lida"), ("Marcar como não lidas", "naolida"), ("Concluir", "concluir"), ("Arquivar", "arquivar")] {
                                    if ui.button(label).clicked() {
                                        batch_mark = Some((batch.clone(), what));
                                        ui.close();
                                    }
                                }
                                if ui.button(format!("Apagar {} threads", batch.len())).clicked() {
                                    batch_delete = Some(batch.clone());
                                    ui.close();
                                }
                                if ui.button("Limpar seleção").clicked() {
                                    self.t3.side.sel.clear();
                                    ui.close();
                                }
                                return;
                            }
                            if ui.button("Renomear").clicked() {
                                self.t3.rename = Some(Rename::start(target, &thread.title));
                                ui.close();
                            }
                            if ui.button("Gerar o título de novo").clicked() {
                                mark = Some((id.clone(), "retitular"));
                                ui.close();
                            }
                            if ui.button(if pinned { "Desafixar" } else { "Fixar no topo do projeto" }).clicked() {
                                mark = Some((id.clone(), if pinned { "desafixar" } else { "fixar" }));
                                ui.close();
                            }
                            if (unread || logica::pode_marcar_nao_lida(thread, busy)) && ui.button(if unread { "Marcar como lida" } else { "Marcar como não lida" }).clicked() {
                                mark = Some((id.clone(), if unread { "lida" } else { "naolida" }));
                                ui.close();
                            }
                            if section == crate::t3::navegacao::Section::Snoozed {
                                if ui.button("Acordar agora").clicked() {
                                    mark = Some((id.clone(), "acordar"));
                                    ui.close();
                                }
                            } else {
                                ui.menu_button("Adiar", |ui| {
                                    for preset in crate::contratos::opcoes_adiar::menu(&opcoes_adiar, now_ms) {
                                        if ui.add(egui::Button::new(&preset.rotulo).shortcut_text(&preset.quando)).clicked() {
                                            snooze = Some((id.clone(), preset.id.clone()));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            if ui.button(if thread.settled { "Reabrir (tirar de concluídas)" } else { "Concluir sem arquivar" }).clicked() {
                                mark = Some((id.clone(), if thread.settled { "reabrir" } else { "concluir" }));
                                ui.close();
                            }
                            if ui.add_enabled(!busy, egui::Button::new("Arquivar")).on_disabled_hover_text("Espere o turno terminar para arquivar.").clicked() {
                                mark = Some((id.clone(), "arquivar"));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Copiar ID da thread").clicked() {
                                ui.ctx().copy_text(id.clone());
                                ui.close();
                            }
                            if ui.button("Copiar a conversa").clicked() {
                                ui.ctx().copy_text(super::barra_logica::conversation_text(thread));
                                ui.close();
                            }
                            if !thread.cwd.is_empty() && ui.button("Copiar caminho da pasta").clicked() {
                                ui.ctx().copy_text(thread.cwd.clone());
                                ui.close();
                            }
                            ui.separator();
                            if ui.button("Apagar esta thread do Rizoma").clicked() {
                                delete = Some(id.clone());
                                ui.close();
                            }
                        });
                    }
                    ui.add_space(8.0);
                }
                let mut archived = crate::threads::archived_list(&self.threads);
                if let Some(found) = &found {
                    archived.retain(|i| found.contains(i));
                }
                if !archived.is_empty() {
                    const KEY: &str = "__arquivadas_aberto__";
                    let open = self.t3.collapsed.contains(KEY);
                    let (rect, response) = ui.allocate_exact_size(vec2(width, altura::CONTROLE), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                    ui.painter().rect_filled(rect, CONTROL_RADIUS, PAPER.gamma_multiply(0.06 * hover));
                    ui.painter().text(pos2(rect.left() + RECUO, rect.center().y), Align2::LEFT_CENTER, format!("Arquivadas ({})", archived.len()), font(tipo::SECUNDARIO, "dm-bold"), SIDE_MUTED);
                    icon(ui.painter(), Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(icone::MINI)), if open { Icon::ChevronDown } else { Icon::ChevronRight }, PALE);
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
                            let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click());
                            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), CONTROL_RADIUS, PAPER.gamma_multiply(0.06 * hover));
                            let target = RenameTarget::Thread(thread.id.clone());
                            let name_rect = rect.shrink2(vec2(16.0, 3.0));
                            let editing = sidebar_name(ui, &response, name_rect, target.clone(), &thread.title,
                                &mut self.t3.rename, &mut accepted_name);
                            if !editing {
                                let mut name = thread.title.clone();
                                while name.chars().count() > 4 && ui.painter().layout_no_wrap(name.clone(), FontId::proportional(tipo::CONTROLE), SIDE_MUTED).size().x > rect.width() - 28.0 {
                                    name = format!("{}…", name.chars().take(name.chars().count().saturating_sub(3)).collect::<String>().trim_end());
                                }
                                ui.painter().text(pos2(rect.left() + 16.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(tipo::CONTROLE), SIDE_MUTED);
                            }
                            let response = labeled(response, &thread.title);
                            if response.hovered() && ui.input(|i| i.raw.dropped_files.iter().any(|f| f.path.is_some())) {
                                soltura = Some(thread.id.clone());
                            }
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
        if let Some(notice) = self.t3.side.undo.clone() {
            let now = ui.input(|i| i.time);
            if super::desfazer_aviso::expirou(&notice, now) { // ENCAIXE paridade-c: showThreadUndoNotice
                self.t3.side.undo = None;
            } else {
                // v0.2.2: o aviso do vídeo — pílula branca com texto preto; o atalho de desfazer em negrito.
                let vl = crate::tema::VISUAL_ESCURO;
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), altura::PADRAO + 4.0), Sense::hover());
                ui.painter().rect_filled(rect, (rect.height() / 2.0) as u8, vl.principal);
                ui.painter().text(pos2(rect.left() + 14.0, rect.center().y), Align2::LEFT_CENTER, super::desfazer_aviso::resumo(&notice), FontId::proportional(tipo::SECUNDARIO), vl.sobre_principal);
                let rotulo_desfazer = super::desfazer_aviso::rotulo_botao(&self.t3.keys.label_for("thread.undo"));
                let largura_desfazer = ui.painter().layout_no_wrap(rotulo_desfazer.clone(), font(tipo::SECUNDARIO, "dm-bold"), PAPER).size().x + 16.0;
                let button = Rect::from_center_size(pos2(rect.right() - 8.0 - largura_desfazer / 2.0, rect.center().y), vec2(largura_desfazer, altura::PEQUENO));
                let hit = ui.interact(button, ui.id().with("desfazer"), Sense::click());
                ui.painter().text(button.center(), Align2::CENTER_CENTER, &rotulo_desfazer, font(tipo::SECUNDARIO, "dm-bold"), if hit.hovered() { vl.sobre_principal } else { vl.aviso_complemento });
                if labeled(hit, &rotulo_desfazer).clicked() {
                    self.undo_last(ui.ctx());
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        // Rodapé: atalhos para as outras áreas e o estado ao vivo.
        let width = ui.available_width();
        let (line, _) = ui.allocate_exact_size(vec2(width, 9.0), Sense::hover());
        ui.painter().line_segment([pos2(line.left() + 4.0, line.center().y), pos2(line.right() - 4.0, line.center().y)], Stroke::new(1.0_f32, PALE.gamma_multiply(0.25)));
        // Itens do rodapé no desenho do `SidebarMenuButton` do t3code: 32 px, ícone de 16 e texto de 14 px (antes 15 px,
        // maior que o título das threads logo acima).
        // `Pull requests` e `Issues` na barra (Sidebar.tsx do T3): cada um abre a própria tela na área principal.
        for (which, tela) in [(Icon::PullRequest, super::paineis::Tela::Prs), (Icon::ListChecks, super::paineis::Tela::Issues)] {
            let label = tela.titulo();
            let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click());
            let on = self.tela_da_forja() == Some(tela) && self.ag.overlay.is_none();
            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
            ui.painter().rect_filled(rect, CONTROL_RADIUS, if on { crate::tema::papeis_lateral().selecao } else { PAPER.gamma_multiply(0.07 * hover) });
            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(icone::PADRAO - 1.0)), which, PALE);
            ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(tipo::CORPO), PAPER);
            if labeled(response, label).clicked() {
                self.abrir_forja(ui.ctx(), tela);
            }
        }
        // v0.2.1: Automações e Uso abrem as páginas inteiras (antes, janelas por cima do Início com metade do conteúdo).
        // Sem a linha "ao vivo · N bots · N rotinas" do OpenBot embaixo.
        for (which, label, page) in [(Icon::Gear, "Automações", Page::Auto), (Icon::Bars, "Uso", Page::Apps)] {
            let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click());
            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
            ui.painter().rect_filled(rect, CONTROL_RADIUS, PAPER.gamma_multiply(0.07 * hover));
            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(icone::PADRAO - 1.0)), which, PALE);
            ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(tipo::CORPO), PAPER);
            if labeled(response, label).clicked() {
                self.page = page;
            }
        }
        ui.add_space(espaco::XS);
        if let Some(edit) = accepted_name {
            self.save_sidebar_name(ui.ctx(), edit);
        }
        let ctx = ui.ctx().clone();
        if let Some((id, what)) = mark {
            self.apply_mark(&ctx, &[id], what);
        }
        if let Some(feita) = self.varredura_de_arquivar(&ctx, &ordered, &linhas_da_lista) {
            batch_mark = Some((feita, "arquivar"));
        }
        if let Some((ids, what)) = batch_mark {
            self.apply_mark(&ctx, &ids, what);
        }
        if let Some((id, preset)) = snooze {
            let shown = crate::contratos::opcoes_adiar::menu(&opcoes_adiar, now_ms);
            if let Some(picked) = crate::contratos::opcoes_adiar::escolher(&shown, &preset, now_ms, &opcoes_adiar) {
                if let Some(thread) = self.threads.iter_mut().find(|t| t.id == id) {
                    thread.snoozed_until = picked.acorda_ms;
                }
                self.t3.side.undo = Some(crate::t3::navegacao::UndoNotice::new(crate::t3::navegacao::UndoKind::Snoozed, vec![id], ctx.input(|i| i.time)));
                self.save_threads();
            } else {
                self.notice("Esse horário já passou. Escolha outro.", true);
            }
        }
        if let Some(id) = delete {
            self.t3.side.confirm = Some(vec![id]);
        }
        if let Some(ids) = batch_delete {
            self.t3.side.confirm = Some(ids);
        }
        if let Some(project) = pin_project {
            self.t3.side.prefs.toggle_pin(&project);
            self.save_nav_prefs();
        }
        if let Some(project) = copy_project
            && let Some(thread) = self.threads.iter().find(|t| t.project == project && !t.cwd.is_empty())
        {
            ctx.copy_text(thread.cwd.clone());
        }
        if let Some((de, para)) = reordenar {
            if let Some((_, list)) = grupos_para_soltar.iter().find(|(_, l)| l.iter().any(|i| self.threads[*i].id == de) && l.iter().any(|i| self.threads[*i].id == para)) {
                let tela: Vec<String> = list.iter().map(|i| self.threads[*i].id.clone()).collect();
                if self.t3.side.ordem.mover(&tela, &de, &para) {
                    self.save_ordem_threads();
                }
            }
        }
        if let Some((thread_id, project)) = move_thread {
            if logica::move_thread_to_project(&mut self.threads, &thread_id, &project) {
                self.save_threads();
            }
        }
        if let Some((from, to)) = move_project {
            self.t3.side.prefs.move_project(&project_order, &from, &to);
            self.save_nav_prefs();
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.t3.side.dragging = None;
            self.t3.side.dragging_thread = None;
        }
        self.undo_and_confirm(&ctx);
        if let Some(id) = soltura {
            let abrir = self.current.as_deref() != Some(id.as_str());
            self.compositor_enfileirar_soltura(ui, &id);
            if abrir && action.is_none() {
                action = Some(Action::OpenThread(id));
            }
        }
        if let Some(action) = action {
            self.run_action(ui.ctx(), action);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/regression/lateral-pasta-recolhida-mostra-contagem.rs"]
mod pasta_recolhida;

/// `resolveSidebarSweepKeys`: as threads da faixa entre a origem e o alvo (na ordem da lista) em que a ação vale.
pub(super) fn faixa_da_varredura(ordenadas: &[String], origem: &str, alvo: &str, pode: impl Fn(&str) -> bool) -> Vec<String> {
    let (Some(a), Some(b)) = (ordenadas.iter().position(|k| k == origem), ordenadas.iter().position(|k| k == alvo)) else { return Vec::new() };
    ordenadas[a.min(b)..=a.max(b)].iter().filter(|k| pode(k)).cloned().collect()
}

impl Desktop {
    /// Varredura de ação (`startActionSweep`): segurar o botão Arquivar de uma linha e arrastar sobre outras arquiva a faixa
    /// toda ao soltar; as linhas da faixa ficam realçadas durante o arraste. Devolve as threads a arquivar ao soltar.
    fn varredura_de_arquivar(&mut self, ctx: &egui::Context, ordenadas: &[String], linhas: &[(String, Rect, bool)]) -> Option<Vec<String>> {
        let id_origem = egui::Id::new("t3-varredura-origem");
        let origem: String = ctx.data(|d| d.get_temp(id_origem))?;
        let (pos, solto) = ctx.input(|i| (i.pointer.interact_pos(), !i.pointer.primary_down()));
        let alvo = pos.and_then(|p| linhas.iter().min_by(|a, b| (a.1.center().y - p.y).abs().total_cmp(&(b.1.center().y - p.y).abs()))).map(|l| l.0.clone()).unwrap_or_else(|| origem.clone());
        let executando: std::collections::HashSet<&str> = linhas.iter().filter(|l| l.2).map(|l| l.0.as_str()).collect();
        let faixa = faixa_da_varredura(ordenadas, &origem, &alvo, |k| !executando.contains(k));
        if solto {
            ctx.data_mut(|d| d.remove_temp::<String>(id_origem));
            return if faixa.is_empty() { None } else { Some(faixa) };
        }
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("t3-varredura-pintura")));
        for (id, rect, _) in linhas {
            if faixa.contains(id) {
                painter.rect_filled(*rect, CONTROL_RADIUS, PAPER.gamma_multiply(0.10));
            }
        }
        ctx.request_repaint();
        None
    }
}


/// Um texto numa linha só, cortado com "…" quando passa de `max`: uma única medida (o egui guarda a galeria pronta),
/// em vez de refazer o layout a cada 2 ou 3 caracteres tirados.
pub(super) fn truncado_em_uma_linha(texto: &str, fonte: FontId, cor: Color32, max: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple_singleline(texto.to_owned(), fonte, cor);
    job.wrap = egui::text::TextWrapping { max_width: max.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    job
}
