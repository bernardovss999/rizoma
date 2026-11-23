// Reações do Linear: emoji e nome curto viram o mesmo tipo, agrupamento com "eu reagi", documentos e plano de reagir/desreagir (LinearIssueTracker.ts).
use crate::contratos::linear_reacoes::*;
use serde_json::json;

#[test]
fn emoji_e_nome_curto_e_agrupamento() {
    assert_eq!(content_by_emoji("👍"), Some("thumbs-up"));
    assert_eq!(content_by_emoji("+1"), Some("thumbs-up"));
    assert_eq!(content_by_emoji("tada"), Some("hooray"));
    assert_eq!(content_by_emoji("party_parrot"), None);
    let r = vec![
        json!({"id": "r1", "emoji": "+1", "user": {"id": "eu", "name": "Eu"}}),
        json!({"id": "r2", "emoji": "👍", "user": {"id": "u2", "name": "Ana", "displayName": "ana"}}),
        json!({"id": "r3", "emoji": "rocket", "user": null}),
        json!({"id": "r4", "emoji": "custom", "user": {"id": "u3"}}),
    ];
    let g = to_reactions(&r, Some("eu"));
    assert_eq!(g, vec![
        IssueReaction { content: "thumbs-up".into(), count: 2, actors: vec!["ana".into()], viewer_has_reacted: true },
        IssueReaction { content: "rocket".into(), count: 1, actors: vec![], viewer_has_reacted: false },
    ]);
}

#[test]
fn documentos_variaveis_e_plano() {
    assert!(doc_issue_reactions().contains("issue(id:$id){reactions{...LinearReaction}}"));
    assert!(doc_comment_reactions().contains("comment(id:$id){issue{id}reactions"));
    assert_eq!(reaction_create_variables(Some("i1"), None, "heart").unwrap(), json!({"input": {"emoji": "❤️", "issueId": "i1"}}));
    assert_eq!(reaction_create_variables(Some("i1"), Some("c1"), "eyes").unwrap()["input"]["commentId"], "c1");
    assert_eq!(reaction_create_variables(None, None, "eyes"), None);
    let reacoes = vec![json!({"id": "minha", "emoji": "eyes", "user": {"id": "eu"}}), json!({"id": "dela", "emoji": "eyes", "user": {"id": "u2"}})];
    assert_eq!(plan_set_reaction("i1", false, true, None, Some("eu"), "eyes"), PlanoReacao::Criar);
    assert_eq!(plan_set_reaction("i1", true, true, Some(("i1", &reacoes)), Some("eu"), "eyes"), PlanoReacao::Criar);
    assert_eq!(plan_set_reaction("i1", true, true, Some(("outra", &reacoes)), Some("eu"), "eyes"), PlanoReacao::ComentarioDeOutraIssue);
    assert_eq!(plan_set_reaction("i1", false, false, Some(("i1", &reacoes)), Some("eu"), "eyes"), PlanoReacao::Apagar("minha".into()));
    assert_eq!(plan_set_reaction("i1", false, false, Some(("i1", &reacoes)), Some("eu"), "heart"), PlanoReacao::Nada);
}
