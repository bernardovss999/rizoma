//! Motor de movimento (v0.1.6): o animador guardado no `egui::Context` chega ao alvo no tempo da curva e, parado, não
//! pede mais quadro (o app volta a ~0 % de CPU). A mola do animador assenta e também para de pedir.

use super::*;
use eframe::egui::{self, Id, RawInput, ViewportId};
use std::time::Duration;

/// Roda um quadro no instante `t` com o movimento `ligado` e devolve o valor e o pedido de repintura do quadro.
pub(super) fn quadro(ctx: &egui::Context, t: f64, ligado: bool, mut f: impl FnMut(&egui::Context) -> f32) -> (f32, Duration) {
    let mut valor = 0.0;
    let saida = ctx.run(RawInput { time: Some(t), ..Default::default() }, |ctx| {
        crate::motion::store(ctx, crate::motion::Motion { on: ligado, now: t, ..Default::default() });
        valor = f(ctx);
    });
    let pedido = saida.viewport_output.get(&ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
    (valor, pedido)
}

#[test]
fn animador_chega_ao_alvo_e_para_de_pedir_quadro() {
    let ctx = egui::Context::default();
    let id = Id::new("teste-animador");
    let mut t = 0.0;
    let (inicio, _) = quadro(&ctx, t, true, |c| animar(c, id, 0.0, 0.4, Curva::Sai));
    assert_eq!(inicio, 0.0, "o primeiro valor é o alvo, sem animar");
    t += 1.0 / 60.0;
    let (logo, pedido) = quadro(&ctx, t, true, |c| animar(c, id, 100.0, 0.4, Curva::Sai));
    assert!(logo.abs() < 1e-3, "um alvo novo parte de onde estava: {logo}");
    assert_eq!(pedido, Duration::ZERO, "mexendo, pede o próximo quadro");
    let (mut ultimo, mut quadros) = (logo, 0);
    loop {
        t += 1.0 / 60.0;
        quadros += 1;
        let (v, pedido) = quadro(&ctx, t, true, |c| animar(c, id, 100.0, 0.4, Curva::Sai));
        assert!(v >= ultimo - 1e-4, "sobe sem voltar: {ultimo} → {v}");
        ultimo = v;
        if pedido != Duration::ZERO {
            assert!((v - 100.0).abs() < 1e-4, "só para de pedir quadro no alvo: {v}");
            break;
        }
        assert!(quadros < 60, "não chegou em 1 s");
    }
    assert!((20..=26).contains(&quadros), "0,4 s a 60 fps: {quadros} quadros");
    for _ in 0..3 {
        t += 1.0;
        let (v, pedido) = quadro(&ctx, t, true, |c| animar(c, id, 100.0, 0.4, Curva::Sai));
        assert_eq!(v, 100.0);
        assert!(pedido > Duration::from_secs(1), "parado, não pede quadro: {pedido:?}");
    }
}

#[test]
fn mola_do_animador_assenta_e_para_de_pedir_quadro() {
    let ctx = egui::Context::default();
    let id = Id::new("teste-mola");
    let mut t = 0.0;
    quadro(&ctx, t, true, |c| animar_mola(c, id, 0.0, 14.0, 0.5));
    let mut passou = false;
    for quadro_n in 0..240 {
        t += 1.0 / 60.0;
        let (v, pedido) = quadro(&ctx, t, true, |c| animar_mola(c, id, 1.0, 14.0, 0.5));
        passou |= v > 1.0;
        if pedido != Duration::ZERO {
            assert_eq!(v, 1.0, "parou no alvo exato");
            assert!(passou, "ζ = 0,5 balança um pouco antes de assentar");
            assert!(quadro_n > 10, "não parou cedo demais");
            return;
        }
    }
    panic!("a mola não assentou em 4 s");
}
