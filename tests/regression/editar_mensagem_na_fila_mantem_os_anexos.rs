// Editar uma mensagem na fila mostra os anexos e mantém os anexos ao salvar (T3 #40945).
use crate::desktop::*;
use super::super::Desktop;
use eframe::egui::vec2;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn editando_os_anexos_continuam_a_vista_e_na_mensagem() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-f", "title": "Fila", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
            "messages": [{"role": "user", "text": "oi", "ok": true}],
            "queue": [{"text": "revise isto", "contexts": [{"title": "notas.md", "source": "nota", "text": "x"}], "images": ["C:/tmp/print-tela.png"]}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-f");
        app
    });
    h.run_steps(6);
    h.get_by_label("Editar").click();
    h.run_steps(3);
    h.get_by_label("notas.md");
    h.get_by_label("print-tela.png");
    h.get_by_label("Salvar edição").click();
    h.run_steps(3);
    let q = &h.state().threads[0].queue[0];
    assert_eq!((q.contexts.len(), q.images.len()), (1, 1), "os anexos ficaram na mensagem");
}
