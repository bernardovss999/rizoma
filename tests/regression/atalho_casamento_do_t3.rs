// Porte de `keybindingMatching.test.ts` (T3 #39654): plataforma, tecla pelo código físico, modificadores e AltGr.
use crate::contratos::atalho_evento::{is_mac_platform, matches_shortcut, shortcut_key_from_event, Shortcut, ShortcutEvent};

fn ev(key: &str, code: Option<&str>) -> ShortcutEvent {
    ShortcutEvent { key: key.into(), code: code.map(str::to_owned), meta: false, ctrl: false, shift: false, alt: false, alt_graph: false }
}

fn sc(key: &str) -> Shortcut {
    Shortcut { key: key.into(), meta: false, ctrl: false, shift: false, alt: false, mod_key: false }
}

#[test]
fn plataforma_mac_so_para_aparelhos_da_apple() {
    assert!(is_mac_platform("MacIntel"));
    assert!(is_mac_platform("iPad"));
    assert!(!is_mac_platform("darwin"));
    assert!(!is_mac_platform("Linux x86_64"));
}

#[test]
fn tecla_desconhecida_usa_o_codigo_fisico() {
    assert_eq!(shortcut_key_from_event(&ev("Unidentified", Some("Comma"))), ",");
}

#[test]
fn mais_sem_shift_e_zoom_salvo_na_fileira_de_numeros() {
    assert_eq!(shortcut_key_from_event(&ev("+", Some("Equal"))), "+");
    assert_eq!(shortcut_key_from_event(&ev("+", Some("Digit1"))), "1");
    let mut shifted = ev("+", Some("Equal"));
    shifted.shift = true;
    assert_eq!(shortcut_key_from_event(&shifted), "=");
}

#[test]
fn layout_que_digita_pontuacao_casa_a_letra_fisica() {
    let mut e = ev(",", Some("KeyW"));
    e.ctrl = true;
    let mut w = sc("w");
    w.mod_key = true;
    assert!(matches_shortcut(&e, &w, "Win32"));
    let mut virgula = sc(",");
    virgula.mod_key = true;
    assert!(matches_shortcut(&e, &virgula, "Win32"));
}

#[test]
fn mod_e_meta_no_mac_e_ctrl_no_resto() {
    let mut mod_s = sc("s");
    mod_s.mod_key = true;
    let mut meta = ev("s", Some("KeyS"));
    meta.meta = true;
    let mut ctrl = ev("s", Some("KeyS"));
    ctrl.ctrl = true;
    assert!(matches_shortcut(&meta, &mod_s, "MacIntel"));
    assert!(!matches_shortcut(&ctrl, &mod_s, "MacIntel"));
    assert!(matches_shortcut(&ctrl, &mod_s, "Win32"));
    assert!(!matches_shortcut(&meta, &mod_s, "Win32"));
}

#[test]
fn modificador_a_mais_nao_casa() {
    let mut ctrl_shift_s = sc("s");
    ctrl_shift_s.ctrl = true;
    ctrl_shift_s.shift = true;
    let mut e = ev("s", Some("KeyS"));
    e.ctrl = true;
    e.shift = true;
    e.alt = true;
    assert!(!matches_shortcut(&e, &ctrl_shift_s, "Win32"));
}

#[test]
fn altgr_digita_texto_fora_do_mac() {
    let mut ctrl_alt_euro = sc("€");
    ctrl_alt_euro.ctrl = true;
    ctrl_alt_euro.alt = true;
    let mut typed = ev("€", None);
    typed.ctrl = true;
    typed.alt = true;
    assert!(matches_shortcut(&typed, &ctrl_alt_euro, "Win32"));
    typed.alt_graph = true;
    assert!(!matches_shortcut(&typed, &ctrl_alt_euro, "Win32"));
    assert!(matches_shortcut(&typed, &ctrl_alt_euro, "MacIntel"));
}
