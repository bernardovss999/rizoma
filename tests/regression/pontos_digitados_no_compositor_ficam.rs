// Uma sequência de pontos digitada no compositor fica inteira (T3 #40028: ligaduras sumiam com "....").
use crate::desktop::Desktop;
use eframe::egui::{self, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;

#[test]
fn reticencias_longas_continuam_no_texto_e_na_tela() {
    let mut h = Harness::builder().with_size(vec2(1200.0, 800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(3);
    let campo = h
        .query_all_by_role(egui::accesskit::Role::MultilineTextInput)
        .next()
        .expect("o compositor");
    campo.click();
    h.run_steps(2);
    for pedaco in ["espera", "...", "..", "...", " fim"] {
        h.input_mut().events.push(egui::Event::Text(pedaco.into()));
        h.run_steps(1);
    }
    h.run_steps(2);
    assert_eq!(h.state().composer, "espera........ fim");
    let mostrado = h.query_all_by_role(egui::accesskit::Role::MultilineTextInput).find_map(|n| n.accesskit_node().value().map(|v| v.to_string()));
    assert_eq!(mostrado.as_deref(), Some("espera........ fim"));
}
