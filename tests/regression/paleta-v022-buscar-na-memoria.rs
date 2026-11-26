//! v0.2.2: a paleta do vídeo (q_077) oferece "Buscar na memória: “…”" para o texto digitado, e escolher abre a
//! Memória com a busca pronta.

use crate::desktop::Desktop;
use eframe::egui::vec2;
use egui_kittest::Harness;

#[test]
fn paleta_v022_oferece_buscar_na_memoria_e_abre_a_memoria() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.run_steps(2);
    let itens = h.state().palette_items("roti");
    let item = itens.iter().find(|(grupo, rotulo, _, _)| *grupo == "Memória" && rotulo == "Buscar na memória: “roti”");
    let acao = item.expect("o item de memória aparece").3.clone();
    assert!(h.state().palette_items("r").iter().all(|(g, _, _, _)| *g != "Memória"), "com uma letra só, não");
    let ctx = h.ctx.clone();
    h.state_mut().run_action(&ctx, acao);
    assert_eq!(h.state().query, "roti");
    assert!(matches!(h.state().page, crate::desktop::Page::Memory));
}
