//! Prateleira das conversas assentadas antigas (T3 `packages/client-runtime/src/state/olderSettledThreads.ts`,
//! a parte de lógica; os átomos e a leitura paginada por RPC são espelho do servidor).
//!
//! O instantâneo omite as conversas assentadas antes de um corte e conta quantas ficaram de fora
//! por projeto. Aqui: ordem estável dos escopos, a chave que muda sempre que a contagem pode mudar,
//! a fronteira da prateleira entre ambientes (a mais alta de quem ainda pode carregar), se uma
//! linha pode aparecer, quantas antigas o cliente não tem e quais páginas ler a seguir.

use std::collections::{BTreeMap, HashMap};

use crate::contratos::formato_uso::instant_iso;

pub const OLDER_SETTLED_PAGE_SIZE: usize = 25;

/// Linhagem da conversa: subagentes e conversas laterais vivem dentro da mãe, nunca nas listas.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Linhagem {
    pub relationship_to_parent: Option<String>,
    pub side_chat: bool,
}

pub fn is_listed_thread_lineage(l: &Linhagem) -> bool {
    l.relationship_to_parent.as_deref() != Some("subagent") && !l.side_chat
}

/// O que a prateleira lê de uma conversa (datas em ms desde a época).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinhaAssentada {
    pub id: String,
    pub project_id: String,
    pub lineage: Linhagem,
    pub settled_override: Option<String>,
    pub settled_at: Option<i64>,
    pub created_at: i64,
}

/// `isOlderSettledThreadShell`.
pub fn is_older_settled_thread(t: &LinhaAssentada, before_ms: i64) -> bool {
    is_listed_thread_lineage(&t.lineage) && t.settled_override.as_deref() == Some("settled") && t.settled_at.is_some_and(|s| s < before_ms)
}

/// Onde o instantâneo cortou e quantas antigas há por projeto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OlderSettled {
    pub before: String,
    pub before_ms: i64,
    pub counts: BTreeMap<String, usize>,
}

/// Os projetos do escopo num ambiente, ou `None` para todos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OlderSettledScope {
    pub environment_id: String,
    pub project_ids: Option<Vec<String>>,
}

/// Cursor de página na ordem do servidor (assentada desc, id asc).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub settled_at: String,
    pub thread_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusPaginas {
    Ready,
    Pending,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OlderSettledPages {
    pub reads: usize,
    /// `None`: nada mais carrega (tudo carregado, ou a sessão não tem instantâneo).
    pub frontier: Option<Cursor>,
    pub status: StatusPaginas,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfEnvironment {
    pub older: Option<OlderSettled>,
    pub pages: OlderSettledPages,
}

/// Escopos numa ordem só, para a prateleira manter as páginas quando a ordem dos projetos muda.
pub fn sort_older_settled_scopes(scopes: &[OlderSettledScope]) -> Vec<OlderSettledScope> {
    let mut out: Vec<OlderSettledScope> = scopes
        .iter()
        .map(|s| OlderSettledScope {
            environment_id: s.environment_id.clone(),
            project_ids: s.project_ids.as_ref().map(|p| {
                let mut v = p.clone();
                v.sort();
                v
            }),
        })
        .collect();
    out.sort_by(|a, b| a.environment_id.cmp(&b.environment_id));
    out
}

/// Muda sempre que a contagem antiga pode mudar: qualquer remoção (pela maior sequência), uma
/// linha antiga que chega, muda ou troca de projeto, ou uma linha velha que chega fora do conjunto.
pub fn older_settled_count_key(threads: &[LinhaAssentada], before_ms: i64, removed_at: &HashMap<String, u64>) -> String {
    let last_removal = removed_at.values().copied().max().unwrap_or(0);
    let mut rows: Vec<String> = Vec::new();
    for t in threads {
        if !is_listed_thread_lineage(&t.lineage) {
            continue;
        }
        let older = is_older_settled_thread(t, before_ms);
        if older || t.created_at < before_ms {
            rows.push(format!("{}:{}:{}", t.id, t.project_id, if older { 1 } else { 0 }));
        }
    }
    rows.sort();
    format!("{last_removal}|{}", rows.join(","))
}

fn at_or_above_cursor(id: &str, settled_at: Option<i64>, cursor: &Cursor) -> bool {
    let Some(ms) = settled_at else { return true };
    let s = instant_iso(ms);
    !(s < cursor.settled_at || cursor.thread_id.as_deref().is_some_and(|c| s == cursor.settled_at && id > c))
}

/// A fronteira da prateleira: a mais alta entre os ambientes que ainda podem carregar. Ambiente
/// com falha não segura ninguém.
pub fn settled_shelf_frontier(environments: &[ShelfEnvironment]) -> Option<Cursor> {
    let mut highest: Option<Cursor> = None;
    for e in environments {
        let (Some(_), Some(frontier)) = (&e.older, &e.pages.frontier) else { continue };
        if e.pages.status == StatusPaginas::Failed {
            continue;
        }
        // Empate na hora: cursor com id para acima do sem id, e id menor mais alto.
        let melhor = match &highest {
            None => true,
            Some(h) => {
                frontier.settled_at > h.settled_at
                    || (frontier.settled_at == h.settled_at && frontier.thread_id.is_some() && (h.thread_id.is_none() || frontier.thread_id < h.thread_id))
            }
        };
        if melhor {
            highest = Some(frontier.clone());
        }
    }
    highest
}

/// Se a prateleira pode listar a linha: na fronteira ou acima.
pub fn is_listed_settled_thread(id: &str, settled_at: Option<i64>, frontier: Option<&Cursor>) -> bool {
    frontier.map_or(true, |f| at_or_above_cursor(id, settled_at, f))
}

/// Antigas no escopo que o cliente não tem: contagens do servidor menos as antigas que ele tem.
pub fn unloaded_older_settled_count(older_settled: impl Fn(&str) -> Option<OlderSettled>, scopes: &[OlderSettledScope], threads: &[(String, LinhaAssentada)]) -> usize {
    let mut unloaded: i64 = 0;
    for scope in scopes {
        let Some(older) = older_settled(&scope.environment_id) else { continue };
        match &scope.project_ids {
            None => unloaded += older.counts.values().sum::<usize>() as i64,
            Some(ids) => {
                for p in ids {
                    unloaded += *older.counts.get(p).unwrap_or(&0) as i64;
                }
            }
        }
        for (env, t) in threads {
            if *env == scope.environment_id && scope.project_ids.as_ref().map_or(true, |ids| ids.contains(&t.project_id)) && is_older_settled_thread(t, older.before_ms) {
                unloaded -= 1;
            }
        }
    }
    unloaded.max(0) as usize
}

/// Páginas a ler: enquanto a prateleira lista menos que `visible_count`, mais uma para cada
/// ambiente cuja fronteira é a da prateleira, quando as páginas dele carregaram. `None` = sem mudança.
pub fn wanted_older_settled_pages(
    requested: &BTreeMap<String, usize>,
    environments: &BTreeMap<String, ShelfEnvironment>,
    listed_count: usize,
    visible_count: usize,
) -> Option<BTreeMap<String, usize>> {
    if listed_count >= visible_count {
        return None;
    }
    let all: Vec<ShelfEnvironment> = environments.values().cloned().collect();
    let frontier = settled_shelf_frontier(&all)?;
    let mut next: Option<BTreeMap<String, usize>> = None;
    for (id, e) in environments {
        if e.older.is_none() || e.pages.status != StatusPaginas::Ready {
            continue;
        }
        let Some(f) = &e.pages.frontier else { continue };
        if *f != frontier {
            continue;
        }
        let n = next.get_or_insert_with(|| requested.clone());
        n.insert(id.clone(), requested.get(id).copied().unwrap_or(0) + 1);
    }
    next
}
