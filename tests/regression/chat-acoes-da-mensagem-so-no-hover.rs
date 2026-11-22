//! Regressão v0.1.5: a hora e o "Editar" do pedido ficavam sempre à vista; no t3code só aparecem com o mouse sobre a mensagem.

use super::{lembrar, revelar};
use eframe::egui::{self, Event, Pos2, Rect, vec2};

/// Roda um quadro com o ponteiro em `ponteiro` e devolve o que `revelar` diz para `chave`.
fn quadro(ctx: &egui::Context, ponteiro: Pos2, chave: &str, onde_esta: Rect, sempre: bool) -> f32 {
    let mut visivel = -1.0;
    let entrada = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
        events: vec![Event::PointerMoved(ponteiro)],
        ..Default::default()
    };
    let _ = ctx.run(entrada, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            lembrar(ui, chave, onde_esta);
            visivel = revelar(ui, chave, sempre);
        });
    });
    visivel
}

#[test]
fn acoes_escondidas_com_o_mouse_fora_e_visiveis_com_o_mouse_dentro() {
    let mensagem = Rect::from_min_size(Pos2::new(100.0, 100.0), vec2(400.0, 80.0));
    let fora = Pos2::new(700.0, 500.0);
    let dentro = Pos2::new(300.0, 140.0);

    let ctx = egui::Context::default();
    assert_eq!(quadro(&ctx, fora, "a#1", mensagem, false), 0.0, "mouse fora: ações escondidas");
    let ctx = egui::Context::default();
    assert_eq!(quadro(&ctx, dentro, "a#2", mensagem, false), 1.0, "mouse sobre a mensagem: ações à vista");
    let ctx = egui::Context::default();
    assert_eq!(quadro(&ctx, fora, "a#3", mensagem, true), 1.0, "a última resposta mantém as ações à vista");
}
