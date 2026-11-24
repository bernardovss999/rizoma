// Visualizador de arquivo: o tamanho era lido do disco (`stat`) a cada quadro com um arquivo aberto.
use super::super::Desktop;
use crate::desktop::carga_bg::leituras_registradas;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn tamanho_do_arquivo_aberto_e_lido_com_ele_uma_vez() {
    let dir = std::env::temp_dir().join(format!("rz-vis-stat-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "x".repeat(3000)).unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let marca = dir.file_name().unwrap().to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({"id": "t-v2", "title": "Arquivos", "project": "rizoma", "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2, "messages": [{"role": "user", "text": "oi", "ok": true}]});
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-v2");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(6);
    h.get_by_label("a.txt").click();
    h.run_steps(4);
    h.get_by_label_contains("3 KB");
    for _ in 0..40 {
        h.run_steps(1);
    }
    assert_eq!(leituras_registradas("metadados", &marca), 1, "o `stat` foi feito uma vez, ao abrir (não por quadro)");
    std::fs::remove_dir_all(&dir).ok();
}
