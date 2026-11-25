// Bug original (falhas.log de 20/11 e de 25/11, v0.2.0 instalada): "index out of bounds: the len is 8 but the index is 8"
// em `t3/conversa.rs` ao abrir o Início. O índice da conversa aberta vinha do começo do quadro, e a lista mudava no meio.
use crate::desktop::*;
use eframe::egui::{self, vec2};

fn thread(id: &str) -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": id, "target": {"kind": "cli", "label": "Claude Code"},
        "messages": [{"role": "user", "text": "oi"}, {"role": "agent", "text": "olá", "ok": true}]
    }))
    .unwrap()
}

#[test]
fn indice_velho_nao_derruba_e_acha_a_conversa_pelo_id() {
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.entrada = None;
        app
    });
    h.run_steps(2);
    {
        let app = h.state_mut();
        app.threads = vec![thread("a"), thread("b")];
        app.current = Some("b".into());
    }
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    // Índices que ficaram velhos: fora da lista (a lista encolheu) e apontando para outra conversa.
    for velho in [2usize, 8, 0] {
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                app.t3_chat(ui, velho);
                app.t3_timeline(ui, velho);
                app.t3_painel_direito(ui, velho);
            });
        });
    }
    assert_eq!(app.indice_aberto(8), Some(1), "acha a conversa aberta pelo id");
    assert_eq!(app.indice_aberto(0), Some(1), "índice de outra conversa não vale");
    app.current = Some("sumiu".into());
    assert_eq!(app.indice_aberto(1), None, "conversa apagada no meio do quadro: nada");
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| app.t3_chat(ui, 1));
    });
}
