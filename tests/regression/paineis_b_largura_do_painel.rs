// useResizableWidth/useResizeDrag: arrastar a borda do painel direito muda a largura dentro dos limites, grava só ao soltar e a guardada volta presa aos limites.
use crate::desktop::*;
use eframe::egui::{self, Pos2, vec2};
use egui_kittest::Harness;

fn thread(id: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": "Conversa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

fn app(antes: impl FnOnce(&egui::Context)) -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1600.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1"));
        app.open_thread("t1");
        app
    });
    h.run_steps(3);
    antes(&h.ctx);
    h.state_mut().t3.diff_open = true;
    h.run_steps(30);
    h
}

fn largura(h: &Harness<'static, Desktop>) -> f32 {
    egui::containers::panel::PanelState::load(&h.ctx, egui::Id::new("t3-diff")).expect("painel aberto").rect.width()
}

fn borda(h: &Harness<'static, Desktop>) -> Pos2 {
    let r = egui::containers::panel::PanelState::load(&h.ctx, egui::Id::new("t3-diff")).unwrap().rect;
    Pos2::new(r.left(), r.center().y)
}

fn mover(h: &mut Harness<'static, Desktop>, p: Pos2) {
    h.input_mut().events.push(egui::Event::PointerMoved(p));
    h.run_steps(1);
}

fn botao(h: &mut Harness<'static, Desktop>, p: Pos2, pressed: bool) {
    h.input_mut().events.push(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
}

fn arrastar(h: &mut Harness<'static, Desktop>, dx: f32) -> Option<f32> {
    let inicio = borda(h);
    mover(h, inicio);
    mover(h, inicio);
    botao(h, inicio, true);
    let mut p = inicio;
    for _ in 0..6 {
        p.x += dx / 6.0;
        mover(h, p);
    }
    let durante = crate::desktop::paineis::largura_guardada_do_painel(&h.ctx);
    botao(h, p, false);
    h.run_steps(3);
    durante
}

#[test]
fn arrastar_a_borda_alarga_ate_o_maximo_e_grava_ao_soltar() {
    let mut h = app(|_| {});
    let antes = largura(&h);
    assert!((antes - 470.0).abs() < 1.0, "padrão do T3: {antes}");
    let durante = arrastar(&mut h, -80.0);
    assert_eq!(durante, None, "nada é gravado no meio do arrasto");
    let depois = largura(&h);
    assert!((depois - 550.0).abs() < 3.0, "alargou 80 px: {depois}");
    let gravada = crate::desktop::paineis::largura_guardada_do_painel(&h.ctx).expect("gravou ao soltar");
    assert!((gravada - depois).abs() < 0.5);
    arrastar(&mut h, -600.0);
    assert!((largura(&h) - 640.0).abs() < 1.0, "preso no máximo: {}", largura(&h));
    arrastar(&mut h, 900.0);
    assert!((largura(&h) - 300.0).abs() < 1.0, "preso no mínimo: {}", largura(&h));
}

#[test]
fn largura_guardada_volta_presa_aos_limites_de_agora() {
    let h = app(|ctx| ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-diff-largura-guardada"), 5000.0_f32)));
    assert!((largura(&h) - 640.0).abs() < 1.0, "a guardada passou do máximo e voltou presa a ele: {}", largura(&h));
    let h = app(|ctx| ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-diff-largura-guardada"), 420.0_f32)));
    assert!((largura(&h) - 420.0).abs() < 1.0, "a guardada volta: {}", largura(&h));
}
