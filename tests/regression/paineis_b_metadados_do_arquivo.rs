// useFileMetadata: abrir um arquivo real pela árvore (clique) mostra o tamanho no cabeçalho do visualizador, como a dica do T3 ("· 3 KB").
use crate::desktop::*;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn thread(id: &str, cwd: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": "Conversa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": cwd,
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

#[test]
fn visualizador_mostra_o_tamanho_do_arquivo_aberto() {
    let dir = std::env::temp_dir().join(format!("rz18-pb-meta-tela-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("notas.txt"), "x".repeat(3000)).unwrap();
    let cwd = dir.to_string_lossy().into_owned();
    let mut h = Harness::builder().with_size(vec2(1600.0, 900.0)).build_eframe(move |cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1", &cwd));
        app.open_thread("t1");
        app.t3.diff_open = true;
        app
    });
    h.ctx.data_mut(|d| d.insert_temp(egui::Id::new("t3-aba-direita"), crate::desktop::paineis::AbaDireita::Arquivos));
    h.run_steps(6);
    assert!(h.query_by_label("· 3 KB").is_none(), "antes de abrir, nada");
    h.get_by_label("notas.txt").click();
    h.run_steps(4);
    h.get_by_label("· 3 KB");
    let _ = std::fs::remove_dir_all(&dir);
}
