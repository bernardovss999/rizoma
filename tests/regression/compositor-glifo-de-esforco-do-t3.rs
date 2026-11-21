//! Regressão do compositor (clone do T3): o glifo de esforço usava barras de 4 px em verde-água numa caixa de 18; o
//! `EffortGlyph` do T3 tem barras de 2 px a cada 4, a mais alta com 12 px, na tinta do texto (as vazias a 40%).

use super::*;

#[test]
fn regressao_compositor_glifo_de_esforco_tem_barras_de_2_px_e_a_maior_com_12() {
    let ctx = egui::Context::default();
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), ..Default::default() };
    let niveis: Vec<String> = ["low", "medium", "high"].iter().map(|s| s.to_string()).collect();
    let saida = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| effort_bars(ui, &niveis, Some("medium")));
    });
    let barras: Vec<Rect> = saida
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Rect(r) if r.fill != Color32::TRANSPARENT && r.rect.width() < 6.0 => Some(r.rect),
            _ => None,
        })
        .collect();
    assert_eq!(barras.len(), 3, "uma barra por nível");
    assert!(barras.iter().all(|r| (r.width() - 2.0).abs() < 0.01), "barras de 2 px: {barras:?}");
    let maior = barras.iter().map(|r| r.height()).fold(0.0, f32::max);
    assert!((maior - 12.0).abs() < 0.01, "a barra mais alta tem 12 px, não {maior}");
    assert!((barras[1].left() - barras[0].left() - 4.0).abs() < 0.01, "uma barra a cada 4 px");
}
