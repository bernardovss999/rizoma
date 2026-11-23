// A dica com o caminho do arquivo fica aberta quando o ponteiro entra nela, para selecionar o texto (T3 #24603).
use crate::desktop::dica_de_caminho;
use eframe::egui::{self, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

#[test]
fn dica_continua_aberta_com_o_ponteiro_em_cima_e_fecha_ao_sair() {
    let mut h = Harness::builder().with_size(vec2(600.0, 400.0)).build_ui(|ui| {
        ui.add_space(200.0);
        let r = ui.add(egui::Button::new("notes.md"));
        dica_de_caminho(r, "/tmp/project/docs/notes.md");
    });
    h.get_by_label("notes.md").hover();
    h.run_steps(40);
    let dica = h.get_by_label("/tmp/project/docs/notes.md").rect();
    h.input_mut().events.push(egui::Event::PointerMoved(dica.center()));
    h.run_steps(40);
    assert!(h.query_by_label("/tmp/project/docs/notes.md").is_some(), "a dica fechou com o ponteiro em cima");
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(580.0, 380.0)));
    h.run_steps(40);
    assert!(h.query_by_label("/tmp/project/docs/notes.md").is_none(), "a dica não fechou ao sair");
}
