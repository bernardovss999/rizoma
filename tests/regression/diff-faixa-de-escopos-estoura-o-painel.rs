//! Bug (v0.2.1, visto na captura da v0.2.2): no painel de diff de 1280 px, a faixa de escopos (Última resposta, Pasta
//! agora, Ramo, Commits, Ocultar testes, Lado a lado) não quebrava linha e empurrava o painel para fora da janela,
//! cortando "Lado a lado" e o fechar.

use crate::desktop::Desktop;
use eframe::egui::vec2;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn regressao_faixa_de_escopos_do_diff_cabe_no_painel() {
    let diff = "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,2 +1,3 @@\n linha\n+nova\n fim\n";
    let raw = serde_json::json!({
        "id": "t-diff-faixa", "title": "Diff estreito", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "Mude a.rs.", "ok": true},
            {"role": "agent", "text": "Feito.", "ok": true, "diff": diff}
        ],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let janela = 1280.0;
    let mut h = Harness::builder().with_size(vec2(janela, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-diff-faixa");
    h.state_mut().t3.diff_open = true;
    h.run_steps(10);
    for rotulo in ["Ocultar testes", "Lado a lado"] {
        let r = h.get_by_label(rotulo).rect();
        assert!(r.right() <= janela - 4.0, "{rotulo} saiu da janela: {r:?}");
    }
}
