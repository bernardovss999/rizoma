//! Matriz em grade e somatório com limites empilhados. O resto continua na linha Unicode.

use super::*;
use crate::t3::polimento::formula;

pub(in crate::desktop) fn tentar(ui: &mut Ui, tex: &str) -> bool {
    if let Some(m) = formula::matriz(tex) {
        quadro(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if !m.abre.is_empty() {
                    ui.label(RichText::new(m.abre).size(22.0).color(c_ink()));
                }
                egui::Grid::new(ui.next_auto_id()).spacing(vec2(14.0, 4.0)).show(ui, |ui| {
                    for linha in &m.linhas {
                        for celula in linha {
                            ui.label(RichText::new(celula).size(16.0).color(c_ink()));
                        }
                        ui.end_row();
                    }
                });
                if !m.fecha.is_empty() {
                    ui.label(RichText::new(m.fecha).size(22.0).color(c_ink()));
                }
            });
        });
        return true;
    }
    if let Some(s) = formula::somatorio(tex) {
        quadro(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if !s.antes.is_empty() {
                    ui.label(RichText::new(&s.antes).size(16.0).color(c_ink()));
                }
                let superior: &str = if s.superior.is_empty() { " " } else { &s.superior };
                let inferior: &str = if s.inferior.is_empty() { " " } else { &s.inferior };
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.with_layout(Layout::top_down(Align::Center), |ui| {
                        ui.label(RichText::new(superior).size(12.0).color(c_ink()));
                        ui.label(RichText::new("∑").size(22.0).color(c_ink()));
                        ui.label(RichText::new(inferior).size(12.0).color(c_ink()));
                    });
                });
                if !s.depois.is_empty() {
                    ui.label(RichText::new(&s.depois).size(16.0).color(c_ink()));
                }
            });
        });
        return true;
    }
    false
}

fn quadro(ui: &mut Ui, corpo: impl FnOnce(&mut Ui)) {
    Frame::new().fill(crate::tema::c_md().formula_bg).corner_radius(8).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::ScrollArea::horizontal().id_salt(ui.next_auto_id()).show(ui, |ui| corpo(ui));
    });
}
