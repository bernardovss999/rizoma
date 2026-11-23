// Atalho com a tecla "+" (`mod++`) mostra "+" como parte própria, não pílulas vazias (T3 #40808).
use crate::t3::keys::{parse_shortcut, shortcut_label, shortcut_parts};

#[test]
fn mais_literal_e_parte_propria() {
    assert_eq!(shortcut_parts(&parse_shortcut("mod++").unwrap()), vec!["mod", "+"]);
    assert_eq!(shortcut_parts(&parse_shortcut("mod+shift++").unwrap()), vec!["mod", "shift", "+"]);
}

#[test]
fn rotulo_mostra_a_tecla_mais() {
    assert_eq!(shortcut_label(&parse_shortcut("mod++").unwrap(), false), "Ctrl++");
    assert_eq!(shortcut_label(&parse_shortcut("mod+shift++").unwrap(), true), "⇧⌘+");
}
