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

/// `canReactPullRequestComment`: precisa da capacidade; no GitCafe o resumo de revisão não aceita reação.
pub fn can_react_pull_request_comment(provedor: &str, reacoes: bool, tipo_comentario: &str) -> bool {
    reacoes && !(provedor == "gitcafe" && tipo_comentario == "review")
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

/// Entidade da projeção V2: só o id e os vínculos que a resolução usa.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntidadeV2 {
    pub id: String,
    /// `runId` (tentativas), `providerSessionId` (thread do provedor) ou `transferId` (passagem de contexto).
    pub vinculo: Option<String>,
    /// `runtimeRequestId` do nó.
    pub pedido: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemTurnoV2 {
    pub id: String,
    pub tipo: String,
    pub run_id: Option<String>,
    pub node_id: Option<String>,
    pub provider_thread_id: Option<String>,
    pub provider_turn_id: Option<String>,
    /// `requestId`, `checkpointId`, `subagentId` ou `contextHandoffId`, conforme o tipo.
    pub alvo: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemVisivelV2 {
    pub source_item_id: String,
    pub item: ItemTurnoV2,
}

#[derive(Clone, Debug, Default)]
pub struct ProjecaoV2 {
    pub turn_items: Vec<ItemTurnoV2>,
    pub visible_turn_items: Vec<ItemVisivelV2>,
    pub runs: Vec<EntidadeV2>,
    pub attempts: Vec<EntidadeV2>,
    pub nodes: Vec<EntidadeV2>,
    pub provider_sessions: Vec<EntidadeV2>,
    pub provider_threads: Vec<EntidadeV2>,
    pub provider_turns: Vec<EntidadeV2>,
    pub runtime_requests: Vec<EntidadeV2>,
    pub checkpoints: Vec<EntidadeV2>,
    pub subagents: Vec<EntidadeV2>,
    pub context_handoffs: Vec<EntidadeV2>,
    pub context_transfers: Vec<EntidadeV2>,
}

#[derive(Clone, Debug, Default)]
pub struct SuporteItemV2<'a> {
    pub item: Option<&'a ItemTurnoV2>,
    pub run: Option<&'a EntidadeV2>,
    pub attempts: Vec<&'a EntidadeV2>,
    pub node: Option<&'a EntidadeV2>,
    pub provider_session: Option<&'a EntidadeV2>,
    pub provider_thread: Option<&'a EntidadeV2>,
    pub provider_turn: Option<&'a EntidadeV2>,
    pub runtime_request: Option<&'a EntidadeV2>,
    pub checkpoint: Option<&'a EntidadeV2>,
    pub subagent: Option<&'a EntidadeV2>,
    pub context_handoff: Option<&'a EntidadeV2>,
    pub context_transfer: Option<&'a EntidadeV2>,
}

fn acha<'a>(lista: &'a [EntidadeV2], id: Option<&String>) -> Option<&'a EntidadeV2> {
    let id = id?;
    lista.iter().find(|e| &e.id == id)
}

/// `resolveV2ItemSupport`: liga o item à execução, ao provedor e ao pedido, mantendo a identidade.
pub fn resolve_v2_item_support<'a>(p: &'a ProjecaoV2, item_id: &str) -> SuporteItemV2<'a> {
    let item = p
        .turn_items
        .iter()
        .find(|i| i.id == item_id)
        .or_else(|| p.visible_turn_items.iter().find(|v| v.source_item_id == item_id).map(|v| &v.item));
    let Some(item) = item else { return SuporteItemV2::default() };
    let run = acha(&p.runs, item.run_id.as_ref());
    let attempts = match &item.run_id {
        None => vec![],
        Some(r) => p.attempts.iter().filter(|a| a.vinculo.as_ref() == Some(r)).collect(),
    };
    let node = acha(&p.nodes, item.node_id.as_ref());
    let provider_thread = acha(&p.provider_threads, item.provider_thread_id.as_ref());
    let provider_session = acha(&p.provider_sessions, provider_thread.and_then(|t| t.vinculo.as_ref()));
    let provider_turn = acha(&p.provider_turns, item.provider_turn_id.as_ref());
    let pedido = if item.tipo == "approval_request" || item.tipo == "user_input_request" {
        item.alvo.as_ref()
    } else {
        node.and_then(|n| n.pedido.as_ref())
    };
    let runtime_request = acha(&p.runtime_requests, pedido);
    let so = |tipo: &str, lista: &'a [EntidadeV2]| if item.tipo == tipo { acha(lista, item.alvo.as_ref()) } else { None };
    let checkpoint = so("checkpoint", &p.checkpoints);
    let subagent = so("subagent", &p.subagents);
    let context_handoff = so("handoff", &p.context_handoffs);
    let context_transfer = acha(&p.context_transfers, context_handoff.and_then(|h| h.vinculo.as_ref()));
    SuporteItemV2 {
        item: Some(item),
        run,
        attempts,
        node,
        provider_session,
        provider_thread,
        provider_turn,
        runtime_request,
        checkpoint,
        subagent,
        context_handoff,
        context_transfer,
    }
}

fn mesmo<T>(a: Option<&T>, b: Option<&T>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => std::ptr::eq(x, y),
        _ => false,
    }
}

/// `v2ItemSupportEqual`: igualdade por identidade, entidade a entidade.
pub fn v2_item_support_equal(a: &SuporteItemV2, b: &SuporteItemV2) -> bool {
    mesmo(a.item, b.item)
        && mesmo(a.run, b.run)
        && a.attempts.len() == b.attempts.len()
        && a.attempts.iter().zip(&b.attempts).all(|(x, y)| std::ptr::eq(*x, *y))
        && mesmo(a.node, b.node)
        && mesmo(a.provider_session, b.provider_session)
        && mesmo(a.provider_thread, b.provider_thread)
        && mesmo(a.provider_turn, b.provider_turn)
        && mesmo(a.runtime_request, b.runtime_request)
        && mesmo(a.checkpoint, b.checkpoint)
        && mesmo(a.subagent, b.subagent)
        && mesmo(a.context_handoff, b.context_handoff)
        && mesmo(a.context_transfer, b.context_transfer)
}
