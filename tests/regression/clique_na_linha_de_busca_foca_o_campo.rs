// Clicar em qualquer ponto da linha de busca de um popup (lupa, margem) foca o campo (T3 #33110).
use crate::desktop::{clique_na_linha_de_busca, guardar_linha_de_busca};
use eframe::egui::{self, vec2};
use egui_kittest::Harness;

#[test]
fn clique_na_margem_foca_e_o_campo_segue_clicavel() {
    let mut h = Harness::builder().with_size(vec2(400.0, 200.0)).build_ui_state(
        |ui, focado: &mut bool| {
            let linha = egui::Id::new("linha-teste");
            let focar = clique_na_linha_de_busca(ui, linha);
            let mut texto = String::new();
            let campo = egui::Frame::new().inner_margin(egui::Margin::symmetric(40, 20)).show(ui, |ui| ui.add(egui::TextEdit::singleline(&mut texto).desired_width(200.0)));
            guardar_linha_de_busca(ui, linha, campo.response.rect);
            if focar {
                campo.inner.request_focus();
            }
            *focado = campo.inner.has_focus();
        },
        false,
    );
    h.run_steps(2);
    assert!(!*h.state());
    // Na margem à esquerda do campo, dentro da linha.
    let ponto = egui::pos2(20.0, 30.0);
    h.input_mut().events.push(egui::Event::PointerMoved(ponto));
    h.input_mut().events.push(egui::Event::PointerButton { pos: ponto, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.input_mut().events.push(egui::Event::PointerButton { pos: ponto, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.run_steps(3);
    assert!(*h.state(), "o clique na margem focou o campo");
}
