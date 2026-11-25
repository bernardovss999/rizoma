// Conversa longa aberta pela primeira vez: sem altura medida, o primeiro quadro desenhava todas as mensagens; arrastar a
// borda da janela (largura nova) invalidava todas as alturas e desenhava tudo de novo a cada quadro do arraste.
use super::super::Desktop;
use eframe::egui::vec2;
use egui_kittest::Harness;

fn conversa_longa(n: usize) -> crate::threads::Thread {
    let mut mensagens = Vec::new();
    for i in 0..n {
        mensagens.push(serde_json::json!({"role": "user", "text": format!("pedido {i}"), "ok": true}));
        mensagens.push(serde_json::json!({"role": "agent", "text": format!("resposta {i} ").repeat(30), "ok": true}));
    }
    serde_json::from_value(serde_json::json!({
        "id": "t-longa", "title": "Longa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "", "messages": mensagens,
    }))
    .unwrap()
}

#[test]
fn primeiro_quadro_e_redimensionar_nao_desenham_a_conversa_toda() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(conversa_longa(100));
        app.open_thread("t-longa");
        app
    });
    h.run_steps(1);
    let primeiro = h.state().t3.drawn;
    assert!(primeiro < 60, "200 mensagens, primeiro quadro: {primeiro} desenhadas");
    h.run_steps(8);
    // Largura nova (como arrastar a borda da janela): as mensagens de fora não voltam a ser desenhadas.
    h.set_size(vec2(1100.0, 850.0));
    h.run_steps(2);
    let depois = h.state().t3.drawn;
    assert!(depois < 60, "depois de redimensionar: {depois} desenhadas");
}
