//! Memória: o vault do Obsidian e o AI Memory numa tela só.
//!
//! Uma busca procura nas duas memórias ao mesmo tempo (texto das notas do vault e o projeto escolhido do
//! AI Memory) e mostra os resultados juntos, cada um com a origem. Embaixo, as notas do vault organizadas por
//! área, classe, tipo, tag e mês, e os projetos do AI Memory. A organização é só da tela: nada no vault muda.

use super::*;
use crate::acervo::{area_name, counts, grouped, human_size, kind_name};

fn group_label(group: Group, key: &str) -> String {
    match group {
        Group::Folder => {
            let (top, rest) = key.split_once('/').unwrap_or((key, ""));
            if rest.is_empty() { area_name(top).to_owned() } else { format!("{} / {rest}", area_name(top)) }
        }
        Group::Kind => kind_name(key).to_owned(),
        Group::Type | Group::Tag => key.to_owned(),
        Group::Month => {
            let months = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
            match key.split_once('-') {
                Some((y, m)) => m.parse::<usize>().ok().and_then(|m| months.get(m.wrapping_sub(1))).map(|m| format!("{m} de {y}")).unwrap_or(key.to_owned()),
                None => key.to_owned(),
            }
        }
    }
}

fn ficha() -> Hit {
    Hit {
        title: "Ficha do projeto".into(),
        path: "notes/projeto.md".into(),
        kind: String::new(),
        start: None,
        end: None,
        text: String::new(),
    }
}

impl Desktop {
    pub(super) fn memoria_page(&mut self, ui: &mut Ui) {
        let notes = self.acervo.as_ref().map(Vec::len).unwrap_or(0);
        let subtitle = format!(
            "{notes} notas do Obsidian e {} projetos do AI Memory num lugar só. Uma busca procura nos dois.",
            self.projects.len()
        );
        masthead(ui, "Memória", "Obsidian + AI Memory", &subtitle, 0);
        content(ui, |ui| {
            self.memoria_bar(ui);
            ui.add_space(8.0);
            let docs = self.acervo.clone();
            if docs.is_none() {
                if self.acervo_error.is_empty() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Lendo o índice do vault…");
                    });
                } else {
                    ui.label(RichText::new(&self.acervo_error).color(CORAL));
                }
            }
            let docs = docs.unwrap_or_default();
            let width = ui.available_width();
            let left = 280.0;
            let preview = self.selected.is_some();
            let right = if preview { (width * 0.34).clamp(320.0, 470.0) } else { 0.0 };
            let middle = width - left - right - if preview { 36.0 } else { 18.0 };
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(left);
                    self.memoria_projects(ui);
                    ui.add_space(8.0);
                    self.memoria_filters(ui, &docs);
                });
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.set_width(middle);
                    self.memoria_hits(ui);
                    self.relevance_card(ui);
                    self.memoria_groups(ui, &docs);
                });
                if preview {
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.set_width(right);
                        if let Some(selected) = self.selected.clone() {
                            ui.horizontal(|ui| {
                                ui.label(display("Prévia", 22.0, INK));
                                origin_tag(ui, &selected.source);
                                if small_btn(ui, "Fechar").clicked() {
                                    self.selected = None;
                                }
                            });
                            self.preview(ui, selected);
                        }
                    });
                }
            });
        });
    }

    /// A busca única e as ações do AI Memory.
    fn memoria_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.query).margin(Margin::symmetric(10, 7))
                    .hint_text("Buscar nas notas e nas memórias…")
                    .desired_width((ui.available_width() - 560.0).max(220.0)),
            );
            if edit.changed() {
                self.acervo_filter.text = self.query.clone();
                self.acervo_show = 40;
            }
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if primary(ui, "Buscar").clicked() || enter {
                let query = self.query.clone();
                self.search(ui.ctx(), query);
            }
            for (scope, label) in [(0, "Tudo"), (1, "Obsidian"), (2, "AI Memory")] {
                if chip(ui, label, self.mem_scope == scope).clicked() {
                    self.mem_scope = scope;
                }
            }
            live_badge(ui, self);
        });
        ui.label(
            RichText::new("Enquanto você digita, a lista abaixo filtra por título e caminho. Buscar procura dentro do texto das notas e das memórias do projeto escolhido.")
                .size(12.5)
                .color(MUTED),
        );
    }

    /// Os projetos do AI Memory: escolher, abrir a ficha, guardar uma memória, criar um projeto.
    fn memoria_projects(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.label(bold(format!("Projetos do AI Memory · {}", self.projects.len()), 16.0, INK));
            let mut open = None;
            egui::ScrollArea::vertical().id_salt("mem-projetos").max_height(210.0).show(ui, |ui| {
                for project in self.projects.clone() {
                    let on = self.project == project.id;
                    let response = ui
                        .selectable_label(on, bold(&project.title, 13.5, INK))
                        .on_hover_text(format!("local/{} · {}", project.id, project.origins.join(" / ")));
                    if response.clicked() {
                        self.project = project.id.clone();
                    }
                    if response.double_clicked() {
                        open = Some(project.id.clone());
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if small_btn(ui, "Ficha do projeto").clicked() {
                    open = Some(self.project.clone());
                }
                if small_btn(ui, "+ Memória").on_hover_text("Guardar uma memória no projeto escolhido.").clicked() {
                    self.draft = Some(Draft { memory: true, ..Default::default() });
                }
                if small_btn(ui, "+ Projeto").clicked() {
                    self.new_project = Some(ProjectDraft::default());
                }
                if small_btn(ui, "+ Nota no Obsidian").on_hover_text("Cria uma nota nova no inbox do vault.").clicked() {
                    self.draft = Some(Draft::default());
                }
            });
            if let Some(project) = open {
                self.read(ui.ctx(), Source::Memory(project), ficha());
            }
        });
    }

    fn memoria_filters(&mut self, ui: &mut Ui, docs: &[Doc]) {
        card(ui, |ui| {
            ui.label(bold("Notas do Obsidian", 16.0, INK));
            if chip(ui, "Só notas autorais", self.acervo_filter.only_notes)
                .on_hover_text("Esconde registros de sessão e fontes importadas, que são a maior parte do vault.")
                .clicked()
            {
                self.acervo_filter.only_notes = !self.acervo_filter.only_notes;
                self.acervo_show = 40;
            }
            ui.add_space(4.0);
            ui.label(bold("Áreas", 14.0, MUTED));
            let base = Filter { top: None, ..self.acervo_filter.clone() };
            let mut areas = counts(docs.iter().filter(|d| base.accepts(d)), |d| vec![d.top().to_owned()]);
            let total: usize = areas.iter().map(|a| a.1).sum();
            areas.sort_by(|a, b| a.0.cmp(&b.0));
            if ui.selectable_label(self.acervo_filter.top.is_none(), format!("Todas · {total}")).clicked() {
                self.acervo_filter.top = None;
            }
            for (top, count) in areas {
                let on = self.acervo_filter.top.as_deref() == Some(top.as_str());
                if ui.selectable_label(on, format!("{} · {count}", area_name(&top))).on_hover_text(&top).clicked() {
                    self.acervo_filter.top = if on { None } else { Some(top) };
                    self.acervo_show = 40;
                }
            }
            ui.add_space(4.0);
            ui.label(bold("Classes", 14.0, MUTED));
            let base = Filter { kind: None, ..self.acervo_filter.clone() };
            for (kind, count) in counts(docs.iter().filter(|d| base.accepts(d)), |d| vec![d.kind.clone()]) {
                let on = self.acervo_filter.kind.as_deref() == Some(kind.as_str());
                if ui.selectable_label(on, format!("{} · {count}", kind_name(&kind))).clicked() {
                    self.acervo_filter.kind = if on { None } else { Some(kind) };
                    self.acervo_show = 40;
                }
            }
            ui.add_space(4.0);
            ui.label(bold("Tags mais usadas", 14.0, MUTED));
            let base = Filter { tag: None, ..self.acervo_filter.clone() };
            let tags = counts(docs.iter().filter(|d| base.accepts(d)), |d| d.tags.clone());
            ui.horizontal_wrapped(|ui| {
                for (tag_name, count) in tags.into_iter().take(24) {
                    let on = self.acervo_filter.tag.as_deref() == Some(tag_name.as_str());
                    if ui.selectable_label(on, format!("#{tag_name} {count}")).clicked() {
                        self.acervo_filter.tag = if on { None } else { Some(tag_name) };
                        self.acervo_show = 40;
                    }
                }
            });
            let clean = Filter { only_notes: self.acervo_filter.only_notes, text: self.acervo_filter.text.clone(), ..Default::default() };
            if self.acervo_filter != clean && small_btn(ui, "Limpar filtros").clicked() {
                self.acervo_filter = clean;
            }
        });
    }

    /// Os resultados da busca nas duas memórias, juntos, cada um com a origem.
    fn memoria_hits(&mut self, ui: &mut Ui) {
        let Some(hits) = self.hits.clone() else {
            return;
        };
        card(ui, |ui| {
            let vault = hits.iter().filter(|(s, _)| matches!(s, Source::Vault)).count();
            ui.horizontal(|ui| {
                ui.label(bold(format!("Resultados · {} no Obsidian · {} no AI Memory", vault, hits.len() - vault), 16.0, INK));
                if small_btn(ui, "Fechar").clicked() {
                    self.hits = None;
                }
            });
            if hits.is_empty() {
                ui.label(RichText::new("Nada com essas palavras nas duas memórias.").color(MUTED));
            }
            let since = self.hits_at;
            egui::ScrollArea::vertical().id_salt("mem-resultados").max_height(330.0).show(ui, |ui| {
                for (index, (source, hit)) in hits.into_iter().enumerate() {
                    reveal(ui, index, since, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            origin_tag(ui, &source);
                            if ui.link(bold(&hit.title, 14.5, INK)).clicked() {
                                self.read(ui.ctx(), source.clone(), hit.clone());
                            }
                            let lines = match (hit.start, hit.end) {
                                (Some(a), Some(b)) => format!(" · linhas {a}–{b}"),
                                _ => String::new(),
                            };
                            ui.label(RichText::new(format!("{}{lines}", hit.path)).size(12.0).color(MUTED));
                        });
                    });
                }
            });
        });
        ui.add_space(6.0);
    }

    fn memoria_groups(&mut self, ui: &mut Ui, docs: &[Doc]) {
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Organizar por", 14.0, MUTED));
            for (group, label) in [
                (Group::Folder, "Pasta"),
                (Group::Kind, "Classe"),
                (Group::Type, "Tipo"),
                (Group::Tag, "Tag"),
                (Group::Month, "Mês"),
            ] {
                if chip(ui, label, self.acervo_group == group).clicked() {
                    self.acervo_group = group;
                    self.acervo_show = 40;
                }
            }
        });
        let groups = grouped(docs, &self.acervo_filter, self.acervo_group);
        let shown: usize = docs.iter().filter(|d| self.acervo_filter.accepts(d)).count();
        ui.label(RichText::new(format!("{shown} notas no recorte · {} grupos", groups.len())).size(13.0).color(MUTED));
        ui.add_space(4.0);
        let group = self.acervo_group;
        let limit = self.acervo_show;
        let mut open = None;
        let mut more = false;
        for (index, (key, items)) in groups.iter().enumerate().take(80) {
            egui::CollapsingHeader::new(bold(format!("{}  ·  {}", group_label(group, key), items.len()), 15.0, INK))
                .id_salt(("acervo-grupo", group as u8, key))
                .default_open(index < 2)
                .show(ui, |ui| {
                    for doc in items.iter().take(limit) {
                        Frame::new().inner_margin(Margin::symmetric(6, 3)).show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let title = if doc.title.is_empty() { doc.name() } else { &doc.title };
                                if ui.link(bold(title, 14.0, INK)).on_hover_text(&doc.path).clicked() {
                                    open = Some(doc.path.clone());
                                }
                                ui.label(RichText::new(format!("{} · {}", doc.date(), human_size(doc.size))).size(12.0).color(MUTED));
                                if !doc.note_type.is_empty() {
                                    tag(ui, &doc.note_type, PALE.gamma_multiply(0.6), INK);
                                }
                                if !doc.status.is_empty() {
                                    tag(ui, &doc.status, MINT.gamma_multiply(0.35), INK);
                                }
                                for t in doc.tags.iter().take(4) {
                                    ui.label(RichText::new(format!("#{t}")).size(12.0).color(TEAL));
                                }
                            });
                            if group != Group::Folder {
                                ui.label(RichText::new(doc.folder()).size(11.5).color(MUTED));
                            }
                        });
                    }
                    if items.len() > limit && small_btn(ui, format!("Mostrar mais ({} restantes)", items.len() - limit)).clicked() {
                        more = true;
                    }
                });
        }
        if groups.len() > 80 {
            ui.label(RichText::new(format!("Mais {} grupos. Use os filtros para reduzir.", groups.len() - 80)).size(12.5).color(MUTED));
        }
        if more {
            self.acervo_show += 60;
        }
        if let Some(path) = open {
            self.read_vault_path(ui.ctx(), path);
        }
    }
}

/// De qual memória veio: Obsidian ou AI Memory.
fn origin_tag(ui: &mut Ui, source: &Source) {
    match source {
        Source::Vault => tag(ui, "Obsidian", Color32::from_rgb(226, 214, 245), INK),
        Source::Memory(_) => tag(ui, "AI Memory", MINT.gamma_multiply(0.55), INK),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomes_dos_grupos_em_portugues() {
        assert_eq!(group_label(Group::Folder, "05-conhecimento/conceitos"), "Conhecimento / conceitos");
        assert_eq!(group_label(Group::Folder, "00-inbox"), "Entrada");
        assert_eq!(group_label(Group::Kind, "fonte-importada"), "Fontes importadas");
        assert_eq!(group_label(Group::Month, "2026-11"), "novembro de 2026");
        assert_eq!(group_label(Group::Tag, "rizoma"), "rizoma");
    }

    /// A busca única junta as duas memórias sem uma esconder a outra.
    #[test]
    fn resultados_das_duas_memorias_se_alternam() {
        let hit = |title: &str| Hit { title: title.into(), path: format!("{title}.md"), kind: String::new(), start: None, end: None, text: String::new() };
        let merged = merge_hits(vec![
            (Source::Vault, hit("v1")),
            (Source::Vault, hit("v2")),
            (Source::Vault, hit("v3")),
            (Source::Memory("rizoma".into()), hit("m1")),
        ]);
        let titles: Vec<&str> = merged.iter().map(|(_, h)| h.title.as_str()).collect();
        assert_eq!(titles, ["m1", "v1", "v2", "v3"], "a memória entra no topo e a ordem de cada fonte se mantém");
        assert!(merge_hits(Vec::new()).is_empty());
    }
}
