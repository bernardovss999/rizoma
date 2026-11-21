//! Regressão v0.1.5: na janela mínima (860 × 620) a linha de ações da resposta (Copiar, Bifurcar, Citar, Guardar na
//! memória e o uso do turno) não quebrava e passava da borda direita da coluna; o "US$" do uso saía cortado.

use crate::desktop::Desktop;
use eframe::egui::vec2;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn regressao_v015_acoes_da_resposta_cabem_na_coluna_em_860() {
    let raw = serde_json::json!({
        "id": "t-acoes", "title": "Conversa estreita", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "Confira na janela mínima.", "ok": true},
            {"role": "agent", "text": "Conferido.", "ok": true, "usage": "12,4 mil tokens · cache 98% · 41 s · US$ 0,21"}
        ],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let janela = 860.0;
    let mut h = Harness::builder().with_size(vec2(janela, 620.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-acoes");
    h.run_steps(8);
    for rotulo in ["Copiar", "Bifurcar", "Citar", "Guardar na memória"] {
        let r = h.get_by_label(rotulo).rect();
        assert!(r.right() <= janela - 8.0, "{rotulo} saiu da coluna: {r:?}");
    }
    let uso = h.query_by_label_contains("mil tokens").expect("o uso do turno aparece").rect();
    assert!(uso.right() <= janela - 8.0, "o uso do turno saiu da coluna: {uso:?}");
}
