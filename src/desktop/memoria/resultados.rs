//! Os resultados das duas fontes juntos, cada um com o selo da origem.

use super::*;

impl Desktop {
    /// Resultados quando há busca; explicação, recentes e exploração quando não há.
    pub(in crate::desktop) fn memoria_body(&mut self, ui: &mut Ui, query: &str, docs: &[crate::acervo::Doc]) {
        if query.is_empty() {
            self.memoria_empty(ui, docs);
        } else {
            self.memoria_results(ui, query);
        }
        ui.add_space(10.0);
        self.memoria_explore(ui, docs);
    }

    pub(in crate::desktop) fn memoria_results(&mut self, ui: &mut Ui, query: &str) {
        let found = self.live_found(query);
        let rows = build_rows(found.as_deref().unwrap_or(&[]), self.hits.as_deref().unwrap_or(&[]), self.mem_scope, 2 * PER_SOURCE);
        let loading = self.pending.is_some();
        ui.horizontal_wrapped(|ui| {
            if rows.is_empty() {
                ui.label(bold("Nenhum resultado", 16.0, c_ink()));
            } else {
                let vault = rows.iter().filter(|r| r.origin == Origin::Obsidian).count();
                ui.label(bold(format!("{} resultados · {vault} no Obsidian · {} no AI Memory", rows.len(), rows.len() - vault), 15.0, c_ink()));
            }
            if loading {
                ui.spinner();
            }
            if small_btn(ui, "Limpar busca").clicked() {
                self.query.clear();
                self.acervo_filter.text.clear();
                self.hits = None;
            }
        });
        ui.add_space(4.0);
        if found.is_none() && rows.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(RichText::new("Montando o índice das notas. Os resultados aparecem em instantes; Enter busca já.").color(c_muted()));
            });
            return;
        }
        if rows.is_empty() {
            let hint = match self.mem_scope {
                1 | 2 => "Nada nessa fonte. Tente “Obsidian e AI Memory”, menos palavras ou outra grafia.",
                _ => "Nenhuma nota tem essas palavras. Tente menos palavras ou um sinônimo. Acentos e plural não importam.",
            };
            gravuras::vazio(ui, gravuras::Placa::Olhos, RichText::new(hint).color(c_muted()));
            return;
        }
        let since = self.hits_at;
        let open = self.selected.as_ref().map(|s| (matches!(s.source, Source::Vault), s.note.path.clone()));
        let mut clicked = None;
        for (index, row) in rows.iter().enumerate() {
            reveal(ui, index, since, |ui| {
                let on = open.as_ref().is_some_and(|(vault, path)| *vault == (row.origin == Origin::Obsidian) && *path == row.path);
                if self.memoria_row(ui, index, row, on) {
                    clicked = Some(row.clone());
                }
            });
        }
        if let Some(row) = clicked {
            self.open_row(ui.ctx(), &row);
        }
    }

    /// Uma linha de resultado. Devolve se foi clicada.
    pub(in crate::desktop) fn memoria_row(&self, ui: &mut Ui, index: usize, row: &Row, selected: bool) -> bool {
        let frame = Frame::new()
            .fill(if selected { c_selecao() } else { c_card() })
            .stroke(Stroke::new(1.0_f32, if selected { c_foco() } else { c_line() }))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let source = match row.origin {
                        Origin::Obsidian => Source::Vault,
                        Origin::Memory => Source::Memory(String::new()),
                    };
                    origin_tag(ui, &source);
                    if let Some(project) = &row.project {
                        let title = self.projects.iter().find(|p| p.id == *project).map(|p| p.title.clone()).unwrap_or_else(|| project.clone());
                        ui.label(RichText::new(title).size(12.5).color(c_destaque_texto()));
                    }
                    ui.add(egui::Label::new(RichText::new(&row.path).size(12.0).color(c_muted())).truncate());
                });
                ui.add(egui::Label::new(bold(&row.title, 15.5, c_ink())).truncate());
                if !row.snippet.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&row.snippet).size(13.0).color(c_muted())).truncate());
                }
            });
        let response = ui.interact(frame.response.rect, ui.id().with(("mem-linha", index)), Sense::click());
        ui.add_space(4.0);
        response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// Abre a nota do resultado ao lado (leitura em segundo plano).
    pub(in crate::desktop) fn open_row(&mut self, ctx: &egui::Context, row: &Row) {
        let source = match row.origin {
            Origin::Obsidian => Source::Vault,
            Origin::Memory => Source::Memory(row.project.clone().unwrap_or_else(|| self.project.clone())),
        };
        let hit = Hit { title: row.title.clone(), path: row.path.clone(), kind: String::new(), start: None, end: None, text: String::new() };
        self.read(ctx, source, hit);
    }
}
