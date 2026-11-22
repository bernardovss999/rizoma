//! Regressão do compositor (clone do T3): a barra do contexto da thread tinha 8 px, cantos grossos e cor de destaque;
//! a linha de uso do T3 (`ThreadDetailsUsage`) usa 3 px, trilho cinza a 30% e preenchimento neutro.

use super::*;

#[test]
fn regressao_compositor_barra_de_contexto_tem_3_px_e_preenchimento_neutro() {
    let ctx = egui::Context::default();
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), ..Default::default() };
    let saida = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| context_bar(ui, 50_000, 200_000, "Opus"));
    });
    let barras: Vec<(Rect, Color32)> = saida
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Rect(r) if (r.rect.height() - 3.0).abs() < 0.01 => Some((r.rect, r.fill)),
            _ => None,
        })
        .collect();
    assert!(!barras.is_empty(), "a barra do contexto deve ter 3 px de altura");
    assert!(barras.iter().any(|(r, _)| r.width() >= 6.0), "o preenchimento nunca fica menor que 6 px");
    assert!(barras.iter().all(|(_, cor)| *cor != TEAL), "o preenchimento comum é neutro, só aviso e erro têm cor");
}
