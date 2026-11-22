// Porte de useRemoveClonedProject do T3: remover o projeto recém-acrescentado recusa se uma conversa nasceu nele e só volta ao início quando a tela mostrava o rascunho dele.
use crate::contratos::projeto_remover::remover;
use crate::local::Project;

fn p(id: &str) -> Project {
    Project { id: id.into(), title: format!("Projeto {id}"), origins: Vec::new() }
}

#[test]
fn recusa_quando_ja_existe_conversa_no_projeto() {
    let erro = remover(&[p("a"), p("b")], "a", &["a", "b"], None).unwrap_err();
    assert_eq!(erro, "Falha ao remover o projeto: Projeto a já tem 1 conversa. Apague ou mova antes.");
}

#[test]
fn remove_limpa_o_rascunho_e_volta_ao_inicio_so_se_era_o_rascunho_na_tela() {
    let feito = remover(&[p("a"), p("b")], "a", &["b"], Some("a")).unwrap();
    assert_eq!(feito.projetos, vec![p("b")]);
    assert!(feito.limpar_rascunho && feito.voltar_ao_inicio);
    let outro = remover(&[p("a"), p("b")], "a", &[], Some("b")).unwrap();
    assert!(!outro.voltar_ao_inicio);
    assert!(remover(&[p("b")], "a", &[], None).is_err());
}
