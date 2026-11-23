// A linha de autor de comentário/revisão do PR é um título (nível 3) para o leitor de tela (T3 #39648).
use crate::desktop::linha_de_autor;
use eframe::egui::{accesskit::Role, RichText};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

#[test]
fn linha_de_autor_tem_papel_de_titulo() {
    let h = Harness::new_ui(|ui| {
        linha_de_autor(ui, RichText::new("ana comentou · 2026-11-20"));
        ui.label("O corpo do comentário.");
    });
    let autor = h.get_by_label("ana comentou · 2026-11-20");
    assert_eq!(autor.accesskit_node().role(), Role::Heading);
    assert_ne!(h.get_by_label("O corpo do comentário.").accesskit_node().role(), Role::Heading);
}
