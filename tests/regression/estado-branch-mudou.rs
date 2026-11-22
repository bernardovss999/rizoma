//! A conversa não avisava quando a pasta saía da branch em que o turno rodou, nem oferecia restaurar.
use super::{banner_branch, chave_branch};

#[test]
fn avisa_so_quando_a_branch_diverge_e_nao_foi_dispensada() {
    assert!(banner_branch(Some("main"), Some("main"), false, false).is_none());
    assert!(banner_branch(Some(""), Some("dev"), false, false).is_none());
    assert!(banner_branch(None, Some("dev"), false, false).is_none());
    let aviso = banner_branch(Some("feature"), Some("main"), false, false).unwrap();
    assert_eq!(aviso.titulo, "A branch mudou de feature");
    assert!(aviso.dica.contains("feature") && aviso.dica.contains("main"));
    assert_eq!(aviso.acao, "Restaurar branch");
    assert!(banner_branch(Some("feature"), Some("main"), true, false).is_none());
    let restaurando = banner_branch(Some("feature"), Some("main"), false, true).unwrap();
    assert_eq!(restaurando.acao, "Restaurando…");
    assert_ne!(chave_branch("t", "feature", "main"), chave_branch("t", "feature", "dev"));
}
