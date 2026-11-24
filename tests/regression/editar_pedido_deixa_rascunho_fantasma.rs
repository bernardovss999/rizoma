// Trocar de conversa no meio de "Editar daqui" deixava o texto do pedido antigo como rascunho da conversa de onde se saiu.
use super::super::Desktop;
use eframe::egui::vec2;
use egui_kittest::Harness;

fn conversa(id: &str) -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": id, "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "pedido para editar", "ok": true}, {"role": "agent", "text": "ok", "ok": true}],
    }))
    .unwrap()
}

#[test]
fn texto_do_pedido_editado_nao_fica_como_rascunho_da_conversa_antiga() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(conversa("t-f1"));
        app.threads.push(conversa("t-f2"));
        app.open_thread("t-f1");
        app
    });
    h.run_steps(4);
    h.state_mut().start_edit(0);
    h.run_steps(3);
    assert_eq!(h.state().composer, "pedido para editar");
    h.state_mut().open_thread("t-f2");
    h.run_steps(4);
    assert!(h.state().t3.editing.is_none(), "a edição acabou ao trocar de conversa");
    let fantasma = h.state().compositor_rascunho_de("t-f1").unwrap_or_default();
    assert!(fantasma.is_empty(), "o rascunho antigo ficou com o texto do pedido: {fantasma:?}");
}
