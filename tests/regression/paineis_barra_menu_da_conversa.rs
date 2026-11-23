// Menu de contexto da conversa na barra lateral (useThreadActionMenu/useThreadActions): Adiar com aviso de desfazer e Apagar com confirmação, por clique real.
use crate::desktop::*;
use eframe::egui::vec2;
use egui_kittest::{Harness, kittest::Queryable};

fn thread(id: &str, titulo: &str) -> crate::threads::Thread {
    let raw = serde_json::json!({
        "id": id, "title": titulo, "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    });
    serde_json::from_value(raw).unwrap()
}

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(thread("t1", "Alfa conversa"));
        app.threads.push(thread("t2", "Beta conversa"));
        app
    });
    h.run_steps(6);
    h
}

#[test]
fn adiar_pelo_menu_da_conversa_poe_a_hora_de_acordar_e_mostra_o_aviso() {
    let mut h = app();
    h.get_by_label_contains("Alfa conversa").click_secondary();
    h.run_steps(3);
    h.get_by_label_contains("Adiar").click();
    h.run_steps(3);
    let primeiro = crate::t3::navegacao::snooze_presets(crate::desktop::t3::stamp_ms(&crate::local::now_stamp()), crate::t3::navegacao::weekday_of(crate::desktop::t3::stamp_ms(&crate::local::now_stamp()))).first().map(|p| p.label.to_string()).expect("há um preset");
    h.get_by_label_contains(&primeiro).click();
    h.run_steps(3);
    assert!(h.state().threads.iter().find(|t| t.id == "t1").unwrap().snoozed_until > 0, "a conversa ficou adiada");
    assert!(h.state().t3.side.undo.is_some(), "o aviso de desfazer apareceu");
}

#[test]
fn apagar_pelo_menu_pede_confirmacao_e_remove_a_conversa() {
    let mut h = app();
    h.get_by_label_contains("Beta conversa").click_secondary();
    h.run_steps(3);
    h.get_by_label("Apagar esta thread do Rizoma").click();
    h.run_steps(3);
    assert_eq!(h.state().threads.len(), 2, "ainda não apagou: pede confirmação");
    h.get_by_label("Apagar").click();
    h.run_steps(3);
    assert!(h.state().threads.iter().all(|t| t.id != "t2"));
}
