//! Bug (v0.1.5): o Início sem conversa pedia um quadro a cada 50 ms para sempre, pelo "efeito ambiente" que nenhuma
//! tela do Início desenha mais (sobrou da onda do cabeçalho, tirada na v0.1.2): o app parado gastava CPU sem mostrar
//! nada mexendo. Parado, o Início só pode pedir o piscar do cursor do egui (0,5 s) e o relógio de 5 s.

use crate::desktop::Desktop;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use std::time::Duration;

/// O app inteiro no Início, sem pasta local, com o movimento ligado, a 60 fps.
pub(super) fn app_com_movimento() -> Harness<'static, Desktop> {
    Harness::builder().with_size(vec2(1280.0, 850.0)).with_step_dt(1.0 / 60.0).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de movimento sem pasta local".into()), None);
        app.motion_on = true;
        app
    })
}

/// O pedido de repintura do último quadro.
pub(super) fn pedido(h: &Harness<'static, Desktop>) -> Duration {
    h.output().viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay)
}

#[test]
fn inicio_sem_conversa_parado_nao_pede_quadro_seguido() {
    let mut h = app_com_movimento();
    // 7 s: a página assenta, o aviso do rodapé some e a pílula termina as duas respirações.
    for _ in 0..420 {
        h.step();
    }
    assert!(h.state().current.is_none() && h.state().entrada.is_none(), "no Início sem conversa");
    let pedido = pedido(&h);
    assert!(pedido >= Duration::from_millis(400), "parado, o Início pede quadro a cada {pedido:?}");
}
