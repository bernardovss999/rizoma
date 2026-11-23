// Os dois atalhos padrão de "Nova thread" valem (Ctrl+N e Ctrl+Shift+O), e trocar o mostrado mantém o outro (T3 #40525).
use crate::desktop::*;
use crate::t3::atalhos::Custom;
use crate::t3::paridade_b::atalhos_irmaos::teclas_ativas;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;

#[test]
fn trocar_o_primeiro_mantem_o_irmao() {
    let mut c = Custom::default();
    assert_eq!(teclas_ativas(&c, "chat.new"), ["mod+n", "mod+shift+o"]);
    c.set("chat.new", "f7").unwrap();
    assert_eq!(teclas_ativas(&c, "chat.new"), ["f7", "mod+shift+o"]);
    c.reset("chat.new");
    assert_eq!(teclas_ativas(&c, "chat.new"), ["mod+n", "mod+shift+o"]);
    assert_eq!(teclas_ativas(&c, "diff.toggle").len(), 1, "comando com um padrão só tem uma tecla");
}

#[test]
fn ctrl_shift_o_abre_nova_thread_mesmo_com_ctrl_n_trocado() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t1", "title": "Conversa", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t1");
        app.t3.keys.set("chat.new", "f7").unwrap();
        app
    });
    h.run_steps(4);
    assert_eq!(h.state().current.as_deref(), Some("t1"));
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::O);
    h.run_steps(3);
    assert_eq!(h.state().current, None, "Ctrl+Shift+O abriu a conversa nova");
}
