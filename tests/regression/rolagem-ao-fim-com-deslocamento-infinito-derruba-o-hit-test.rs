//! Bug: ao chegar ao fim (conversa grudada no fim, "Rolar até o fim"), a rolagem suave forçava `f32::INFINITY` como deslocamento e a área desenhava um quadro com o topo em -inf; os retângulos viravam NaN e o `hit_test` do egui panicava (`Option::unwrap()` on None, hit_test.rs:365).

use super::*;
use eframe::egui::{self, Event, RawInput, Rect, ScrollArea, pos2, vec2};

#[test]
fn rolagem_grudada_no_fim_nunca_desenha_com_deslocamento_nao_finito() {
    let ctx = egui::Context::default();
    let tela = Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 300.0));
    let fps = 60.0_f64;
    let mut ruins = Vec::new();
    for n in 0..240usize {
        let t = n as f64 / fps;
        let linhas = 40;
        let cresceu = if n < 60 { 0.0 } else { 0.6 };
        // O ponteiro passeia pela área em todos os quadros, perto dos botões.
        let eventos = vec![Event::PointerMoved(pos2(20.0 + (n * 7 % 450) as f32, 20.0 + (n * 13 % 270) as f32))];
        ctx.run(RawInput { time: Some(t), screen_rect: Some(tela), predicted_dt: 1.0 / 60.0, events: eventos, ..Default::default() }, |ctx| {
            crate::motion::store(ctx, crate::motion::Motion { on: true, now: t, ..Default::default() });
            egui::CentralPanel::default().show(ctx, |ui| {
                ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).suave(ui, "teste-fim").show_viewport(ui, |ui, viewport| {
                    let topo = ui.max_rect().top();
                    if !topo.is_finite() || !viewport.min.y.is_finite() {
                        ruins.push((n, topo, viewport.min.y));
                    }
                    ui.add_space(cresceu);
                    for i in 0..linhas {
                        ui.horizontal_top(|ui| {
                            ui.add_space(((ui.available_width() - 200.0) / 2.0).max(0.0));
                            ui.vertical(|ui| {
                                ui.set_width(200.0);
                                let _ = ui.button(format!("botão {i}"));
                            });
                        });
                    }
                });
            });
        });
    }
    assert!(ruins.is_empty(), "quadros desenhados com deslocamento não finito (quadro, topo, viewport.y): {:?}", &ruins[..ruins.len().min(5)]);
}
