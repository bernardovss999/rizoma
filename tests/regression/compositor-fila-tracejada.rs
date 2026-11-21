//! Regressão do compositor (clone do T3): a fila de mensagens era um cartão menta com borda sólida; o balão da fila do
//! T3 é sem preenchimento, com contorno tracejado de cantos redondos.

use super::*;

#[test]
fn regressao_compositor_contorno_do_balao_fecha_e_fica_dentro_do_retangulo() {
    let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 60.0));
    let pontos = pontos_do_contorno(rect, 16.0);
    assert_eq!(pontos.first(), pontos.last(), "o contorno fecha");
    assert!(pontos.iter().all(|p| rect.expand(0.01).contains(*p)), "nenhum ponto sai do balão");
    assert!(pontos.iter().any(|p| (p.x - rect.right()).abs() < 0.01) && pontos.iter().any(|p| (p.y - rect.top()).abs() < 0.01));
    // Com raio maior que a metade da altura, o canto se limita (pílula) em vez de se desfazer.
    let pilula = pontos_do_contorno(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 20.0)), 40.0);
    assert!(pilula.iter().all(|p| p.y >= -0.01 && p.y <= 20.01));
}

#[test]
fn regressao_compositor_contorno_tracejado_desenha_varios_tracos() {
    let ctx = egui::Context::default();
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), ..Default::default() };
    let saida = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            contorno_tracejado(ui.painter(), Rect::from_min_size(pos2(20.0, 20.0), vec2(300.0, 40.0)), 16.0, Stroke::new(1.0_f32, c_muted()));
        });
    });
    fn conta(s: &egui::Shape) -> usize {
        match s {
            egui::Shape::Vec(v) => v.iter().map(conta).sum(),
            egui::Shape::Path(_) | egui::Shape::LineSegment { .. } => 1,
            _ => 0,
        }
    }
    let tracos: usize = saida.shapes.iter().map(|c| conta(&c.shape)).sum();
    assert!(tracos > 1, "um contorno tracejado tem vários traços, não um único caminho contínuo ({tracos})");
}
