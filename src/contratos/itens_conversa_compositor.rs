//! Conversas e máquinas que o `@` do compositor oferece (T3 `packages/client-runtime/src/composerThreadItems.ts`).
//!
//! Casadas e ordenadas como na paleta (`busca_paleta`), sem subagentes nem conversas laterais dos
//! outros; no máximo 5. A conversa lateral da própria conversa só entra se já tem mensagem.

use std::collections::BTreeMap;

use crate::contratos::busca_paleta::{fold_search_query, rank_search_items, score_thread_search, ThreadOpenStats, ThreadSearchOptions, ThreadSearchSubject};
use crate::contratos::formato_uso::parse_instant;

const COMPOSER_THREAD_RESULT_LIMIT: usize = 5;

/// `OrchestrationV2AppThreadLineage`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadLineage {
    pub root_thread_id: String,
    pub parent_thread_id: Option<String>,
    pub relationship_to_parent: Option<String>,
    pub side_chat: bool,
}

/// `isListedThreadLineage`: subagentes e conversas laterais moram dentro da conversa-mãe.
pub fn is_listed_thread_lineage(l: &ThreadLineage) -> bool {
    l.relationship_to_parent.as_deref() != Some("subagent") && !l.side_chat
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComposerThreadCandidate {
    pub environment_id: String,
    pub id: String,
    pub title: String,
    pub branch: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub latest_user_message_at: Option<String>,
    pub opens: Option<ThreadOpenStats>,
    pub archived_at: Option<String>,
    pub lineage: ThreadLineage,
}

/// O assunto de busca da conversa (`threadSearchSubject(shell, null)`): atividade é a última
/// mensagem do usuário, senão a criação.
pub fn thread_search_subject(c: &ComposerThreadCandidate) -> ThreadSearchSubject {
    let atividade = c.latest_user_message_at.as_deref().and_then(parse_instant).or_else(|| parse_instant(&c.created_at)).or_else(|| parse_instant(&c.updated_at));
    ThreadSearchSubject {
        id: Some(c.id.clone()),
        title: c.title.clone(),
        branch: c.branch.clone(),
        activity_at: atividade,
        opens: c.opens.clone(),
        ..Default::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerThreadItem {
    pub id: String,
    pub environment_id: String,
    pub thread_id: String,
    pub label: String,
    pub description: String,
}

pub struct ComposerThreadQuery<'a> {
    pub shells: &'a [ComposerThreadCandidate],
    pub environment_id: &'a str,
    /// As máquinas a que o ambiente do compositor se liga, pelo nome.
    pub linked_environments: &'a BTreeMap<String, String>,
    pub exclude_thread_id: Option<&'a str>,
    pub query: &'a str,
    pub now: i64,
}

/// `matchComposerThreadItems`.
pub fn match_composer_thread_items(q: &ComposerThreadQuery) -> Vec<ComposerThreadItem> {
    let consulta = fold_search_query(q.query);
    if consulta.is_empty() {
        return Vec::new();
    }
    let lateral_propria = |s: &ComposerThreadCandidate| {
        s.lineage.side_chat && s.environment_id == q.environment_id && s.lineage.parent_thread_id.as_deref() == q.exclude_thread_id && s.latest_user_message_at.is_some()
    };
    let candidatos: Vec<ComposerThreadCandidate> = q
        .shells
        .iter()
        .filter(|s| {
            (s.environment_id == q.environment_id || q.linked_environments.contains_key(&s.environment_id))
                && Some(s.id.as_str()) != q.exclude_thread_id
                && s.archived_at.is_none()
                && (is_listed_thread_lineage(&s.lineage) || lateral_propria(s))
        })
        .cloned()
        .collect();
    rank_search_items(&candidatos, |s, typos| score_thread_search(&consulta, &thread_search_subject(s), q.now, ThreadSearchOptions { typos, no_picks: true }))
        .into_iter()
        .take(COMPOSER_THREAD_RESULT_LIMIT)
        .map(|(s, _)| {
            let maquina = if s.environment_id == q.environment_id { None } else { q.linked_environments.get(&s.environment_id) };
            let description = if lateral_propria(&s) {
                "Side chat".to_string()
            } else {
                match maquina {
                    None => "Thread".to_string(),
                    Some(m) => format!("Thread on {m}"),
                }
            };
            ComposerThreadItem { id: format!("thread:{}:{}", s.environment_id, s.id), environment_id: s.environment_id.clone(), thread_id: s.id.clone(), label: s.title.clone(), description }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerEnvironmentCandidate {
    pub environment_id: String,
    pub label: String,
    pub machine: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerEnvironmentItem {
    pub id: String,
    pub environment_id: String,
    pub machine: String,
    pub label: String,
    pub description: String,
}

/// `matchComposerEnvironmentItems`: as outras máquinas cujo nome contém a busca; nunca a própria.
pub fn match_composer_environment_items(environments: &[ComposerEnvironmentCandidate], environment_id: &str, query: &str) -> Vec<ComposerEnvironmentItem> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    environments
        .iter()
        .filter(|e| e.environment_id != environment_id && e.label.to_lowercase().contains(&q))
        .map(|e| ComposerEnvironmentItem {
            id: format!("environment:{}", e.environment_id),
            environment_id: e.environment_id.clone(),
            machine: e.machine.clone(),
            label: e.label.clone(),
            description: "Machine".into(),
        })
        .collect()
}
