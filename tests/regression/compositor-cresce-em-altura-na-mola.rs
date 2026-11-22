//! Comportamento (v0.1.6, campo de chat de referência): o compositor cresce e encolhe em altura animada (ease-out curto
//! enquanto se digita, mola ao limpar) em vez de saltar várias linhas num quadro só. Antes, a altura nova aparecia
//! inteira no quadro seguinte ao texto.

use super::inicio_parado_repinta_20_vezes_por_segundo::app_com_movimento;
use crate::desktop::Desktop;
use egui_kittest::Harness;

fn altura(h: &Harness<'static, Desktop>) -> f32 {
    h.state().ag.composer_rect.map(|r| r.height()).expect("compositor desenhado")
}

#[test]
fn compositor_cresce_e_encolhe_aos_poucos() {
    let mut h = app_com_movimento();
    for _ in 0..60 {
        h.step();
    }
    let antes = altura(&h);
    h.state_mut().composer = "um\ndois\ntrês\nquatro\ncinco\nseis".into();
    let mut alturas = Vec::new();
    for _ in 0..50 {
        h.step();
        alturas.push(altura(&h));
    }
    let depois = *alturas.last().unwrap();
    assert!(depois > antes + 60.0, "cresceu com as linhas: {antes} → {depois}");
    assert!(alturas[1] < depois - 30.0, "não saltou de uma vez: {antes} → {:?}", &alturas[..6]);
    assert!(alturas.windows(2).all(|w| (w[1] - w[0]).abs() < 0.55 * (depois - antes)), "cresce em passos curtos: {alturas:?}");
    // Limpo (como depois de enviar), volta na mola.
    h.state_mut().composer.clear();
    let mut encolhendo = Vec::new();
    for _ in 0..50 {
        h.step();
        encolhendo.push(altura(&h));
    }
    assert!((encolhendo.last().unwrap() - antes).abs() < 1.0, "volta à altura de antes: {:?}", encolhendo.last());
    assert!(encolhendo[1] > antes + 20.0, "encolhe aos poucos: {:?}", &encolhendo[..6]);
}
