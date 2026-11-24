// Diff: até 3000 linhas eram medidas e pintadas a cada quadro, e o corte em 3000 não avisava quantas ficaram de fora.
use crate::desktop::commits::{LINHAS_DESENHADAS, linhas_do_arquivo};
use egui_kittest::{Harness, kittest::Queryable};
use eframe::egui;
use std::sync::atomic::Ordering;

fn diff_de(linhas: usize) -> crate::t3::diff::FileDiff {
    let mut texto = String::from("diff --git a/grande.txt b/grande.txt\n--- a/grande.txt\n+++ b/grande.txt\n");
    texto.push_str(&format!("@@ -1,{linhas} +1,{linhas} @@\n"));
    for i in 0..linhas {
        texto.push_str(&format!("+linha {i}\n"));
    }
    crate::t3::diff::parse_all(&texto).files.first().cloned().expect("um arquivo")
}

#[test]
fn so_as_linhas_a_vista_sao_pintadas_e_o_aviso_conta_as_ocultas() {
    let arquivo = diff_de(2500);
    let mut h = Harness::builder().with_size(egui::vec2(900.0, 600.0)).build_ui(move |ui| {
        linhas_do_arquivo(ui, &arquivo, "teste-diff-longo", 2000);
    });
    h.run_steps(3);
    let desenhadas = LINHAS_DESENHADAS.load(Ordering::Relaxed);
    assert!(desenhadas > 0 && desenhadas < 200, "só as linhas à vista: {desenhadas}");
    h.get_by_label_contains("500 ocultas");
}
