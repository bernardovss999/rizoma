// Bug original (v0.2.0): o Início mostrava setas de voltar/avançar soltas no alto da conversa ("barrinha sem sentido").
use super::super::*;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn inicio_nao_tem_setas_de_voltar_e_avancar() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.entrada = None;
        app
    });
    h.run_steps(6);
    assert!(h.query_by_label("Ir para a visão anterior").is_none(), "seta de voltar ainda na tela");
    assert!(h.query_by_label("Ir para a visão seguinte").is_none(), "seta de avançar ainda na tela");
}
