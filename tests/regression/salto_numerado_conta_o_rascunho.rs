// Com a conversa não enviada no topo da barra, Ctrl+1 é o rascunho e Ctrl+2 a primeira thread (T3 #39968).
use crate::desktop::barra_logica::alvo_do_salto;
use crate::desktop::Desktop;
use eframe::egui::{self, vec2, Key, Modifiers};
use egui_kittest::Harness;

#[test]
fn numeros_descem_um_com_o_rascunho() {
    let order = vec!["a".to_owned(), "b".to_owned()];
    assert_eq!(alvo_do_salto(&order, 0, false), Some(Some("a".into())));
    assert_eq!(alvo_do_salto(&order, 0, true), Some(None));
    assert_eq!(alvo_do_salto(&order, 1, true), Some(Some("a".into())));
    assert_eq!(alvo_do_salto(&order, 2, true), Some(Some("b".into())));
    assert_eq!(alvo_do_salto(&order, 3, true), None);
}

fn conversa(id: &str, titulo: &str) -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": titulo, "project": "rizoma", "updated": "2026-11-23T10:00:00Z",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "Oi.", "ok": true}],
    }))
    .unwrap()
}

#[test]
fn ctrl_2_abre_a_primeira_thread_com_o_rascunho_no_topo() {
    let mut h = Harness::builder().with_size(vec2(1200.0, 800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(conversa("t-unica", "Única"));
    h.state_mut().composer = "Pedido ainda não enviado".into();
    h.run_steps(4);
    assert!(h.state().current.is_none());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num1);
    h.run_steps(3);
    assert!(h.state().current.is_none(), "Ctrl+1 fica no rascunho");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num2);
    h.run_steps(3);
    assert_eq!(h.state().current.as_deref(), Some("t-unica"));
    let _ = egui::Id::NULL;
}
