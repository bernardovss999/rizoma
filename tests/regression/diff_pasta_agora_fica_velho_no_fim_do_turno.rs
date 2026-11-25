// O diff "Pasta agora" só era relido ao abrir o painel ou clicar em Atualizar: no fim do turno ele continuava velho.
use crate::desktop::Desktop;
use eframe::egui::vec2;
use egui_kittest::Harness;

#[test]
fn fim_do_turno_invalida_o_diff_ao_vivo() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({"id": "t-d", "title": "Diff", "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "", "messages": [{"role": "user", "text": "oi", "ok": true}]});
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-d");
        app
    });
    h.run_steps(3);
    let app = h.state_mut();
    app.t3.diff.live = true;
    app.t3.diff.key = "t-d|pasta".into();
    app.ao_fim_do_turno("t-d");
    assert!(app.t3.diff.key.is_empty(), "a chave do diff ao vivo foi apagada: o painel relê a pasta no próximo quadro");
    // Fora do modo "Pasta agora" o diff guardado do turno não muda por isso.
    app.t3.diff.live = false;
    app.t3.diff.key = "t-d|turno|1|10".into();
    app.ao_fim_do_turno("t-d");
    assert_eq!(app.t3.diff.key, "t-d|turno|1|10");
}
