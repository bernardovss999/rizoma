//! Busca digitada na lista de PRs (`packages/client-runtime/src/pullRequestQuery.ts`).
//!
//! Lê os qualificadores do GitHub (`label:`, `-label:`, `author:`, `draft:`, `review:`, `status:`/`checks:`),
//! ignora os de escopo e ordem (`is:`, `repo:`, `sort:`...), lê uma chave desconhecida como etiqueta com
//! namespace (`size:XXL`) e devolve o resto como texto. Também tira um `draft:` digitado quando o menu de
//! rascunho muda.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

const MAX_QUALIFIER_VALUES: usize = 10;
const MAX_QUALIFIER_LENGTH: usize = 200;
const MAX_TEXT_LENGTH: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiltroRascunho {
    Only,
    Hide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiltroRevisao {
    Approved,
    ChangesRequested,
    ReviewRequired,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiltroChecks {
    Passing,
    Failing,
}

/// `PullRequestListFilters`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FiltrosListaPr {
    pub labels: Option<Vec<Vec<String>>>,
    pub excluded_labels: Option<Vec<String>>,
    pub author: Option<String>,
    pub draft: Option<FiltroRascunho>,
    pub review: Option<FiltroRevisao>,
    pub checks: Option<FiltroChecks>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsultaPr {
    pub text: String,
    pub filters: FiltrosListaPr,
}

fn review_value(chave: &str) -> Option<FiltroRevisao> {
    Some(match chave {
        "approved" => FiltroRevisao::Approved,
        "changes_requested" | "changes-requested" => FiltroRevisao::ChangesRequested,
        "required" | "review-required" => FiltroRevisao::ReviewRequired,
        "none" => FiltroRevisao::None,
        _ => return None,
    })
}

fn checks_value(chave: &str) -> Option<FiltroChecks> {
    Some(match chave {
        "success" | "passing" => FiltroChecks::Passing,
        "failure" | "failing" => FiltroChecks::Failing,
        _ => return None,
    })
}

/// `(?:[^<sep>"]|"[^"]*")+` com `g`: pedaços separados por `sep`, aspas fechadas mantêm o separador dentro.
fn pedacos(raw: &str, separador: impl Fn(char) -> bool) -> Vec<String> {
    let cs: Vec<char> = raw.chars().collect();
    let mut saida = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let inicio = i;
        let mut j = i;
        loop {
            if j >= cs.len() {
                break;
            }
            let c = cs[j];
            if c == '"' {
                match cs[j + 1..].iter().position(|&d| d == '"') {
                    Some(p) => j += p + 2,
                    None => break,
                }
            } else if separador(c) {
                break;
            } else {
                j += 1;
            }
        }
        if j > inicio {
            saida.push(cs[inicio..j].iter().collect());
            i = j;
        } else {
            i += 1;
        }
    }
    saida
}

fn tokens(raw: &str) -> Vec<String> {
    pedacos(raw, char::is_whitespace)
}

fn qualifier_value(raw: &str) -> String {
    raw.replace('"', "").trim().to_owned()
}

fn split_qualifier_list(raw: &str) -> Vec<String> {
    pedacos(raw, |c| c == ',').iter().map(|p| qualifier_value(p)).filter(|p| !p.is_empty()).collect()
}

fn corta(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn author_key(login: &str) -> String {
    let l = login.to_lowercase();
    if l == "@me" { "me".to_owned() } else { l }
}

fn bounded_names(nomes: Vec<String>) -> Vec<String> {
    nomes
        .into_iter()
        .take(MAX_QUALIFIER_VALUES)
        .map(|n| corta(&n, MAX_QUALIFIER_LENGTH).trim().to_owned())
        .filter(|n| !n.is_empty())
        .collect()
}

/// `^(-?)([A-Za-z][A-Za-z0-9_-]*):(.*)$` → (negado, chave, resto).
fn qualificador(token: &str) -> Option<(bool, &str, &str)> {
    let (negado, corpo) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token),
    };
    let dois = corpo.find(':')?;
    let chave = &corpo[..dois];
    let mut cs = chave.chars();
    let primeiro = cs.next()?;
    if !primeiro.is_ascii_alphabetic() || !cs.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return None;
    }
    let resto = &corpo[dois + 1..];
    if resto.contains('\n') || resto.contains('\r') {
        return None;
    }
    Some((negado, chave, resto))
}

/// `parsePullRequestQuery`.
pub fn parse_pull_request_query(raw: &str) -> ConsultaPr {
    let mut text: Vec<String> = Vec::new();
    let mut labels: Vec<Vec<String>> = Vec::new();
    let mut excluded: Vec<String> = Vec::new();
    // `Some(None)` quando dois logins diferentes aparecem: o GitHub junta com OU, o contrato leva um.
    let mut author: Option<Option<String>> = None;
    let mut draft = None;
    let mut review = None;
    let mut checks = None;
    for token in tokens(raw) {
        let q = qualificador(&token);
        let value = q.map(|(_, _, r)| qualifier_value(r)).unwrap_or_default();
        let negated = q.is_some_and(|(n, _, _)| n);
        let chave = if value.is_empty() { String::new() } else { q.map(|(_, k, _)| k.to_lowercase()).unwrap_or_default() };
        let resto = q.map(|(_, _, r)| r).unwrap_or("");
        let consumido = match chave.as_str() {
            "label" => {
                let nomes = bounded_names(split_qualifier_list(resto));
                if nomes.is_empty() {
                    false
                } else {
                    if negated { excluded.extend(nomes) } else { labels.push(nomes) }
                    true
                }
            }
            "author" => {
                if negated {
                    false
                } else {
                    let login = corta(&value, MAX_QUALIFIER_LENGTH).trim().to_owned();
                    author = match author {
                        None => Some(Some(login)),
                        Some(Some(a)) if author_key(&a) == author_key(&login) => Some(Some(a)),
                        _ => Some(None),
                    };
                    true
                }
            }
            "draft" => {
                let v = value.to_lowercase();
                if v != "true" && v != "false" {
                    false
                } else {
                    draft = Some(if (v == "true") != negated { FiltroRascunho::Only } else { FiltroRascunho::Hide });
                    true
                }
            }
            "review" => match (!negated).then(|| review_value(&value.to_lowercase())).flatten() {
                Some(d) => {
                    review = Some(d);
                    true
                }
                None => false,
            },
            "status" | "checks" => match (!negated).then(|| checks_value(&value.to_lowercase())).flatten() {
                Some(s) => {
                    checks = Some(s);
                    true
                }
                None => false,
            },
            // Qualificadores de busca do próprio GitHub, não etiquetas: a lista define escopo e ordem.
            "is" | "archived" | "state" | "repo" | "org" | "user" | "sort" => true,
            "" => false,
            _ => {
                if value.starts_with('/') {
                    false
                } else {
                    let k = q.map(|(_, k, _)| k).unwrap_or("");
                    let nomes = bounded_names(
                        split_qualifier_list(resto)
                            .into_iter()
                            .map(|n| if n.contains(':') { n } else { format!("{k}:{n}") })
                            .collect(),
                    );
                    if nomes.is_empty() {
                        false
                    } else {
                        if negated { excluded.extend(nomes) } else { labels.push(nomes) }
                        true
                    }
                }
            }
        };
        if !consumido {
            text.push(token);
        }
    }
    labels.truncate(MAX_QUALIFIER_VALUES);
    excluded.truncate(MAX_QUALIFIER_VALUES);
    ConsultaPr {
        text: corta(&text.join(" "), MAX_TEXT_LENGTH).trim().to_owned(),
        filters: FiltrosListaPr {
            labels: (!labels.is_empty()).then_some(labels),
            excluded_labels: (!excluded.is_empty()).then_some(excluded),
            author: author.flatten(),
            draft,
            review,
            checks,
        },
    }
}

/// `applyPullRequestDraftFilterChange`: o menu de rascunho mostra um `draft:` digitado; escolher outro valor
/// tira o qualificador da busca, senão ele continuaria vencendo o que o menu guarda.
pub fn apply_pull_request_draft_filter_change(query: &str, menu: &FiltrosListaPr, next: &FiltrosListaPr) -> (String, FiltrosListaPr) {
    let digitado = parse_pull_request_query(query).filters.draft;
    if next.draft == digitado.or(menu.draft) {
        return (query.to_owned(), FiltrosListaPr { draft: menu.draft, ..next.clone() });
    }
    let q = match digitado {
        None => query.to_owned(),
        Some(_) => tokens(query)
            .into_iter()
            .filter(|t| parse_pull_request_query(t).filters.draft.is_none())
            .collect::<Vec<_>>()
            .join(" "),
    };
    (q, next.clone())
}
