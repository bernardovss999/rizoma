//! Reações do Linear (T3 `packages/issue-tracker-linear/src/server/LinearApi.graphql.ts` e
//! `LinearIssueTracker.ts`): os documentos GraphQL de ler, criar e apagar reação, a tradução entre o
//! emoji (o Linear recebe o emoji e responde com o nome curto) e o tipo de reação, o agrupamento
//! por tipo (contagem, quem reagiu, se eu reagi) e o plano de `setReaction`.

use serde_json::{json, Value};

pub const REACTION_CONTENTS: [&str; 8] = ["thumbs-up", "thumbs-down", "laugh", "hooray", "confused", "heart", "rocket", "eyes"];

fn emoji_de(content: &str) -> Option<&'static str> {
    Some(match content {
        "thumbs-up" => "👍",
        "thumbs-down" => "👎",
        "laugh" => "😄",
        "hooray" => "🎉",
        "confused" => "😕",
        "heart" => "❤️",
        "rocket" => "🚀",
        "eyes" => "👀",
        _ => return None,
    })
}

fn nome_curto_de(content: &str) -> Option<&'static str> {
    Some(match content {
        "thumbs-up" => "+1",
        "thumbs-down" => "-1",
        "laugh" => "smile",
        "hooray" => "tada",
        "confused" => "confused",
        "heart" => "heart",
        "rocket" => "rocket",
        "eyes" => "eyes",
        _ => return None,
    })
}

/// O tipo de reação pelo emoji ou pelo nome curto que o Linear devolve.
pub fn content_by_emoji(emoji: &str) -> Option<&'static str> {
    REACTION_CONTENTS.iter().copied().find(|c| emoji_de(c) == Some(emoji) || nome_curto_de(c) == Some(emoji))
}

/// O emoji que vai na escrita.
pub fn emoji_for_content(content: &str) -> Option<&'static str> {
    emoji_de(content)
}

const FRAG_REACAO: &str = "fragment LinearReaction on Reaction{id emoji user{...LinearUser}} fragment LinearUser on User{id name displayName email avatarUrl}";

/// `query T3IssueReactions`.
pub fn doc_issue_reactions() -> String {
    format!("query T3IssueReactions($id:String!){{issue(id:$id){{reactions{{...LinearReaction}}}}}} {FRAG_REACAO}")
}

/// `query T3CommentReactions`: a conversa a que o comentário pertence e as reações dele.
pub fn doc_comment_reactions() -> String {
    format!("query T3CommentReactions($id:String!){{comment(id:$id){{issue{{id}}reactions{{...LinearReaction}}}}}} {FRAG_REACAO}")
}

pub const DOC_REACTION_CREATE: &str = "mutation T3ReactionCreate($input:ReactionCreateInput!){reactionCreate(input:$input){success}}";
pub const DOC_REACTION_DELETE: &str = "mutation T3ReactionDelete($id:String!){reactionDelete(id:$id){success}}";

/// Variáveis de `reactionCreate`: na issue ou no comentário, com o emoji.
pub fn reaction_create_variables(issue_id: Option<&str>, comment_id: Option<&str>, content: &str) -> Option<Value> {
    let emoji = emoji_de(content)?;
    let mut input = json!({"emoji": emoji});
    match (issue_id, comment_id) {
        (_, Some(c)) => input["commentId"] = c.into(),
        (Some(i), None) => input["issueId"] = i.into(),
        (None, None) => return None,
    }
    Some(json!({"input": input}))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueReaction {
    pub content: String,
    pub count: u32,
    pub actors: Vec<String>,
    pub viewer_has_reacted: bool,
}

fn nome_do_usuario(u: &Value) -> Option<String> {
    ["displayName", "name", "email", "id"].iter().find_map(|k| u.get(*k).and_then(Value::as_str).map(str::to_string))
}

/// `toReactions`: agrupa por tipo; a minha conta, mas não entra entre os nomes; emoji desconhecido sai.
pub fn to_reactions(reacoes: &[Value], viewer_id: Option<&str>) -> Vec<IssueReaction> {
    let mut grupos: Vec<IssueReaction> = Vec::new();
    for r in reacoes {
        let Some(content) = r.get("emoji").and_then(Value::as_str).and_then(content_by_emoji) else { continue };
        let usuario = r.get("user").filter(|u| !u.is_null());
        let minha = usuario.and_then(|u| u.get("id")).and_then(Value::as_str).is_some_and(|id| Some(id) == viewer_id);
        let ator: Vec<String> = if minha { vec![] } else { usuario.and_then(nome_do_usuario).into_iter().collect() };
        match grupos.iter_mut().find(|g| g.content == content) {
            Some(g) => {
                g.count += 1;
                g.actors.extend(ator);
                g.viewer_has_reacted |= minha;
            }
            None => grupos.push(IssueReaction { content: content.to_string(), count: 1, actors: ator, viewer_has_reacted: minha }),
        }
    }
    grupos
}

/// O que `setReaction` faz.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanoReacao {
    Criar,
    Apagar(String),
    Nada,
    ComentarioDeOutraIssue,
}

/// `setReaction`: reagir cria (a reação do comentário só depois de provar que ele é desta issue);
/// tirar apaga a minha reação daquele tipo, se houver. `assunto` = (issue do comentário, reações).
pub fn plan_set_reaction(issue_id: &str, eh_comentario: bool, reagir: bool, assunto: Option<(&str, &[Value])>, viewer_id: Option<&str>, content: &str) -> PlanoReacao {
    if eh_comentario || !reagir {
        let Some((dono, reacoes)) = assunto else { return PlanoReacao::Nada };
        if dono != issue_id {
            return PlanoReacao::ComentarioDeOutraIssue;
        }
        if reagir {
            return PlanoReacao::Criar;
        }
        let minha = reacoes.iter().find(|r| {
            r.get("emoji").and_then(Value::as_str).and_then(content_by_emoji) == Some(content) && r.get("user").and_then(|u| u.get("id")).and_then(Value::as_str).is_some_and(|id| Some(id) == viewer_id)
        });
        return match minha.and_then(|r| r.get("id")).and_then(Value::as_str) {
            Some(id) => PlanoReacao::Apagar(id.to_string()),
            None => PlanoReacao::Nada,
        };
    }
    PlanoReacao::Criar
}
