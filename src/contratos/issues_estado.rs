//! Estado das issues no cliente: chave de linha, página de continuação sobre as linhas mantidas,
//! paginador de comentários antigos, lista mesclada de vários ambientes e candidatos de filtro;
//! e a lista de issues da tela (páginas mantidas, cursores por host, agrupamento por rastreador e
//! escopos de filtro).
//!
//! Portions adapted from t3code (`packages/client-runtime/src/state/issues.ts` e
//! `packages/client-runtime/src/issueList.ts`), Copyright (c) 2026 T3 Tools Inc., MIT.
//!
//! As linhas e respostas são o JSON dos contratos (`IssueListEntry`, `IssueListResult`). Os átomos
//! do T3 viraram estado explícito: o paginador recebe o detalhe atual e é avisado do começo e do fim
//! de cada leitura, na ordem em que acontecem.

use crate::contratos::clientes_controle::source_control_clients;
use crate::contratos::registro_controle::Identidade;
use crate::contratos::data_iso::parse_iso_ms;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn data(v: &Value, k: &str) -> f64 {
    parse_iso_ms(s(v, k)).map(|ms| ms as f64).unwrap_or(f64::NAN)
}

/// `issueEntryKey`: identidade de uma linha entre páginas e leituras; host e escopo sem caixa.
pub fn issue_entry_key(entry: &Value) -> String {
    format!("{}\u{0}{}\u{0}{}\u{0}{}", s(entry, "projectId"), s(entry, "host").to_lowercase(), s(entry, "scope").to_lowercase(), s(entry, "key"))
}

/// Ordenação estável do JS com comparador numérico (`NaN` conta como empate).
fn ordena_por(v: &mut [Value], f: impl Fn(&Value) -> f64) {
    v.sort_by(|a, b| {
        let d = f(b) - f(a);
        if d > 0.0 {
            std::cmp::Ordering::Greater
        } else if d < 0.0 {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    });
}

/// `mergeIssueListPage`: a página cobre só os escopos que continuou; linha repetida troca pela
/// nova; ordem mais recente primeiro.
pub fn merge_issue_list_page(held: &[Value], page: &[Value]) -> Vec<Value> {
    if held.is_empty() {
        return page.to_vec();
    }
    if page.is_empty() {
        return held.to_vec();
    }
    let mut ordem: Vec<String> = Vec::new();
    let mut por_chave: HashMap<String, Value> = HashMap::new();
    for e in held.iter().chain(page) {
        let k = issue_entry_key(e);
        if !por_chave.contains_key(&k) {
            ordem.push(k.clone());
        }
        por_chave.insert(k, e.clone());
    }
    let mut out: Vec<Value> = ordem.into_iter().map(|k| por_chave.remove(&k).unwrap()).collect();
    ordena_por(&mut out, |e| data(e, "updatedAt"));
    out
}

/// `prependIssueComments`: os mais antigos vão na frente, sem repetir id.
pub fn prepend_issue_comments(current: &[Value], older: &[Value]) -> Vec<Value> {
    if older.is_empty() {
        return current.to_vec();
    }
    let vistos: HashSet<&str> = current.iter().map(|c| s(c, "id")).collect();
    older.iter().filter(|c| !vistos.contains(s(c, "id"))).cloned().chain(current.iter().cloned()).collect()
}

/// O detalhe como o paginador o vê: `comments` e `commentsCursor`, e se há leitura em curso.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DetalheComentarios {
    pub comments: Vec<Value>,
    pub comments_cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct PaginasAntigas {
    seed: String,
    comments: Vec<Value>,
    next_cursor: Option<String>,
}

/// O que a tela de comentários mostra.
#[derive(Clone, Debug, PartialEq)]
pub struct VistaComentarios {
    pub comments: Vec<Value>,
    pub next_cursor: Option<String>,
    pub loading_older: bool,
    pub can_load_older: bool,
}

/// Bilhete de uma leitura de página antiga: a resposta só vale se nenhuma atualização terminou
/// com sucesso no meio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BilhetePagina {
    pub cursor: String,
    seed: String,
    refreshes: u64,
}

/// `createIssueCommentPager`.
#[derive(Clone, Debug, Default)]
pub struct PaginadorComentarios {
    older: Option<PaginasAntigas>,
    loading_older: bool,
    refreshing: bool,
    refreshes: u64,
}

impl PaginadorComentarios {
    pub fn novo() -> Self {
        Self::default()
    }

    fn pagina<'a>(&'a self, detalhe: Option<&'a DetalheComentarios>, detalhe_esperando: bool) -> (Option<String>, Option<&'a PaginasAntigas>, Option<String>, bool) {
        let seed = detalhe.and_then(|d| d.comments_cursor.clone());
        let older = self.older.as_ref().filter(|o| Some(&o.seed) == seed.as_ref());
        let next = match older {
            Some(o) => o.next_cursor.clone(),
            None => seed.clone(),
        };
        let indisponivel = detalhe_esperando || self.refreshing || self.loading_older;
        (seed, older, next, indisponivel)
    }

    /// `view`.
    pub fn vista(&self, detalhe: Option<&DetalheComentarios>, detalhe_esperando: bool) -> VistaComentarios {
        let (_, older, next, indisponivel) = self.pagina(detalhe, detalhe_esperando);
        let atuais = detalhe.map(|d| d.comments.clone()).unwrap_or_default();
        VistaComentarios {
            comments: prepend_issue_comments(&atuais, older.map(|o| o.comments.as_slice()).unwrap_or(&[])),
            loading_older: self.loading_older,
            can_load_older: next.is_some() && !indisponivel,
            next_cursor: next,
        }
    }

    /// Começo de `refresh`; `false` quando já há uma atualização em curso.
    pub fn comeca_atualizacao(&mut self) -> bool {
        if self.refreshing {
            return false;
        }
        self.refreshing = true;
        true
    }

    /// Fim de `refresh`: uma leitura bem-sucedida invalida as páginas antigas, mesmo com o detalhe igual.
    pub fn termina_atualizacao(&mut self, sucesso: bool) {
        self.refreshing = false;
        if sucesso {
            self.older = None;
            self.refreshes += 1;
        }
    }

    /// Começo de `loadOlder`: o cursor a pedir, ou `None` quando não há o que pedir agora.
    pub fn comeca_pagina(&mut self, detalhe: Option<&DetalheComentarios>, detalhe_esperando: bool) -> Option<BilhetePagina> {
        let (seed, _, next, indisponivel) = self.pagina(detalhe, detalhe_esperando);
        let (seed, cursor) = (seed?, next?);
        if indisponivel {
            return None;
        }
        self.loading_older = true;
        Some(BilhetePagina { cursor, seed, refreshes: self.refreshes })
    }

    /// Fim de `loadOlder`: `Ok((comments, nextCursor))` ou falha. Devolve a falha para a tela.
    pub fn termina_pagina(&mut self, bilhete: BilhetePagina, resultado: Result<(Vec<Value>, Option<String>), String>) -> Option<String> {
        self.loading_older = false;
        if self.refreshes != bilhete.refreshes {
            return None;
        }
        match resultado {
            Err(e) => Some(e),
            Ok((comments, next_cursor)) => {
                let anteriores = self.older.as_ref().filter(|o| o.seed == bilhete.seed).map(|o| o.comments.clone()).unwrap_or_default();
                self.older = Some(PaginasAntigas { seed: bilhete.seed, comments: prepend_issue_comments(&anteriores, &comments), next_cursor });
                None
            }
        }
    }
}

/// O estado de uma leitura assíncrona (`AsyncResult`) do jeito que as listas mescladas leem.
#[derive(Clone, Debug, PartialEq)]
pub enum Leitura<T> {
    Inicial { waiting: bool },
    Sucesso { valor: T, waiting: bool },
    Falha { erro: String, anterior: Option<T>, waiting: bool },
}

impl<T> Leitura<T> {
    pub fn waiting(&self) -> bool {
        match self {
            Self::Inicial { waiting } | Self::Sucesso { waiting, .. } | Self::Falha { waiting, .. } => *waiting,
        }
    }

    pub fn valor(&self) -> Option<&T> {
        match self {
            Self::Sucesso { valor, .. } => Some(valor),
            Self::Falha { anterior, .. } => anterior.as_ref(),
            Self::Inicial { .. } => None,
        }
    }
}

/// `MergedIssueList`.
#[derive(Clone, Debug, PartialEq)]
pub struct ListaMesclada<A> {
    pub answers: Vec<(String, A)>,
    pub error: Option<String>,
    pub is_pending: bool,
}

/// `createMergedIssueListAtoms(...).atom(targets)`: uma resposta por ambiente que respondeu, na
/// ordem dos alvos; o primeiro erro; e se algo ainda carrega. Um ambiente que falha não apaga a lista.
pub fn merged_issue_list<A: Clone>(alvos: &[(String, Value)], leitura: impl Fn(&str, &Value) -> Leitura<A>) -> ListaMesclada<A> {
    let mut out = ListaMesclada { answers: vec![], error: None, is_pending: false };
    for (env, input) in alvos {
        let r = leitura(env, input);
        out.is_pending |= r.waiting();
        if let Leitura::Falha { erro, .. } = &r {
            if out.error.is_none() {
                out.error = Some(erro.clone());
            }
        }
        if let Some(v) = r.valor() {
            out.answers.push((env.clone(), v.clone()));
        }
    }
    out
}

/// `refreshFailed` (o `retry` das listas mescladas): só os alvos que falharam e não recarregam.
pub fn alvos_para_repetir<'a, A, Alvo>(alvos: &'a [Alvo], leitura: impl Fn(&Alvo) -> Leitura<A>) -> Vec<&'a Alvo> {
    alvos.iter().filter(|a| matches!(leitura(a), Leitura::Falha { waiting: false, .. })).collect()
}

/// `refreshEnvironment`: dos alvos de cada lista aberta, os do ambiente que recebeu a escrita.
pub fn alvos_do_ambiente<'a>(listas_abertas: &'a [Vec<(String, Value)>], ambiente: &str) -> Vec<&'a (String, Value)> {
    listas_abertas.iter().flatten().filter(|(e, _)| e == ambiente).collect()
}

/// `localeCompare` aproximado: sem caixa primeiro, depois a grafia.
fn compara_local(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| b.cmp(a))
}

/// `MergedIssueCandidates`.
#[derive(Clone, Debug, PartialEq)]
pub struct CandidatosMesclados {
    pub labels: Vec<Value>,
    pub assignees: Vec<Value>,
    pub error: Option<String>,
    pub is_pending: bool,
    pub truncated: bool,
}

/// `createMergedIssueCandidatesAtoms(...).atom(targets)`: rótulos e pessoas de cada escopo, cada um
/// uma vez (pelo nome e pelo login), em ordem alfabética.
pub fn merged_issue_candidates<Alvo>(alvos: &[Alvo], leitura: impl Fn(&Alvo) -> Leitura<Value>) -> CandidatosMesclados {
    let mut labels: Vec<Value> = vec![];
    let mut assignees: Vec<Value> = vec![];
    let mut out = CandidatosMesclados { labels: vec![], assignees: vec![], error: None, is_pending: false, truncated: false };
    for a in alvos {
        let r = leitura(a);
        out.is_pending |= r.waiting();
        if let Leitura::Falha { erro, .. } = &r {
            if out.error.is_none() {
                out.error = Some(erro.clone());
            }
        }
        let Some(v) = r.valor() else { continue };
        out.truncated |= v.get("truncated").and_then(Value::as_bool).unwrap_or(false);
        for l in v.get("labels").and_then(Value::as_array).into_iter().flatten() {
            if !labels.iter().any(|x| s(x, "name") == s(l, "name")) {
                labels.push(l.clone());
            }
        }
        for p in v.get("assignees").and_then(Value::as_array).into_iter().flatten() {
            if !assignees.iter().any(|x| s(x, "login") == s(p, "login")) {
                assignees.push(p.clone());
            }
        }
    }
    labels.sort_by(|a, b| compara_local(s(a, "name"), s(b, "name")));
    assignees.sort_by(|a, b| compara_local(s(a, "login"), s(b, "login")));
    out.labels = labels;
    out.assignees = assignees;
    out
}

// ---------------------------------------------------------------------------------------------
// issueList
// ---------------------------------------------------------------------------------------------

/// `HeldIssuePage`. `answer` é compartilhada: uma resposta nova (outro `Arc`) esquece as continuações.
#[derive(Clone, Debug, PartialEq)]
pub struct PaginaMantida {
    pub answer: Arc<Value>,
    pub entries: Vec<Value>,
    pub errors: Vec<Value>,
    pub more_errors: Vec<(Vec<String>, Vec<Value>)>,
    pub next_cursors: BTreeMap<String, String>,
    pub more_failure: Option<String>,
}

fn lista(v: &Value, k: &str) -> Vec<Value> {
    v.get(k).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn cursores(v: &Value) -> BTreeMap<String, String> {
    v.get("nextCursors").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default()
}

/// `issueTrackerKey`.
pub fn issue_tracker_key(tracker: &Value) -> String {
    format!("{} {}", s(tracker, "tracker"), s(tracker, "host").to_lowercase())
}

/// `holdIssuePages`: continuações ficam sobre a primeira página que continuam; uma primeira página
/// nova as esquece.
pub fn hold_issue_pages(answers: &[(String, Arc<Value>)], pages: &BTreeMap<String, PaginaMantida>) -> Vec<(String, PaginaMantida)> {
    answers
        .iter()
        .map(|(env, answer)| {
            let pagina = match pages.get(env) {
                Some(p) if Arc::ptr_eq(&p.answer, answer) => p.clone(),
                _ => PaginaMantida {
                    answer: answer.clone(),
                    entries: lista(answer, "entries"),
                    errors: lista(answer, "errors"),
                    more_errors: vec![],
                    next_cursors: cursores(answer),
                    more_failure: None,
                },
            };
            (env.clone(), pagina)
        })
        .collect()
}

/// `issueCursorsForHost`: os cursores de um host, para o "Carregar mais" dele não mexer nos outros.
pub fn issue_cursors_for_host(cursors: &BTreeMap<String, String>, host: &str) -> BTreeMap<String, String> {
    let prefixo = format!("{host} ");
    cursors.iter().filter(|(k, _)| k.starts_with(&prefixo)).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// `continueIssuePage`: põe a próxima página sobre as linhas mantidas; falha mantém e diz por quê.
/// Só os cursores pedidos andam, e o erro de uma continuação anterior sobre eles é trocado.
pub fn continue_issue_page(page: &PaginaMantida, next: Result<&Value, &str>, asked: Option<&BTreeMap<String, String>>) -> PaginaMantida {
    let asked = asked.unwrap_or(&page.next_cursors);
    let next = match next {
        Err(f) => return PaginaMantida { more_failure: Some(f.to_string()), ..page.clone() },
        Ok(n) => n,
    };
    let mut more_errors: Vec<(Vec<String>, Vec<Value>)> = page.more_errors.iter().filter(|(pedidos, _)| !pedidos.iter().any(|k| asked.contains_key(k))).cloned().collect();
    let erros_novos = lista(next, "errors");
    if !erros_novos.is_empty() {
        more_errors.push((asked.keys().cloned().collect(), erros_novos));
    }
    let mut proximos: BTreeMap<String, String> = page.next_cursors.iter().filter(|(k, _)| !asked.contains_key(*k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    proximos.extend(cursores(next));
    PaginaMantida {
        answer: page.answer.clone(),
        entries: merge_issue_list_page(&page.entries, &lista(next, "entries")),
        errors: lista(&page.answer, "errors").into_iter().chain(more_errors.iter().flat_map(|(_, e)| e.clone())).collect(),
        more_errors,
        next_cursors: proximos,
        more_failure: None,
    }
}

/// `issueOrder`: mais recente primeiro pela data pedida (`created` ou `updated`).
pub fn issue_order_key(sort: &str) -> impl Fn(&Value) -> f64 {
    let campo = if sort == "created" { "createdAt" } else { "updatedAt" };
    move |v: &Value| data(v, campo)
}

/// Um projeto do ambiente, como a lista de issues o lê.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjetoAmbiente {
    pub id: String,
    pub environment_id: String,
    pub repository_identity: Option<Identidade>,
}

/// Um grupo da lista: o rastreador, as linhas, os erros e os ambientes com mais páginas.
#[derive(Clone, Debug, PartialEq)]
pub struct GrupoIssues {
    pub tracker: Value,
    /// Linhas com `environmentId` acrescentado.
    pub rows: Vec<Value>,
    pub errors: Vec<Value>,
    pub more: Vec<String>,
}

/// `groupIssues`.
pub fn group_issues(held: &[(String, PaginaMantida)], query: &str, projects: &[ProjetoAmbiente], sort: &str) -> Vec<GrupoIssues> {
    let mut grupos: Vec<(String, GrupoIssues)> = vec![];
    let mut listados: HashSet<String> = HashSet::new();
    let agulha = query.to_lowercase();
    for (env, page) in held {
        for tracker in lista(&page.answer, "trackers") {
            let key = issue_tracker_key(&tracker);
            let i = match grupos.iter().position(|(k, _)| *k == key) {
                Some(i) => i,
                None => {
                    grupos.push((key.clone(), GrupoIssues { tracker: tracker.clone(), rows: vec![], errors: vec![], more: vec![] }));
                    grupos.len() - 1
                }
            };
            let g = &mut grupos[i].1;
            let configurado = |t: &Value| t.get("configured").and_then(Value::as_bool).unwrap_or(false);
            if !configurado(&g.tracker) && configurado(&tracker) {
                g.tracker = tracker.clone();
            }
            let prefixo = format!("{} ", s(&tracker, "host"));
            if page.next_cursors.keys().any(|c| c.starts_with(&prefixo)) {
                g.more.push(env.clone());
            }
        }
        for entry in &page.entries {
            let key = issue_tracker_key(entry);
            let Some((_, g)) = grupos.iter_mut().find(|(k, _)| *k == key) else { continue };
            let busca = g.tracker.get("capabilities").and_then(|c| c.get("search")).and_then(Value::as_bool) == Some(true);
            if !agulha.is_empty() && !busca && !s(entry, "title").to_lowercase().contains(&agulha) && !s(entry, "displayKey").to_lowercase().contains(&agulha) {
                continue;
            }
            if !listados.insert(s(entry, "url").to_string()) {
                continue;
            }
            let mut linha = entry.clone();
            if let Some(o) = linha.as_object_mut() {
                o.insert("environmentId".into(), Value::String(env.clone()));
            }
            g.rows.push(linha);
        }
        for error in &page.errors {
            let projeto = projects.iter().find(|p| p.environment_id == *env && p.id == s(error, "projectId"));
            let identidade = projeto.and_then(|p| p.repository_identity.as_ref());
            let kind = identidade.and_then(|i| i.provider.clone());
            let host = match (&kind, identidade) {
                (Some(k), Some(i)) => source_control_clients().change_request_host(i, Some(k)),
                (Some(k), None) => source_control_clients().change_request_host(&Identidade::default(), Some(k)),
                _ => None,
            };
            let alvo = host
                .and_then(|h| grupos.iter().position(|(k, _)| *k == format!("{} {}", kind.clone().unwrap_or_default(), h.to_lowercase())))
                .or(if grupos.is_empty() { None } else { Some(0) });
            if let Some(i) = alvo {
                let mut e = error.clone();
                if let Some(o) = e.as_object_mut() {
                    o.insert("environmentId".into(), Value::String(env.clone()));
                }
                grupos[i].1.errors.push(e);
            }
        }
    }
    let ordem = issue_order_key(sort);
    for (_, g) in grupos.iter_mut() {
        ordena_por(&mut g.rows, &ordem);
    }
    grupos.sort_by(|a, b| compara_local(&issue_tracker_key(&a.1.tracker), &issue_tracker_key(&b.1.tracker)));
    grupos.into_iter().map(|(_, g)| g).collect()
}

/// `issueFilterScopes`: os escopos cujos rótulos e pessoas um filtro oferece, cada um por um projeto.
pub fn issue_filter_scopes(held: &[(String, PaginaMantida)], projects: &[ProjetoAmbiente]) -> Vec<(String, Value)> {
    let mut escopos: Vec<(String, Value)> = vec![];
    let ja_tem = |escopos: &Vec<(String, Value)>, scope: &str, host: Option<&str>, sem_caixa_host: bool| {
        escopos.iter().any(|(_, i)| {
            let h = i.get("host").and_then(Value::as_str);
            s(i, "scope").to_lowercase() == scope.to_lowercase()
                && if sem_caixa_host { h.map(str::to_lowercase) == host.map(str::to_lowercase) } else { h == host }
        })
    };
    for (env, page) in held {
        let trackers = lista(&page.answer, "trackers");
        for projeto in projects.iter().filter(|p| p.environment_id == *env) {
            for b in source_control_clients().issue_bindings(projeto.repository_identity.as_ref()) {
                let Some(t) = trackers.iter().find(|t| s(t, "tracker") == b.tracker && s(t, "host").to_lowercase() == b.host.to_lowercase()) else { continue };
                if t.get("configured").and_then(Value::as_bool) != Some(true) || t.get("capabilities").is_none_or(Value::is_null) {
                    continue;
                }
                if ja_tem(&escopos, &b.scope, Some(&b.host), false) {
                    continue;
                }
                let mut m = Map::new();
                m.insert("projectId".into(), Value::String(projeto.id.clone()));
                m.insert("tracker".into(), t.get("tracker").cloned().unwrap_or(Value::Null));
                m.insert("host".into(), Value::String(b.host.clone()));
                m.insert("scope".into(), Value::String(b.scope.clone()));
                escopos.push((env.clone(), Value::Object(m)));
            }
        }
        let cobertos: Vec<Value> = match page.answer.get("scopes").and_then(Value::as_array) {
            Some(sc) => sc.clone(),
            None => page
                .entries
                .iter()
                .map(|e| {
                    let mut m = Map::new();
                    for k in ["projectId", "tracker", "host", "scope"] {
                        m.insert(k.into(), e.get(k).cloned().unwrap_or(Value::Null));
                    }
                    Value::Object(m)
                })
                .collect(),
        };
        for input in cobertos {
            let host = input.get("host").and_then(Value::as_str).map(str::to_lowercase);
            let Some(t) = trackers.iter().find(|t| s(t, "tracker") == s(&input, "tracker") && Some(s(t, "host").to_lowercase()) == host) else { continue };
            if t.get("configured").and_then(Value::as_bool) != Some(true) {
                continue;
            }
            let cap = |k: &str| t.get("capabilities").and_then(|c| c.get(k)).and_then(Value::as_bool) == Some(true);
            if !cap("labels") && !cap("assignees") {
                continue;
            }
            if ja_tem(&escopos, s(&input, "scope"), host.as_deref(), true) {
                continue;
            }
            escopos.push((env.clone(), input));
        }
    }
    escopos
}
