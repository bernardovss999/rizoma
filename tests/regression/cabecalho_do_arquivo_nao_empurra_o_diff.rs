// O cabeçalho do arquivo no diff ocupa só a sua linha; antes ele se centrava na altura livre e jogava as linhas para o fim do painel.
use crate::desktop::*;
use eframe::egui::{self, vec2};

#[test]
fn cabecalho_ocupa_uma_linha() {
    let ctx = egui::Context::default();
    crate::desktop::install_fonts(&ctx);
    let file = crate::t3::diff::parse_all("diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,1 +1,1 @@\n-a\n+b\n").files[0].clone();
    let mut altura = 0.0;
    let _ = ctx.run(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 1200.0))), ..Default::default() }, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let topo = ui.cursor().top();
            crate::desktop::commits::cabecalho_do_arquivo(ui, &file);
            altura = ui.cursor().top() - topo;
        });
    });
    assert!(altura < 80.0, "o cabeçalho tomou {altura} px da altura livre");
}
