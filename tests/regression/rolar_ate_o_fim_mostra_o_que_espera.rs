// Longe do fim, a conversa mostra "Rolar até o fim · 2 na fila"; o clique desce até o fim e o botão some (scrollToEndSummary do T3).
use crate::desktop::*;
use eframe::egui::{self, pos2, vec2, Event, MouseWheelUnit};
use egui_kittest::{kittest::Queryable, Harness};

fn longa() -> crate::threads::Thread {
    let mut mensagens = Vec::new();
    for i in 0..40 {
        mensagens.push(serde_json::json!({"role": "user", "text": format!("Pedido {i}"), "ok": true}));
        mensagens.push(serde_json::json!({"role": "agent", "text": format!("Resposta {i}\n\n{}", "linha de texto comprida o bastante\n".repeat(6)), "ok": true}));
    }
    let fila = serde_json::json!([
        {"text": "próximo", "contexts": [], "images": []},
        {"text": "depois", "contexts": [], "images": []}
    ]);
    serde_json::from_value(serde_json::json!({
        "id": "t-longa", "title": "Longa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": mensagens, "queue": fila,
    }))
    .unwrap()
}

#[test]
fn botao_longe_do_fim_tem_o_resumo_e_desce() {
    let mut h = Harness::builder().with_size(vec2(1100.0, 800.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(longa());
    h.state_mut().open_thread("t-longa");
    h.run_steps(10);
    let rotulo = "Rolar até o fim · 2 na fila";
    // Sobe bastante na conversa com a roda do mouse.
    for _ in 0..12 {
        h.input_mut().events.push(Event::PointerMoved(pos2(550.0, 400.0)));
        h.input_mut().events.push(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, 600.0), modifiers: egui::Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(4);
    assert!(h.query_by_label(rotulo).is_some(), "longe do fim, o botão diz o que espera");
    h.get_by_label(rotulo).click();
    h.run_steps(10);
    assert!(h.query_by_label_contains("Rolar até o fim").is_none(), "no fim, o botão some");
}
