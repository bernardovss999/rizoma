// Aba Scripts: t3.json (2x), package.json, Cargo.toml e scripts.json eram lidos a cada quadro na thread da janela.
use super::super::Desktop;
use crate::desktop::carga_bg::leituras_registradas;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn scripts_sao_lidos_uma_vez_e_o_quadro_so_desenha() {
    let dir = std::env::temp_dir().join(format!("rz-scripts-q-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("package.json"), r#"{"scripts":{"dev":"vite"}}"#).unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let marca = format!("rz-scripts-q-{}", std::process::id());
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({"id": "t-s", "title": "Scripts", "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2, "messages": [{"role": "user", "text": "oi", "ok": true}]});
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-s");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Scripts));
    h.run_steps(6);
    h.get_by_label("npm run dev");
    for _ in 0..40 {
        h.run_steps(1);
    }
    assert_eq!(leituras_registradas("scripts", &marca), 1, "40 quadros, uma leitura do disco");
    // O fim de um turno do agente pode ter mudado os arquivos: relê uma vez, em segundo plano.
    std::fs::write(dir.join("package.json"), r#"{"scripts":{"dev":"vite","teste":"vitest"}}"#).unwrap();
    h.state_mut().ao_fim_do_turno("t-s");
    h.run_steps(4);
    h.get_by_label("npm run teste");
    assert_eq!(leituras_registradas("scripts", &marca), 2);
    std::fs::remove_dir_all(&dir).ok();
}
