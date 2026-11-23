// Arrastar um arquivo da árvore da aba Arquivos até o compositor o menciona com @caminho (fileTreeDragMention do T3).
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn arrastar_arquivo_da_arvore_ate_o_compositor_poe_a_mencao() {
    let dir = std::env::temp_dir().join(format!("rz-arq-drag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("nota.txt"), "oi").unwrap();
    let cwd = dir.to_string_lossy().into_owned();
    let c2 = cwd.clone();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        let raw = serde_json::json!({
            "id": "t-arq", "title": "Arquivos", "project": "rizoma",
            "target": {"kind": "cli", "label": "Claude Code"}, "cwd": c2,
            "messages": [{"role": "user", "text": "oi", "ok": true}],
        });
        app.threads.push(serde_json::from_value(raw).unwrap());
        app.open_thread("t-arq");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(8);
    let de = h.get_by_label("nota.txt").rect().center();
    let composer = h.state().ag.composer_rect.expect("o compositor foi desenhado").center();
    h.input_mut().events.push(egui::Event::PointerMoved(de));
    h.input_mut().events.push(egui::Event::PointerButton { pos: de, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    h.run_steps(1);
    for k in 1..=6 {
        h.input_mut().events.push(egui::Event::PointerMoved(de + (composer - de) * (k as f32 / 6.0)));
        h.run_steps(1);
    }
    h.input_mut().events.push(egui::Event::PointerButton { pos: composer, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    h.run_steps(3);
    assert!(h.state().composer.contains("@nota.txt"), "compositor: {:?}", h.state().composer);
    let _ = std::fs::remove_dir_all(&dir);
}
