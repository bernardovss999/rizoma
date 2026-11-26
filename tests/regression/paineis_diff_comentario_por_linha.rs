// Comentário de revisão por linha: clicar numa linha do diff a escolhe, Shift+clique estende a faixa, e a faixa vira o trecho do comentário.
use crate::desktop::commits::{escolher_linha, linhas_do_arquivo, linhas_escolhidas, limpar_linhas};
use eframe::egui;
use egui_kittest::Harness;

const DIFF: &str = "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1,3 +1,4 @@\n um\n dois\n+tres\n quatro\n";

#[test]
fn faixa_cresce_com_shift_e_troca_de_arquivo() {
    let ctx = egui::Context::default();
    assert_eq!(linhas_escolhidas(&ctx, "a.txt"), None);
    escolher_linha(&ctx, "a.txt", 3, false);
    escolher_linha(&ctx, "a.txt", 1, true);
    assert_eq!(linhas_escolhidas(&ctx, "a.txt"), Some((1, 3)));
    assert_eq!(linhas_escolhidas(&ctx, "b.txt"), None, "a faixa é de um arquivo só");
    escolher_linha(&ctx, "b.txt", 5, true);
    assert_eq!(linhas_escolhidas(&ctx, "b.txt"), Some((5, 5)));
    limpar_linhas(&ctx);
    assert_eq!(linhas_escolhidas(&ctx, "b.txt"), None);
}

#[test]
fn clique_real_na_linha_do_diff_escolhe_a_linha() {
    let files = crate::t3::diff::parse_all(DIFF);
    let mut h = Harness::new_ui(move |ui| {
        if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
            crate::desktop::install_fonts(ui.ctx());
            return;
        }
        linhas_do_arquivo(ui, &files.files[0], "teste-diff", 100);
    });
    h.run();
    // A 1ª faixa é o cabeçalho do trecho (24 px); v0.2.2: as linhas passaram de 20 para 24 px (mais perto do vídeo):
    // a 3ª linha (+tres) começa em 24 + 2*24.
    let pos = egui::pos2(200.0, 24.0 + 2.0 * 24.0 + 10.0);
    h.input_mut().events.push(egui::Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.run_steps(1);
    }
    h.run_steps(2);
    assert_eq!(linhas_escolhidas(&h.ctx, "a.txt"), Some((3, 3)));
}
