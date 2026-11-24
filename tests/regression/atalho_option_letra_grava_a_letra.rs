// Option+letra no Mac grava a letra (alt+p), não o glifo "π"; outros layouts mantêm o caractere (T3 #39967).
use crate::contratos::atalho_evento::{shortcut_key_from_event, ShortcutEvent};

fn alt(key: &str, code: &str) -> ShortcutEvent {
    ShortcutEvent { key: key.into(), code: Some(code.into()), meta: false, ctrl: false, shift: false, alt: true, alt_graph: false }
}

#[test]
fn option_p_no_layout_us_vira_alt_p() {
    assert_eq!(shortcut_key_from_event(&alt("π", "KeyP")), "p");
    assert_eq!(shortcut_key_from_event(&alt("Ω", "KeyZ")), "z");
}

#[test]
fn glifo_fora_da_propria_tecla_fica_como_esta() {
    // Dvorak Option+L e AZERTY Option+A: não é o glifo US na tecla US.
    assert_eq!(shortcut_key_from_event(&alt("¬", "KeyP")), "¬");
    assert_eq!(shortcut_key_from_event(&alt("æ", "KeyQ")), "æ");
    assert_eq!(shortcut_key_from_event(&alt("1", "Digit1")), "1");
}

#[test]
fn sem_alt_o_glifo_nao_vira_letra() {
    let mut e = alt("π", "KeyP");
    e.alt = false;
    assert_eq!(shortcut_key_from_event(&e), "π");
}
