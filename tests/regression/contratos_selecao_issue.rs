// Seletor de etiquetas e responsáveis da issue: uma escrita do conjunto inteiro ao fechar, e escrita falha.
// Porte de packages/client-runtime/src/issueSelection.test.ts.
use crate::contratos::selecao_issue::*;
use crate::contratos::selecao_revisao::{empty_selection, toggle_selection};

fn et(n: &str) -> Etiqueta {
    Etiqueta { name: n.into() }
}
fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn escreve_o_conjunto_de_etiquetas_uma_vez() {
    let detalhe = s(&["bug", "ui"]);
    let d = toggle_selection(&empty_selection(), "bug", et("bug"), true);
    let d = toggle_selection(&d, "docs", et("docs"), false);
    assert_eq!(issue_labels_after_picks(&detalhe, &d), Some(s(&["ui", "docs"])));
    // Escolhas que se anulam não escrevem nada.
    let d = toggle_selection(&d, "bug", et("bug"), true);
    let d = toggle_selection(&d, "docs", et("docs"), false);
    assert_eq!(issue_labels_after_picks(&detalhe, &d), None);
}

#[test]
fn responsaveis_por_login_e_novos_por_id() {
    let detalhe = s(&["Theo", "ana"]);
    let r = |id: &str, login: &str| Responsavel { id: id.into(), login: login.into() };
    let d = toggle_selection(&empty_selection(), "ana", r("u2", "ANA"), true);
    let d = toggle_selection(&d, "zed", r("u3", "zed"), false);
    assert_eq!(issue_assignees_after_picks(&detalhe, &d), Some(s(&["Theo", "u3"])));
    assert!(issue_assignee_held(&detalhe, &r("x", "theo")));
}

#[test]
fn segunda_escrita_se_apoia_na_primeira_ate_a_releitura() {
    let velho = s(&["bug"]);
    let mut p: EscolhasIssue<Etiqueta> = issue_picks_for(&no_issue_picks(), 1, true);
    p.rascunho = toggle_selection(&p.rascunho, "docs", et("docs"), false);
    p.versao_rascunho += 1;
    let depois = issue_labels_after_picks(&velho, &p.rascunho);
    let primeira = issue_write_after_picks(depois.as_deref(), &velho, p.escrito.as_deref());
    assert_eq!(primeira, Some(s(&["bug", "docs"])));
    p.escrito = primeira;
    p.versao_escrita += 1;
    // Reaberto antes da releitura (mesma base): continua de onde parou.
    let mut q = issue_picks_for(&p, 1, true);
    q.rascunho = toggle_selection(&q.rascunho, "ui", et("ui"), false);
    q.versao_rascunho += 1;
    let depois = issue_labels_after_picks(&velho, &q.rascunho);
    assert_eq!(issue_write_after_picks(depois.as_deref(), &velho, q.escrito.as_deref()), Some(s(&["bug", "docs", "ui"])));
    // O mesmo conjunto já enviado não escreve de novo.
    assert_eq!(issue_write_after_picks(Some(&s(&["docs", "bug"])), &velho, Some(&s(&["bug", "docs"]))), None);
    // Leitura nova com o seletor fechado esquece as escolhas.
    let fresco = issue_picks_for(&q, 2, false);
    assert!(fresco.rascunho.is_empty());
    assert_eq!(fresco.escrito, None);
    // Aberto, mantém o rascunho para comparar com a leitura nova.
    assert_eq!(issue_picks_for(&q, 2, true).rascunho.len(), 2);
}

#[test]
fn escrita_falha_esquece_ou_mantem() {
    let mut enviado: EscolhasIssue<Etiqueta> = issue_picks_for(&no_issue_picks(), 1, true);
    enviado.rascunho = toggle_selection(&enviado.rascunho, "docs", et("docs"), false);
    enviado.versao_rascunho = 1;
    enviado.escrito = Some(s(&["bug", "docs"]));
    enviado.versao_escrita = 5;
    assert!(issue_picks_after_failed_write(&enviado, &enviado).rascunho.is_empty());
    // Escolheu de novo depois do envio: as escolhas ficam e a escrita é esquecida.
    let mut depois = enviado.clone();
    depois.rascunho = toggle_selection(&depois.rascunho, "ui", et("ui"), false);
    depois.versao_rascunho = 2;
    let mantido = issue_picks_after_failed_write(&depois, &enviado);
    assert_eq!(mantido.escrito, None);
    assert_eq!(issue_labels_after_picks(&s(&["bug"]), &mantido.rascunho), Some(s(&["bug", "docs", "ui"])));
    // Já reescrito por outro fechamento: fica como está.
    let mut reescrito = depois.clone();
    reescrito.versao_escrita = 6;
    assert_eq!(issue_picks_after_failed_write(&reescrito, &enviado), reescrito);
}
