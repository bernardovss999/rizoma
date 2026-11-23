// A aba Arquivos mostra o RTF como documento (texto lido), não como código RTF cru (T3 openRtf).
use eframe::egui;
use egui_kittest::kittest::Queryable;

#[test]
fn rtf_aparece_como_documento() {
    let caminho = std::path::Path::new("C:/docs/Relatório.RTF");
    assert!(crate::desktop::previa_rtf::e_rtf(caminho));
    assert!(!crate::desktop::previa_rtf::e_rtf(std::path::Path::new("a.txt")));
    let bytes: &'static [u8] = br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}Primeira linha\par {\b Segunda} linha{\v oculto}}";
    let mut h = egui_kittest::Harness::new_ui(move |ui| {
        if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
            crate::desktop::install_fonts(ui.ctx());
            return;
        }
        crate::desktop::previa_rtf::desenhar(ui, bytes)
    });
    h.run();
    h.run();
    h.get_by_label_contains("Primeira linha");
    assert!(h.query_by_label_contains("Segunda linha").is_some(), "o negrito entra no mesmo documento");
    for cru in ["rtf1", "fonttbl", "oculto"] {
        assert!(h.query_by_label_contains(cru).is_none(), "{cru} não aparece");
    }
}

#[test]
fn rtf_quebrado_mostra_o_motivo() {
    let mut h = egui_kittest::Harness::new_ui(|ui| crate::desktop::previa_rtf::desenhar(ui, b"{\\rtf1 sem fim"));
    h.run();
    h.get_by_label("Este RTF está danificado.");
}
