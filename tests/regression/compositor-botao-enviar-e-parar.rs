//! Regressão do compositor (clone do T3): o enviar desabilitado saía como círculo cinza de borda (`c_line`) em vez da
//! camada neutra `foreground/12`, e o parar usava o glifo cheio em vez do quadrado de 12 px com cantos de 1,5.

use super::*;

fn formas(f: impl FnOnce(&mut Ui)) -> Vec<egui::Shape> {
    fn achata(shape: egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(v) => v.into_iter().for_each(|s| achata(s, out)),
            outra => out.push(outra),
        }
    }
    let ctx = egui::Context::default();
    let mut f = Some(f);
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), ..Default::default() };
    let saida = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(f) = f.take() {
                f(ui);
            }
        });
    });
    let mut out = Vec::new();
    for clipped in saida.shapes {
        achata(clipped.shape, &mut out);
    }
    out
}

#[test]
fn regressao_compositor_enviar_desabilitado_e_a_camada_neutra() {
    let formas = formas(|ui| {
        round_button(ui, Icon::Send, 36.0, MINT, DEEP, false);
    });
    let neutro = camada(0.12, 1.0);
    assert!(
        formas.iter().any(|s| matches!(s, egui::Shape::Circle(c) if c.fill == neutro && (c.radius - 18.0).abs() < 0.01)),
        "o enviar desabilitado deve ser um círculo de 36 px na camada neutra `foreground/12`"
    );
}

#[test]
fn regressao_compositor_parar_e_um_quadrado_de_12_px() {
    let formas = formas(|ui| {
        round_button(ui, Icon::Stop, 36.0, CORAL, Color32::WHITE, true);
    });
    assert!(
        formas.iter().any(|s| matches!(s, egui::Shape::Rect(r) if (r.rect.width() - 12.0).abs() < 0.01 && (r.rect.height() - 12.0).abs() < 0.01 && r.fill == Color32::WHITE)),
        "o parar deve desenhar o quadrado branco de 12 px do T3"
    );
}

#[test]
fn regressao_compositor_clipe_de_anexo_e_fantasma_sem_circulo() {
    let formas = formas(|ui| {
        round_button(ui, Icon::Clip, altura::PADRAO, c_ink().gamma_multiply(0.06), c_ink(), true);
    });
    assert!(!formas.iter().any(|s| matches!(s, egui::Shape::Circle(_))), "o clipe é um controle fantasma quadrado, não um círculo preenchido");
}
