// Metadados do arquivo aberto (useFileMetadata): o visualizador mostra nome e tamanho do arquivo real, pela entrada real.
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::{NodeT, Queryable}};

fn app_com_pasta(dir: &std::path::Path) -> Harness<'static, Desktop> {
    let c2 = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-v", "title": "Arquivos", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-v");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    h
}

#[test]
fn visualizador_mostra_nome_e_tamanho_do_arquivo() {
    let dir = std::env::temp_dir().join(format!("rz-arq-meta-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("d.csv"), "a,b
1,2
").unwrap();
    let mut h = app_com_pasta(&dir);
    h.get_by_label("d.csv").click();
    h.run_steps(4);
    h.get_by_label_contains("d.csv · 8 B");
    let _ = std::fs::remove_dir_all(&dir);
}
