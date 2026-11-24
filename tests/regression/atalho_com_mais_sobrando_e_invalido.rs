// Atalho com "+" pendurado ou sobrando (`mod+`, `mod+a+++`) é rejeitado; `mod++` continua sendo a tecla "+" (T3 #41231).
use crate::t3::keys::parse_shortcut;

#[test]
fn mais_pendurado_ou_sobrando_e_rejeitado() {
    assert!(parse_shortcut("mod+").is_none());
    assert!(parse_shortcut("mod+a+++").is_none());
    assert!(parse_shortcut("ctrl+shift+").is_none());
}

#[test]
fn mod_mais_mais_e_a_tecla_mais() {
    let s = parse_shortcut("mod++").expect("mod++ válido");
    assert_eq!(s.key, "+");
    assert!(s.modifier);
    assert_eq!(parse_shortcut("+").expect("+ sozinho").key, "+");
}
