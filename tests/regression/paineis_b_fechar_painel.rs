// useRightPanelSurfaceClose: o X da faixa de abas (clique real) e mod+w (tecla real) fecham o painel direito.
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn thread(id: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": "Conversa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

fn app_com_painel() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1600.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1"));
        app.open_thread("t1");
        app.t3.diff_open = true;
        app
    });
    h.run_steps(8);
    h
}

#[test]
fn clique_no_x_fecha_o_painel_direito() {
    let mut h = app_com_painel();
    assert!(h.state().t3.diff_open);
    h.get_by_label(crate::desktop::paineis::ROTULO_FECHAR_PAINEL).click();
    h.run_steps(4);
    assert!(!h.state().t3.diff_open, "o X fechou o painel");
    assert!(h.query_by_label(crate::desktop::paineis::ROTULO_FECHAR_PAINEL).is_none(), "o painel sumiu da tela");
}

#[test]
fn mod_w_fecha_o_painel_direito() {
    let mut h = app_com_painel();
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key: Key::W, physical_key: None, pressed, repeat: false, modifiers: Modifiers::COMMAND });
        h.run_steps(1);
    }
    h.run_steps(3);
    assert!(!h.state().t3.diff_open, "mod+w fechou o painel");
}
