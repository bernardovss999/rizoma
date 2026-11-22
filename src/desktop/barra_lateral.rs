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
        Status::Approval | Status::Working => Some(crate::tema::papeis_lateral().aviso),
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
        });
        let focus = std::mem::take(&mut self.t3.side.focus_filter);
        let mut close = false;
        if let Some(query) = &mut self.t3.side.filter {
            let field = ui.add(egui::TextEdit::singleline(query).hint_text("Filtrar por título, projeto ou conteúdo")
                .desired_width(width).margin(vec2(10.0, 6.0)));
            if focus {
                field.request_focus();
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
        let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click());
        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
        ui.painter().rect_filled(rect, CONTROL_RADIUS, PAPER.gamma_multiply(0.04 + 0.05 * hover));
        ui.painter().rect_stroke(rect, CONTROL_RADIUS, Stroke::new(1.0_f32, PALE.gamma_multiply(0.22)), StrokeKind::Inside);
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(icone::PADRAO - 1.0)), Icon::Search, PALE);
        ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, "Buscar", FontId::proportional(tipo::CONTROLE + 0.5), SIDE_MUTED);
        let kbd = Rect::from_center_size(pos2(rect.right() - 30.0, rect.center().y), vec2(46.0, altura::MICRO));
        ui.painter().rect_filled(kbd, raio::SELO, PAPER.gamma_multiply(0.08));
        ui.painter().text(kbd.center(), Align2::CENTER_CENTER, "Ctrl+K", FontId::proportional(tipo::SELO), PALE);
        if response.on_hover_text("Buscar threads, projetos e comandos").clicked() {
            self.t3.palette = Some(Palette { query: String::new(), index: 0, focus: true });
        }
        ui.add_space(espaco::LINHA);
        let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click());
        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
        ui.painter().rect_filled(rect, CONTROL_RADIUS, PAPER.gamma_multiply(0.07 * hover));
        icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(icone::PADRAO - 1.0)), Icon::SquarePen, PAPER);
        ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, "Nova thread", font(tipo::CORPO, "dm-bold"), PAPER);
        ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, "Ctrl+N", FontId::proportional(tipo::SELO), PALE.gamma_multiply(0.4 + 0.6 * hover));
        if labeled(response, "Nova thread").on_hover_text("Ctrl+N").clicked() {
            self.new_thread();
        }
        ui.add_space(espaco::M);
        self.threads_header(ui, width);
        ui.add_space(espaco::XS);
        let footer = 104.0;
        let mut action = None;
        let mut soltura: Option<String> = None;
        let mut delete = None;
        let mut accepted_name = None;
        // Fixar, desafixar, arquivar ou desarquivar uma thread (id, o que fazer): aplicado depois de desenhar a lista.
        let mut mark: Option<(String, &'static str)> = None;
        let now_ms = stamp_ms(&crate::local::now_stamp());
        let current_id = self.current.clone();
        self.t3.side.observe(&self.threads, current_id.as_deref());
        let (sort, query) = (self.t3.side.sort, self.t3.side.filter.clone().unwrap_or_default());
        let found = logica::search(&self.threads, &query);
        let groups = logica::groups(&self.threads, sort, &query);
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
                    vazio(ui, "Nenhuma thread ainda. Escreva um pedido ao lado para começar.");
                }
                if self.threads.iter().any(|t| !t.archived) && groups.is_empty() && found.is_some() {
                    vazio(ui, "Nenhuma thread combina com a busca.");
                }
                for (project, list) in groups {
                    let title = self.t3.project_titles.get(&project).cloned()
                        .or_else(|| self.projects.iter().find(|p| p.id == project).map(|p| p.title.clone()))
                        .unwrap_or_else(|| project.clone());
                    let closed = self.t3.collapsed.contains(&project);
                    // Pasta de projeto do t3code (`SidebarProjectFolderHeader`): 32 px, ícone de 16, nome de 14 px.
                    let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click());
                    let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                    ui.painter().rect_filled(rect, CONTROL_RADIUS, PAPER.gamma_multiply(0.06 * hover));
                    icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), Vec2::splat(icone::PADRAO)), Icon::Folder, PALE);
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
                            name_rect.left_center(), Align2::LEFT_CENTER, &title, font(tipo::CORPO, "dm-bold"), PAPER.gamma_multiply(0.9),
                        );
                    }
                    let response = labeled(response, &title);
                    response.context_menu(|ui| {
                        if ui.add_enabled(!self.t3.project_title_busy, egui::Button::new("Renomear")).clicked() {
                            self.t3.rename = Some(Rename::start(target, &title));
                            ui.close();
                        }
                    });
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
                    for index in list {
                        let thread = &self.threads[index];
                        let selected = self.current.as_deref() == Some(thread.id.as_str());
                        let running = self.runs.contains_key(&thread.id);
                        let approval = self.runs.get(&thread.id).and_then(|run| run.session.as_ref()).is_some_and(|s| s.approval().is_some());
                        let status = logica::status_of(thread, running, approval, self.t3.side.seen.get(&thread.id).copied());
                        let (rect, response) = ui.allocate_exact_size(vec2(width, LINHA_DA_THREAD), Sense::click());
                        let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
                        if selected || hover > 0.0 {
                            ui.painter().rect_filled(rect.shrink2(vec2(0.0, 1.0)), CONTROL_RADIUS, if selected { crate::tema::papeis_lateral().selecao } else { PAPER.gamma_multiply(0.06 * hover) });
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
                            let mut name = thread.title.clone();
                            while name.chars().count() > 4 && ui.painter().layout_no_wrap(name.clone(), FontId::proportional(tipo::CORPO), PAPER).size().x > max {
                                name = format!("{}…", name.chars().take(name.chars().count().saturating_sub(3)).collect::<String>().trim_end());
                            }
                            let font = if status == Status::Unread { font(tipo::CORPO, "dm-bold") } else { FontId::proportional(tipo::CORPO) };
                            ui.painter().text(pos2(text_x, rect.top() + 16.0), Align2::LEFT_CENTER, name, font, PAPER);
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
                        if let Some(label) = status.label() {
                            part(ui, &mut x, label, status_color(status).unwrap_or(SIDE_MUTED));
                        }
                        if let Some(age) = logica::age_label(now_ms, &thread.updated) {
                            part(ui, &mut x, &age, SIDE_MUTED);
                        }
                        if thread.adds + thread.dels > 0 {
                            if x > text_x {
                                x = ui.painter().text(pos2(x + 5.0, y), Align2::LEFT_CENTER, "·", FontId::proportional(tipo::META), SIDE_MUTED).right() + 5.0;
                            }
                            let add = ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, format!("+{}", thread.adds), FontId::monospace(tipo::META), crate::tema::papeis_lateral().sucesso);
                            ui.painter().text(pos2(add.right() + 6.0, y), Align2::LEFT_CENTER, format!("−{}", thread.dels), FontId::monospace(tipo::META), crate::tema::papeis_lateral().perigo);
                        } else {
                            part(ui, &mut x, thread.target.label(), SIDE_MUTED);
                        }
                        let dot = pos2(rect.right() - 12.0, rect.center().y);
                        let row_hover = response.hovered() && !editing;
                        if row_hover {
                            // Ações no hover (como o t3code): fixar e arquivar, no lugar da bolinha de estado.
                            let size = Vec2::splat(20.0);
                            let archive = Rect::from_center_size(pos2(rect.right() - 16.0, rect.top() + 17.0), size);
                            let pin = Rect::from_center_size(pos2(rect.right() - 40.0, rect.top() + 17.0), size);
                            let (pin_hit, archive_hit) = (
                                ui.interact(pin, response.id.with("fixar"), Sense::click()),
                                ui.interact(archive, response.id.with("arquivar"), Sense::click()),
                            );
                            let glow = |hit: &egui::Response, on: bool| if hit.hovered() || on { PAPER } else { PALE };
                            icon(ui.painter(), pin.shrink(3.0), Icon::Pin, glow(&pin_hit, thread.pinned));
                            icon(ui.painter(), archive.shrink(3.0), Icon::Archive, glow(&archive_hit, false));
                            if labeled(pin_hit, if thread.pinned { "Desafixar" } else { "Fixar" }).clicked() {
                                mark = Some((thread.id.clone(), if thread.pinned { "desafixar" } else { "fixar" }));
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
                            } else if status == Status::Approval {
                                ui.painter().circle_stroke(dot, 5.0, Stroke::new(2.0_f32, color));
                            } else if !row_hover {
                                ui.painter().circle_filled(dot, 4.0, color);
                            }
                        }
                        let response = labeled(response, &thread.title);
                        if response.hovered() && ui.input(|i| i.raw.dropped_files.iter().any(|f| f.path.is_some())) {
                            soltura = Some(thread.id.clone());
                        }
                        if !editing && response.clicked() && mark.is_none() {
                            action = Some(Action::OpenThread(thread.id.clone()));
                        }
                        let id = thread.id.clone();
                        let (pinned, busy) = (thread.pinned, running);
                        super::atalhos::abrir_menu_pedido(ui.ctx(), &response, &id);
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
        // Rodapé: atalhos para as outras áreas e o estado ao vivo.
        let width = ui.available_width();
        let (line, _) = ui.allocate_exact_size(vec2(width, 9.0), Sense::hover());
        ui.painter().line_segment([pos2(line.left() + 4.0, line.center().y), pos2(line.right() - 4.0, line.center().y)], Stroke::new(1.0_f32, PALE.gamma_multiply(0.25)));
        // Itens do rodapé no desenho do `SidebarMenuButton` do t3code: 32 px, ícone de 16 e texto de 14 px (antes 15 px,
        // maior que o título das threads logo acima).
        for (which, label, overlay) in [(Icon::Gear, "Automações", super::agentico::Overlay::Automacao), (Icon::Bars, "Uso", super::agentico::Overlay::Uso)] {
            let (rect, response) = ui.allocate_exact_size(vec2(width, altura::PADRAO), Sense::click());
            let on = self.ag.overlay == Some(overlay);
            let hover = motion::toggle(ui.ctx(), response.id.with("h"), response.hovered(), estado::TRANSICAO);
            ui.painter().rect_filled(rect, CONTROL_RADIUS, if on { crate::tema::papeis_lateral().selecao } else { PAPER.gamma_multiply(0.07 * hover) });
            icon(ui.painter(), Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(icone::PADRAO - 1.0)), which, PALE);
            ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(tipo::CORPO), PAPER);
            if labeled(response, label).clicked() {
                self.open_overlay(ui.ctx(), overlay);
            }
        }
        let (rect, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
        let live = self.fontes.is_some();
        ui.painter().circle_filled(pos2(rect.left() + 16.0, rect.center().y), 3.5, if live { crate::tema::papeis_lateral().destaque } else { SIDE_MUTED });
        let text = match &self.fontes {
            Some(f) => format!("ao vivo · {} bots · {} rotinas ativas", f.bots.len(), f.routines.iter().filter(|r| r.active).count()),
            None => "lendo o ecossistema…".into(),
        };
        ui.painter().text(pos2(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(tipo::META), SIDE_MUTED);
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
            self.compositor_limpar_fila(&id);
            self.threads.retain(|t| t.id != id);
            if self.current.as_deref() == Some(id.as_str()) {
                self.current = None;
            }
            self.save_threads();
        }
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
