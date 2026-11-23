// Todo atalho padrão do T3 que se aplica ao desktop executa a ação certa: tecla real no app inteiro, um efeito conferido por atalho.
use crate::desktop::*;
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::Harness;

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
        app.threads.push(thread("t3", "Gama conversa"));
        app.open_thread("t1");
        app
    });
    h.run_steps(6);
    h
}

fn tecla(h: &mut Harness<'static, Desktop>, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        h.run_steps(1);
    }
    h.run_steps(2);
}

const MOD: Modifiers = Modifiers::COMMAND;

fn mod_mais(extra: Modifiers) -> Modifiers {
    Modifiers::COMMAND | extra
}

#[test]
fn barra_lateral_terminal_e_paleta() {
    let mut h = app();
    let aberta = h.state().t3.side_open;
    tecla(&mut h, Key::B, MOD);
    assert_ne!(h.state().t3.side_open, aberta, "mod+b: sidebar.toggle");
    tecla(&mut h, Key::B, MOD);
    assert_eq!(h.state().t3.side_open, aberta);
    assert!(!h.state().t3.term_open);
    tecla(&mut h, Key::J, MOD);
    assert!(h.state().t3.term_open, "mod+j: terminal.toggle");
    tecla(&mut h, Key::J, MOD);
    assert!(!h.state().t3.term_open);
    assert!(h.state().t3.palette.is_none());
    tecla(&mut h, Key::K, MOD);
    assert!(h.state().t3.palette.is_some(), "mod+k: commandPalette.toggle");
    tecla(&mut h, Key::K, MOD);
    assert!(h.state().t3.palette.is_none());
    tecla(&mut h, Key::P, MOD);
    assert_eq!(h.state().t3.palette.as_ref().map(|p| p.query.as_str()), Some("/"), "mod+p: filePicker.toggle");
}

#[test]
fn threads_proxima_anterior_numero_e_fixar() {
    let mut h = app();
    let ordem = crate::desktop::barra_logica::visible_order(&h.state().threads, h.state().t3.side.sort);
    let atual = h.state().current.clone().unwrap();
    let pos = ordem.iter().position(|i| *i == atual).unwrap();
    tecla(&mut h, Key::CloseBracket, mod_mais(Modifiers::SHIFT));
    let esperado = ordem[(pos + 1) % ordem.len()].clone();
    assert_eq!(h.state().current.as_deref(), Some(esperado.as_str()), "mod+shift+]: thread.next");
    tecla(&mut h, Key::OpenBracket, mod_mais(Modifiers::SHIFT));
    assert_eq!(h.state().current.as_deref(), Some(atual.as_str()), "mod+shift+[: thread.previous");
    tecla(&mut h, Key::Num3, MOD);
    assert_eq!(h.state().current.as_deref(), Some(ordem[2].as_str()), "mod+3: thread.jump.3");
    let fixada = h.state().threads.iter().find(|t| t.id == ordem[2]).unwrap().pinned;
    tecla(&mut h, Key::P, mod_mais(Modifiers::SHIFT));
    assert_ne!(h.state().threads.iter().find(|t| t.id == ordem[2]).unwrap().pinned, fixada, "mod+shift+p: thread.pin");
}

#[test]
fn navegacao_voltar_avancar_e_reabrir() {
    let mut h = app();
    tecla(&mut h, Key::Num2, MOD);
    let segunda = h.state().current.clone();
    tecla(&mut h, Key::Num3, MOD);
    assert_ne!(h.state().current, segunda);
    tecla(&mut h, Key::OpenBracket, MOD);
    assert_eq!(h.state().current, segunda, "mod+[: navigation.back");
    tecla(&mut h, Key::CloseBracket, MOD);
    assert_ne!(h.state().current, segunda, "mod+]: navigation.forward");
    h.state_mut().t3.diff_open = true;
    h.run_steps(2);
    h.state_mut().t3.diff_open = false;
    h.run_steps(2);
    tecla(&mut h, Key::T, mod_mais(Modifiers::SHIFT));
    assert!(h.state().t3.diff_open, "mod+shift+t: view.reopenClosed reabre o diff fechado");
}

#[test]
fn compositor_busca_foco_e_novas_threads() {
    let mut h = app();
    assert!(!h.state().t3.busca.0);
    tecla(&mut h, Key::F, MOD);
    assert!(h.state().t3.busca.0, "mod+f: chat.find");
    let antes = h.state().threads.len();
    tecla(&mut h, Key::N, MOD);
    assert!(h.state().current.is_none(), "mod+n: chat.new abre a conversa nova");
    tecla(&mut h, Key::Num1, MOD);
    assert!(h.state().current.is_some());
    tecla(&mut h, Key::N, mod_mais(Modifiers::SHIFT));
    assert_eq!(h.state().project, "rizoma", "mod+shift+n: chat.newLocal no projeto da thread");
    assert_eq!(h.state().threads.len(), antes);
    tecla(&mut h, Key::O, mod_mais(Modifiers::SHIFT));
    assert!(h.state().current.is_none(), "mod+shift+o: chat.new");
}

#[test]
fn uso_abre_com_mod_u() {
    let mut h = app();
    tecla(&mut h, Key::U, MOD);
    h.run_steps(3);
    assert!(matches!(h.state().page, Page::Apps), "mod+u: usage.open abre a página de uso e apps");
}
