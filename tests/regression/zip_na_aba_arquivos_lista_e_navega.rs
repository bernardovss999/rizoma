// Abrir um .zip na aba Arquivos lista as pastas e arquivos e entra na pasta por clique (BinaryViewer, T3 #41301).
use crate::desktop::*;
use super::super::Desktop;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn abre_o_zip_e_entra_na_pasta_com_barras_repetidas() {
    let dir = std::env::temp_dir().join(format!("rz-zip-aba-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let zip = crate::t3::paineis::arquivo_zip::zip_guardado(&[("//fotos//praia.txt", b"sol"), ("leia.md", b"# oi")]);
    std::fs::write(dir.join("pacote.zip"), zip).unwrap();
    let c2 = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-z", "title": "Zip", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-z");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    h.get_by_label("pacote.zip").click();
    h.run_steps(4);
    h.get_by_label("leia.md");
    h.get_by_label("fotos/").click();
    h.run_steps(4);
    h.get_by_label("praia.txt");
    assert!(h.query_by_label("leia.md").is_none(), "dentro da pasta só o que é dela");
    let _ = std::fs::remove_dir_all(&dir);
}
