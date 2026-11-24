// Duplo clique na resposta seleciona a palavra (triplo, a linha) e a barra Citar aparece na hora (T3 #33221).
use crate::t3::paridade_b::selecao_clique::{linha_em, palavra_em};

#[test]
fn duplo_clique_pega_a_palavra_inteira() {
    let t = "Use o comando cargo-test agora.";
    assert_eq!(palavra_em(t, 8), (6, 13), "no meio de \"comando\"");
    assert_eq!(palavra_em(t, 16), (14, 24), "hífen fica na palavra");
    assert_eq!(palavra_em(t, 13), (6, 13), "logo depois da palavra ainda é a palavra");
    assert_eq!(palavra_em("a , b", 2), (2, 3), "na pontuação solta, só ela");
    assert_eq!(palavra_em("ação rápida", 1), (0, 4), "acentos contam como letra");
    assert_eq!(palavra_em("", 0), (0, 0));
}

#[test]
fn triplo_clique_pega_a_linha() {
    let t = "primeira linha\nsegunda linha\nterceira";
    assert_eq!(linha_em(t, 18), (15, 28));
    assert_eq!(linha_em(t, 0), (0, 14));
    assert_eq!(linha_em(t, t.chars().count()), (29, 37));
}
