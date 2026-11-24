// Busca digitada de PRs, reações de PR, suporte de item V2 e atividade de ferramenta (portes dos *.test.ts do T3).
use crate::contratos::reacoes_pr::*;
use serde_json::json;
use std::collections::HashMap;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn reacao(c: ConteudoReacao, n: u32, atores: &[&str], eu: bool) -> ReacaoPr {
    ReacaoPr { content: c, count: n, actors: s(atores), viewer_has_reacted: eu }
}

#[test]
fn reacoes_de_pr_permissao_pendentes_e_dica() {
    assert!(can_react_pull_request_comment("gitcafe", true, "issue-comment"));
    assert!(can_react_pull_request_comment("gitcafe", true, "review-comment"));
    assert!(can_react_pull_request_comment("github", true, "review"));
    assert!(!can_react_pull_request_comment("gitcafe", true, "review"));
    assert!(!can_react_pull_request_comment("github", false, "issue-comment"));
    use ConteudoReacao::*;
    let p = |v: &[(ConteudoReacao, bool)]| v.iter().cloned().collect::<HashMap<_, _>>();
    assert_eq!(
        apply_pending_pull_request_reactions(&[reacao(Rocket, 2, &["a", "b"], false)], &p(&[(ThumbsUp, true)])),
        vec![reacao(ThumbsUp, 1, &[], true), reacao(Rocket, 2, &["a", "b"], false)]
    );
    assert_eq!(apply_pending_pull_request_reactions(&[reacao(Heart, 2, &["a", "b"], false)], &p(&[(Heart, true)])), vec![reacao(Heart, 3, &["a", "b"], true)]);
    assert_eq!(apply_pending_pull_request_reactions(&[reacao(Heart, 2, &["a", "b"], true)], &p(&[(Heart, false)])), vec![reacao(Heart, 1, &["a", "b"], false)]);
    assert_eq!(apply_pending_pull_request_reactions(&[reacao(Heart, 1, &["octocat"], true)], &p(&[(Heart, false)])), vec![]);
    let r = vec![reacao(Heart, 3, &["octocat"], true)];
    assert_eq!(apply_pending_pull_request_reactions(&r, &p(&[(Heart, true)])), r);
    assert_eq!(apply_pending_pull_request_reactions(&[], &p(&[(Heart, false)])), vec![]);
    assert_eq!(pull_request_reactions_signature(&[reacao(Heart, 3, &[], true), reacao(Eyes, 1, &[], false)]), "heart:3:1 eyes:1:0");
    assert_eq!(pull_request_reaction_emoji(Rocket), "🚀");
    assert_eq!(pull_request_reaction_tooltip(&reacao(Heart, 2, &["ana"], true), "pt-BR"), "Você e ana reagiram com o emoji de coração");
    assert_eq!(pull_request_reaction_tooltip(&reacao(Eyes, 6, &["a", "b", "c", "d"], false), "pt-BR"), "a, b, c e 3 outras pessoas reagiram com o emoji de olhos");
    assert_eq!(pull_request_reaction_tooltip(&reacao(Eyes, 1, &[], false), "pt-BR"), "1 pessoa reagiu com o emoji de olhos");
}

