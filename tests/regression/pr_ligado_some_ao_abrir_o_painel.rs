// Bug (v0.2.0): o PR pedido antes de o painel conhecer a pasta era apagado no primeiro quadro (voltava para a lista).
use eframe::egui;
use crate::desktop::paineis::{abrir_pr_no_painel, desenhar_prs, estado_do_painel_de_prs, estado_pr_para_teste};
use egui_kittest::Harness;

#[test]
fn pr_ligado_some_ao_abrir_o_painel() {
    let pasta = std::env::temp_dir().join(format!("rz-pr-ligado-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let cwd = pasta.to_string_lossy().into_owned();
    let mut pedido = false;
    let mut h = Harness::new_ui(move |ui| {
        if !ui.ctx().fonts(|f| f.families().contains(&egui::FontFamily::Name("dm-bold".into()))) {
            crate::desktop::install_fonts(ui.ctx());
            return;
        }
        // O painel proativo pede o PR da conversa antes do primeiro desenho da aba.
        if !pedido {
            pedido = true;
            abrir_pr_no_painel(ui.ctx(), 7);
        }
        desenhar_prs(ui, &estado_do_painel_de_prs(ui.ctx()), &cwd, false)
    });
    h.run_steps(4);
    assert_eq!(estado_pr_para_teste(&h.ctx), Some(7), "o PR pedido continua aberto");
    let _ = std::fs::remove_dir_all(&pasta);
}
