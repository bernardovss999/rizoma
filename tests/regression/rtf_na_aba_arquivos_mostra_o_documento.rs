// Abrir um .rtf (página de código 866) na aba Arquivos mostra o texto do documento, não o RTF cru (T3 #41277).
use crate::desktop::*;
use super::super::Desktop;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn rtf_abre_como_documento_na_aba_arquivos() {
    let dir = std::env::temp_dir().join(format!("rz-rtf-aba-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("carta.rtf"), br"{\rtf1\ansi\ansicpg866 \'8f\'e0\'a8\'a2\'a5\'e2, mundo}").unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-rtf", "title": "Rtf", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-rtf");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    h.get_by_label("carta.rtf").click();
    h.run_steps(4);
    h.get_by_label("Привет, mundo");
    assert!(h.query_by_label_contains("ansicpg").is_none(), "não mostra o RTF cru");
    let _ = std::fs::remove_dir_all(&dir);
}
