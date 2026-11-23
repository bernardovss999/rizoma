// Pontuação e inserção ordenada da busca (porte do searchRanking.test.ts do T3).
use crate::contratos::ranking_busca::*;

fn e<'a>(value: &'a str, query: &'a str, marcadores: &'a [&'a str]) -> EntradaPontuacao<'a> {
    EntradaPontuacao { value, query, exact_base: 0, prefix_base: Some(10), boundary_base: Some(20), includes_base: Some(30), boundary_markers: Some(marcadores), ..Default::default() }
}

#[test]
fn fronteira_vence_contem_e_subsequencia_justa_vence_espalhada() {
    let b = score_query_match(&e("gh-fix-ci", "fix", &["-"])).unwrap();
    let c = score_query_match(&e("highfixci", "fix", &["-"])).unwrap();
    assert!(b < c);
    assert_eq!(score_query_match(&e("fix", "fix", &["-"])), Some(0));
    assert_eq!(score_query_match(&e("fixes", "fix", &["-"])), Some(12));
    assert_eq!(score_query_match(&e("", "fix", &["-"])), None);
    let compacta = score_subsequence_match("ghfixci", "gfc", false).unwrap();
    let espalhada = score_subsequence_match("github-fix-ci", "gfc", false).unwrap();
    assert!(compacta < espalhada);
    assert_eq!(score_subsequence_match("abc", "", false), Some(0));
    assert_eq!(score_subsequence_match("abc", "abd", false), None);
    assert_eq!(normalize_search_query("  @Foo ", Some(&|s: &str| s.trim_start_matches('@'))), "foo");
    assert_eq!(normalize_search_query("   ", None), "");
}

#[test]
fn insercao_mantem_os_melhores_dentro_do_limite() {
    let r = |i: &str, s: i64| ResultadoRanqueado { item: i.to_owned(), score: s, tie_breaker: i.to_owned() };
    let mut lista = vec![r("b", 20), r("d", 40)];
    insert_ranked_search_result(&mut lista, r("a", 10), 2);
    insert_ranked_search_result(&mut lista, r("c", 30), 2);
    assert_eq!(lista.iter().map(|x| x.item.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    insert_ranked_search_result(&mut lista, r("z", 10), 0);
    assert_eq!(lista.len(), 2);
}
