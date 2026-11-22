// Vários cliques viram um add e um remove; o que voltou ao host não é reenviado.
use crate::contratos::selecao_revisao::{change_batches, empty_selection, is_selected, selection_changes, toggle_selection};

fn pick(draft: &crate::contratos::selecao_revisao::SelectionDraft<String>, key: &str, host: &[&str]) -> crate::contratos::selecao_revisao::SelectionDraft<String> {
    toggle_selection(draft, key, key.to_owned(), host.contains(&key))
}

#[test]
fn selecao_colapsa_e_difere_do_host_no_fecho() {
    let host = ["bug"];
    let mut draft = empty_selection();
    for key in ["docs", "bug", "feature", "chore", "chore"] {
        draft = pick(&draft, key, &host);
    }
    assert!(!is_selected(&draft, "bug", true));
    assert!(is_selected(&draft, "docs", false));
    let changes = selection_changes(&draft, |key, _| host.contains(&key));
    assert_eq!(changes.add, vec!["docs".to_owned(), "feature".to_owned()]);
    assert_eq!(changes.remove, vec!["bug".to_owned()]);

    let voltou = pick(&pick(&empty_selection(), "bug", &host), "bug", &host);
    assert_eq!(voltou.len(), 0);
    let vazio = selection_changes(&voltou, |key, _| host.contains(&key));
    assert!(vazio.add.is_empty() && vazio.remove.is_empty());

    let aberto = pick(&pick(&empty_selection(), "docs", &host), "bug", &host);
    let refreshed = ["docs"];
    let nada = selection_changes(&aberto, |key, _| refreshed.contains(&key));
    assert!(nada.add.is_empty() && nada.remove.is_empty());

    let labels: Vec<_> = (0..26).map(|index| format!("label-{index}")).collect();
    let tamanhos: Vec<_> = change_batches(&labels).iter().map(Vec::len).collect();
    assert_eq!(tamanhos, vec![25, 1]);
    assert!(change_batches::<String>(&[]).is_empty());
}
