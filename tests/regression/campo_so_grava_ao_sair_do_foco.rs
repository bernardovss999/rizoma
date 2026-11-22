// Campo gravava a cada tecla, ou gravava sem mudança, ou o Enter do IME confirmava cedo.
use crate::contratos::commit_ao_sair::{CommitOnBlur, enter_commits};

#[test]
fn grava_so_quando_mudou_desde_o_foco() {
    let mut c = CommitOnBlur::new("a");
    c.on_focus("a");
    c.on_change("a", "ab", None);
    assert_eq!(c.value("a"), "ab");
    assert_eq!(c.on_blur("a"), Some("ab".to_string()));
    assert_eq!(c.value("a"), "a");
}

#[test]
fn voltar_ao_valor_original_nao_grava() {
    let mut c = CommitOnBlur::new("a");
    c.on_focus("a");
    c.on_change("a", "ab", None);
    c.on_change("a", "a", None);
    assert_eq!(c.on_blur("a"), None);
}

#[test]
fn normalizador_recebe_o_rascunho_anterior() {
    let mut c = CommitOnBlur::new("x");
    c.on_focus("x");
    let maiuscula = |_: &str, next: &str| next.to_uppercase();
    c.on_change("x", "xy", Some(&maiuscula));
    assert_eq!(c.on_blur("x"), Some("XY".to_string()));
}

#[test]
fn enter_confirma_exceto_em_composicao_de_ime() {
    assert!(enter_commits("Enter", false, 13));
    assert!(!enter_commits("Enter", true, 13));
    assert!(!enter_commits("Enter", false, 229));
    assert!(!enter_commits("a", false, 65));
}
