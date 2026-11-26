//! Bug (v0.2.2, visto pelo Opus C no Resumo do PR): `visual::campo` alocava o retângulo inteiro e depois punha o
//! `TextEdit` num retângulo recuado 13 px; o `put` voltava o cursor para o fim do recuado, e numa linha horizontal o
//! próximo controle encostava (e cobria) a borda direita do campo.

use super::*;

#[test]
fn campo_numa_linha_nao_e_coberto_pelo_vizinho() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |_| {});
    let mut texto = String::new();
    let (mut campo_rect, mut vizinho) = (Rect::NOTHING, Rect::NOTHING);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let antes = ui.cursor().left();
                campo(ui, &mut texto, "Nova etiqueta", 200.0, false);
                campo_rect = Rect::from_min_size(pos2(antes, 0.0), vec2(200.0, 1.0));
                vizinho = botao_secundario_em(ui, None, "Adicionar etiqueta", 32.0).rect;
            });
        });
    });
    assert!(
        vizinho.left() >= campo_rect.right() + 7.5,
        "o botão depois do campo começa em {} e o campo termina em {}",
        vizinho.left(),
        campo_rect.right()
    );
}
