//! Bug (v0.1.5): o deslize do botão do meio (clique na faixa da rolagem) andava 18 px por quadro: 540 px/s a 30 fps e
//! 2160 px/s a 120 fps, a velocidade dependia da máquina. Agora anda 1080 px/s em qualquer taxa de quadros.

use crate::desktop::Desktop;
use eframe::egui::{self, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};

fn conversa_longa() -> crate::threads::Thread {
    let mensagens: Vec<serde_json::Value> = (0..300).map(|i| serde_json::json!({"role": "user", "text": format!("mensagem {i}"), "ok": true})).collect();
    serde_json::from_value(serde_json::json!({
        "id": "t-longa", "title": "Conversa longa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "", "messages": mensagens,
    }))
    .unwrap()
}

/// Quantos px a conversa anda em 0,1 s de deslize do botão do meio, a `fps` quadros por segundo.
fn anda_em_um_decimo(fps: f32) -> f32 {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).with_step_dt(1.0 / fps).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de rolagem sem pasta local".into()), None);
        app.motion_on = true;
        app.threads.push(conversa_longa());
        app.open_thread("t-longa");
        app
    });
    for _ in 0..(0.5 * fps) as usize {
        h.step();
    }
    // A dobra dos turnos antigos esconde o começo até abrir. O deslize continua medido na conversa inteira.
    h.get_by_label("298 turnos antigos").click();
    for _ in 0..(0.5 * fps) as usize {
        h.step();
    }
    // Sobe até o começo da conversa com a roda (ela abre grudada no fim) e espera assentar.
    h.input_mut().events.push(egui::Event::PointerMoved(pos2(760.0, 400.0)));
    h.input_mut().events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 1.0e6), modifiers: Default::default() });
    for _ in 0..(4.0 * fps) as usize {
        h.step();
    }
    // O deslize de um quadro só aparece no quadro seguinte: mede a partir do segundo quadro de deslize.
    h.state_mut().t3.glide = true;
    h.step();
    h.step();
    let topo = h.get_by_label("mensagem 3").rect().top();
    for _ in 0..(0.1 * fps).round() as usize {
        h.step();
    }
    let depois = h.get_by_label("mensagem 3").rect().top();
    topo - depois
}

#[test]
fn deslize_do_botao_do_meio_anda_o_mesmo_a_30_e_a_120_fps() {
    let (lento, rapido) = (anda_em_um_decimo(30.0), anda_em_um_decimo(120.0));
    assert!(lento > 50.0 && rapido > 50.0, "o deslize andou: {lento} / {rapido}");
    assert!((lento - rapido).abs() < 12.0, "em 0,1 s andou {lento} px a 30 fps e {rapido} px a 120 fps");
}
