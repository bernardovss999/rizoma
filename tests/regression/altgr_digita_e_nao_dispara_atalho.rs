// AltGr (Ctrl+Alt no Windows) com texto digitado não dispara o atalho Ctrl+Alt da mesma tecla (surfaceShortcutKey do T3).
use crate::desktop::tecla_altgr::digitou_com_altgr;
use crate::desktop::*;
use eframe::egui::{self, vec2, Key, Modifiers};
use egui_kittest::Harness;

#[test]
fn texto_do_altgr_e_letra_ou_numero_sozinho() {
    assert!(digitou_com_altgr(&[egui::Event::Text("/".into())]), "AltGr+Q no ABNT2");
    assert!(digitou_com_altgr(&[egui::Event::Text("€".into())]));
    assert!(!digitou_com_altgr(&[egui::Event::Text("n".into())]), "letra sozinha ainda é atalho");
    assert!(!digitou_com_altgr(&[egui::Event::Text("7".into())]));
    assert!(!digitou_com_altgr(&[]));
}

fn conversa() -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": "t1", "title": "Alfa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    }))
    .unwrap()
}

fn app() -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(conversa());
        app.open_thread("t1");
        app
    });
    h.run_steps(6);
    h
}

fn ctrl_alt_n(h: &mut Harness<'static, Desktop>, texto: Option<&str>) {
    let m = Modifiers::CTRL | Modifiers::ALT | Modifiers::COMMAND;
    h.input_mut().events.push(egui::Event::Key { key: Key::N, physical_key: None, pressed: true, repeat: false, modifiers: m });
    if let Some(t) = texto {
        h.input_mut().events.push(egui::Event::Text(t.into()));
    }
    h.run_steps(1);
    h.input_mut().events.push(egui::Event::Key { key: Key::N, physical_key: None, pressed: false, repeat: false, modifiers: m });
    h.run_steps(3);
}

#[test]
fn altgr_com_texto_nao_abre_conversa_nova() {
    let mut h = app();
    ctrl_alt_n(&mut h, Some("ñ"));
    assert_eq!(h.state().current.as_deref(), Some("t1"), "o AltGr digitou; o atalho não disparou");
}

#[test]
fn ctrl_alt_sem_texto_continua_atalho() {
    let mut h = app();
    ctrl_alt_n(&mut h, None);
    assert!(h.state().current.is_none(), "mod+alt+n: conversa nova sem projeto");
}
