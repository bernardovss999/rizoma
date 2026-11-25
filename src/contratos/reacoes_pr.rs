//! Reações em comentários de PR (`packages/client-runtime/src/pullRequestReactions.ts`): quem pode reagir,
//! ordem e emoji, dica "Você, a e 2 outras pessoas reagiram com…", assinatura e reações pendentes por cima do
//! que o host informou.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::idiomas::format_conjunction_list;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConteudoReacao {
    ThumbsUp,
    ThumbsDown,
    Laugh,
    Hooray,
    Confused,
    Heart,
    Rocket,
    Eyes,
}

pub const PULL_REQUEST_REACTION_ORDER: [ConteudoReacao; 8] = [
    ConteudoReacao::ThumbsUp,
    ConteudoReacao::ThumbsDown,
    ConteudoReacao::Laugh,
    ConteudoReacao::Hooray,
    ConteudoReacao::Confused,
    ConteudoReacao::Heart,
    ConteudoReacao::Rocket,
    ConteudoReacao::Eyes,
];

impl ConteudoReacao {
    /// Valor do contrato (`thumbs-up`...).
    pub fn valor(self) -> &'static str {
        match self {
            Self::ThumbsUp => "thumbs-up",
            Self::ThumbsDown => "thumbs-down",
            Self::Laugh => "laugh",
            Self::Hooray => "hooray",
            Self::Confused => "confused",
            Self::Heart => "heart",
            Self::Rocket => "rocket",
            Self::Eyes => "eyes",
        }
    }
}

pub fn pull_request_reaction_emoji(c: ConteudoReacao) -> &'static str {
    match c {
        ConteudoReacao::ThumbsUp => "👍",
        ConteudoReacao::ThumbsDown => "👎",
        ConteudoReacao::Laugh => "😄",
        ConteudoReacao::Hooray => "🎉",
        ConteudoReacao::Confused => "😕",
        ConteudoReacao::Heart => "❤️",
        ConteudoReacao::Rocket => "🚀",
        ConteudoReacao::Eyes => "👀",
    }
}

/// Nome do emoji, em pt-BR.
pub fn pull_request_reaction_name(c: ConteudoReacao) -> &'static str {
    match c {
        ConteudoReacao::ThumbsUp => "joinha",
        ConteudoReacao::ThumbsDown => "polegar para baixo",
        ConteudoReacao::Laugh => "risada",
        ConteudoReacao::Hooray => "viva",
        ConteudoReacao::Confused => "confuso",
        ConteudoReacao::Heart => "coração",
        ConteudoReacao::Rocket => "foguete",
        ConteudoReacao::Eyes => "olhos",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReacaoPr {
    pub content: ConteudoReacao,
    pub count: u32,
    pub actors: Vec<String>,
    pub viewer_has_reacted: bool,
}

const NAMED_ACTOR_LIMIT: usize = 3;

fn count_remainder(n: u32, nomeado: bool) -> String {
    match (nomeado, n) {
        (true, 1) => "1 outra pessoa".to_owned(),
        (true, n) => format!("{n} outras pessoas"),
        (false, 1) => "1 pessoa".to_owned(),
        (false, n) => format!("{n} pessoas"),
    }
}

/// `pullRequestReactionTooltip`: o host omite quem vê; "Você" entra só se a contagem tiver espaço.
pub fn pull_request_reaction_tooltip(r: &ReacaoPr, locale: &str) -> String {
    let espaco = (r.actors.len() as u32) < r.count;
    let mut nomes: Vec<String> = Vec::new();
    if r.viewer_has_reacted && espaco {
        nomes.push("Você".to_owned());
    }
    nomes.extend(r.actors.iter().cloned());
    nomes.truncate(NAMED_ACTOR_LIMIT.min(r.count as usize));
    let outros = r.count.saturating_sub(nomes.len() as u32);
    let mut partes = nomes.clone();
    if outros > 0 {
        partes.push(count_remainder(outros, !nomes.is_empty()));
    }
    let refs: Vec<&str> = partes.iter().map(String::as_str).collect();
    let lista = format_conjunction_list(&refs, locale);
    let verbo = if r.count <= 1 { "reagiu" } else { "reagiram" };
    format!("{lista} {verbo} com o emoji de {}", pull_request_reaction_name(r.content))
}

/// `pullRequestReactionsSignature`: muda quando o host informa reações diferentes, para zerar as pendentes.
pub fn pull_request_reactions_signature(rs: &[ReacaoPr]) -> String {
    rs.iter()
        .map(|r| format!("{}:{}:{}", r.content.valor(), r.count, if r.viewer_has_reacted { 1 } else { 0 }))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `applyPendingPullRequestReactions`: cada alternância pendente por cima do que o host disse, na ordem do seletor.
pub fn apply_pending_pull_request_reactions(rs: &[ReacaoPr], pendentes: &HashMap<ConteudoReacao, bool>) -> Vec<ReacaoPr> {
    if pendentes.is_empty() {
        return rs.to_vec();
    }
    let mut por: HashMap<ConteudoReacao, ReacaoPr> = rs.iter().map(|r| (r.content, r.clone())).collect();
    for (&c, &reagiu) in pendentes {
        match por.get(&c).cloned() {
            None => {
                if reagiu {
                    por.insert(c, ReacaoPr { content: c, count: 1, actors: vec![], viewer_has_reacted: true });
                }
            }
            Some(atual) => {
                if atual.viewer_has_reacted == reagiu {
                    continue;
                }
                let n = atual.count as i64 + if reagiu { 1 } else { -1 };
                if n <= 0 {
                    por.remove(&c);
                } else {
                    por.insert(c, ReacaoPr { count: n as u32, viewer_has_reacted: reagiu, ..atual });
                }
            }
        }
    }
    PULL_REQUEST_REACTION_ORDER.iter().filter_map(|c| por.remove(c)).collect()
}

// ---------------------------------------------------------------------------------------------------------
// Suporte de um item da linha do tempo (`packages/client-runtime/src/state/itemSupport.ts`).
// ---------------------------------------------------------------------------------------------------------

#[cfg(test)]
/// `canReactPullRequestComment`: precisa da capacidade; no GitCafe o resumo de revisão não aceita reação.
pub fn can_react_pull_request_comment(provedor: &str, reacoes: bool, tipo_comentario: &str) -> bool {
    reacoes && !(provedor == "gitcafe" && tipo_comentario == "review")
}
