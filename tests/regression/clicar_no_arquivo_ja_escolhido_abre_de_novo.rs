// Na aba Arquivos, clicar de novo no arquivo que já estava escolhido o abre (T3 #41117).
use crate::desktop::*;
use super::super::Desktop;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn abrir_voltar_e_clicar_no_mesmo_arquivo_abre_de_novo() {
    let dir = std::env::temp_dir().join(format!("rz-arq-reabre-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("b.txt"), "conteúdo do b\n").unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-r", "title": "Arquivos", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-r");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    h.get_by_label("b.txt").click();
    h.run_steps(3);
    h.get_by_label_contains("conteúdo do b");
    h.get_by_label("Voltar").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("conteúdo do b").is_none(), "voltou para a pasta");
    h.get_by_label("b.txt").click();
    h.run_steps(3);
    h.get_by_label_contains("conteúdo do b");
    let _ = std::fs::remove_dir_all(&dir);
}
