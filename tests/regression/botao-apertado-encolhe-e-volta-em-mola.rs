//! Motor de movimento (v0.1.6, campo de chat de referência): botão e pílula apertados encolhem para 0,98 e, soltos,
//! voltam na mola (passam um fio do tamanho e assentam). A área de clique não muda.

use super::*;
use eframe::egui::{self, PointerButton, Rect, Sense, vec2};
use egui_kittest::Harness;

#[test]
fn apertar_encolhe_para_0_98_e_volta_em_mola() {
    let mut h = Harness::builder().with_size(vec2(300.0, 200.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, desenho: &mut (Rect, Rect)| {
            crate::motion::store(ui.ctx(), crate::motion::Motion { on: true, now: ui.input(|i| i.time), ..Default::default() });
            let (rect, resposta) = ui.allocate_exact_size(vec2(120.0, 28.0), Sense::click());
            *desenho = (apertar(ui, &resposta, rect), resposta.rect);
        },
        (Rect::NOTHING, Rect::NOTHING),
    );
    h.step();
    let (cheio, alvo) = *h.state();
    let centro = alvo.center();
    h.input_mut().events.push(egui::Event::PointerMoved(centro));
    h.input_mut().events.push(egui::Event::PointerButton { pos: centro, button: PointerButton::Primary, pressed: true, modifiers: Default::default() });
    for _ in 0..12 {
        h.step();
    }
    let (apertado, alvo_apertado) = *h.state();
    assert!((apertado.width() / cheio.width() - APERTO).abs() < 1e-3, "apertado: {} de {}", apertado.width(), cheio.width());
    assert_eq!(apertado.center(), cheio.center(), "encolhe em volta do centro");
    assert_eq!(alvo_apertado, alvo, "a área de clique não muda");
    h.input_mut().events.push(egui::Event::PointerButton { pos: centro, button: PointerButton::Primary, pressed: false, modifiers: Default::default() });
    let mut maior = 0.0_f32;
    for _ in 0..40 {
        h.step();
        maior = maior.max(h.state().0.width() / cheio.width());
    }
    assert!(maior > 1.0 && maior < 1.005, "volta na mola, passando só um fio: {maior}");
    assert!((h.state().0.width() - cheio.width()).abs() < 1e-3, "e assenta no tamanho cheio");
}
