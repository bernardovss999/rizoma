// Dispensar um erro da conversa não esconde o mesmo erro repetido num turno novo (T3 #40042); o banner não entra em pânico.
use crate::desktop::Desktop;
use eframe::egui::vec2;
use egui_kittest::{kittest::Queryable, Harness};

#[test]
fn erro_repetido_aparece_de_novo_depois_de_dispensar_o_primeiro() {
    let raw = serde_json::json!({
        "id": "t-erro", "title": "Erro repetido", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [
            {"role": "user", "text": "Rode.", "ok": true},
            {"role": "agent", "text": "Erro: O turno falhou", "ok": false},
            {"role": "user", "text": "Rode de novo.", "ok": true},
            {"role": "agent", "text": "Erro: O turno falhou", "ok": false}
        ],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let mut h = Harness::builder().with_size(vec2(1200.0, 900.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app
    });
    h.state_mut().threads.push(thread);
    h.state_mut().open_thread("t-erro");
    h.run_steps(8);
    assert_eq!(h.query_all_by_label("O turno falhou").count(), 2);
    assert_eq!(h.query_all_by_label("Tentar de novo").count(), 2, "cada erro acha o pedido anterior");
    h.query_all_by_label("Dispensar").next().expect("botão Dispensar").click();
    h.run_steps(4);
    assert_eq!(h.query_all_by_label("O turno falhou").count(), 1, "o erro repetido tem de continuar à vista");
}
