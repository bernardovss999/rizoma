// A bolha da pessoa mostra cada linha como foi digitada, com os espaços e tabs do começo (markdownLeadingWhitespace do T3).
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::{kittest::Queryable, Harness};

const PEDIDO: &str = "Passos:\n    1. indentado com espaços\n\t2. com tab\n  > não é citação";

#[test]
fn texto_da_bolha_nao_apara_o_comeco_das_linhas() {
    let t = crate::t3::selecao::texto_da_bolha(PEDIDO);
    assert!(t.contains("\n    1. indentado com espaços"), "{t:?}");
    assert!(t.contains("\n\t2. com tab"));
    assert!(t.contains("\n  > não é citação"));
}

#[test]
fn bolha_na_tela_mostra_a_indentacao() {
    let raw = serde_json::json!({
        "id": "t-ind", "title": "Indentação", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": PEDIDO, "ok": true}, {"role": "agent", "text": "Ok.", "ok": true}],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1100.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-ind");
    h.run_steps(8);
    assert!(h.query_by_label_contains("\n    1. indentado com espaços").is_some(), "os espaços digitados ficam na bolha");
}

#[test]
fn primeira_linha_tambem_guarda_a_indentacao() {
    assert_eq!(crate::t3::selecao::texto_da_bolha("\n\n   recuada\nsegunda  \n\n"), "   recuada\nsegunda");
    assert_eq!(crate::t3::selecao::texto_da_bolha("  \n \t "), "");
}
