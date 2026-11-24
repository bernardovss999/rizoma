// Os textos que dependem da hora redesenham na virada do segundo/minuto e no instante do prazo (useNowSecond, useNowMinute, useDeadline do T3).
use crate::desktop::relogio::{a_cada, no_prazo, MINUTO, SEGUNDO};
use eframe::egui;
use std::time::Duration;

fn espera_pedida(f: impl FnMut(&egui::Context)) -> Duration {
    let ctx = egui::Context::default();
    // Os primeiros quadros de um contexto novo sempre pedem outro; mede depois que ele assenta.
    for _ in 0..4 {
        let _ = ctx.run(egui::RawInput::default(), |_| {});
    }
    let mut f = f;
    let saida = ctx.run(egui::RawInput::default(), |ctx| f(ctx));
    saida.viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.repaint_delay).unwrap_or(Duration::MAX)
}

#[test]
fn tique_cai_na_fronteira_do_relogio() {
    assert!(perto(espera_pedida(|ctx| { a_cada(ctx, SEGUNDO, 12_345); }), 655));
    assert!(perto(espera_pedida(|ctx| { a_cada(ctx, MINUTO, 60_000 * 7 + 59_000); }), 1_000));
    assert!(perto(espera_pedida(|ctx| { a_cada(ctx, MINUTO, 60_000 * 7); }), 60_000), "em cima da virada espera o minuto inteiro");
}

#[test]
fn prazo_pede_o_quadro_do_instante_em_que_passa() {
    let mut passou = true;
    assert!(perto(espera_pedida(|ctx| passou = no_prazo(ctx, Some(10_000), 7_500)), 2_500));
    assert!(!passou);
    let mut passou = false;
    assert_eq!(espera_pedida(|ctx| passou = no_prazo(ctx, Some(10_000), 10_000)), Duration::MAX, "passou: nada a esperar");
    assert!(passou);
    let mut passou = true;
    assert_eq!(espera_pedida(|ctx| passou = no_prazo(ctx, None, 10_000)), Duration::MAX, "sem prazo nunca passa");
    assert!(!passou);
}

/// O egui desconta a duração prevista de um quadro (1/60 s) do pedido.
fn perto(d: Duration, ms: u64) -> bool {
    let pedido = Duration::from_millis(ms);
    d <= pedido && pedido - d <= Duration::from_millis(20)
}
