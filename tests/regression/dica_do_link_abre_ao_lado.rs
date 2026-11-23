// T3 #41194 (`tooltip.browser.test.tsx`, "opens a shared tooltip in place the first time"): a dica do chip de arquivo
// da conversa aparece ao lado dele já no primeiro quadro em que existe, longe do canto da janela (nada desliza do 0,0).
use eframe::egui::{self, Rect, vec2};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn dica_do_chip_de_arquivo_abre_ao_lado_dele() {
    let mut h = Harness::builder().with_size(vec2(1000.0, 700.0)).build_ui(|ui| {
        if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
            crate::desktop::install_fonts(ui.ctx());
            return;
        }
        // Longe do canto em que uma dica sem posição ficaria.
        ui.add_space(240.0);
        ui.horizontal(|ui| {
            ui.add_space(320.0);
            ui.vertical(|ui| {
                ui.set_width(400.0);
                crate::desktop::inicio::markdown(ui, "Veja [src/main.rs:10](src/main.rs:10) agora.", &mut |_: &str| {});
            });
        });
    });
    h.run();
    h.run();
    let rects: Vec<(String, Rect)> = h.ctx.data(|d| d.get_temp(egui::Id::new("md-rects-vistos"))).unwrap_or_default();
    let chip = rects.iter().find(|(t, _)| t.contains("main.rs")).map(|(_, r)| *r).expect("chip do arquivo desenhado");
    h.input_mut().events.push(egui::Event::PointerMoved(chip.center()));
    for _ in 0..40 {
        h.run();
        if let Some(dica) = h.query_by_label("src/main.rs") {
            let r = dica.rect();
            assert!(r.min.x > 200.0 && r.min.y > 150.0, "a dica nasceu no canto: {r:?}");
            assert!((r.center().x - chip.center().x).abs() < 260.0 && (r.top() - chip.bottom()).abs() < 80.0, "longe do chip {chip:?}: {r:?}");
            return;
        }
    }
    panic!("a dica não apareceu");
}
