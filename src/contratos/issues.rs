//! Issues no próprio app e o reconhecimento de URL do Linear.
//!
//! O quadro local grava `issues.json` (criar, listar, comentar, abrir e fechar). Uma URL
//! `https://linear.app/<espaço>/issue/<EQUIPE>-<n>` vira uma ficha com a chave nativa, sem chamar
//! a API do Linear: isso fica de fora porque exige conta e rede.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `packages/contracts/src/issue.ts` e `packages/issue-tracker-linear/src/shared/issueUrl.ts`.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE: &str = "issues.json";
pub const LINEAR_HOST: &str = "linear.app";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Open,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListState {
    All,
    Open,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    pub body: String,
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub key: String,
    pub title: String,
    pub body: String,
    pub state: String,
    pub category: Category,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// `local` ou `linear`.
    pub tracker: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scope: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub workspace: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub thread: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project: String,
    pub created_ms: i64,
    pub updated_ms: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinearUrl {
    pub host: String,
    pub workspace: String,
    pub scope: String,
    pub key: String,
}

/// `https://linear.app/<workspace>/issue/<TEAM>-<n>[/slug]`.
pub fn parse_linear_url(raw: &str) -> Option<LinearUrl> {
    let raw = raw.trim();
    let rest = raw.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    if host.to_ascii_lowercase() != LINEAR_HOST {
        return None;
    }
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    let workspace = parts.next()?.to_owned();
    if parts.next()? != "issue" {
        return None;
    }
    let key = parts.next()?.to_owned();
    let (scope, number) = key.split_once('-')?;
    if !scope.chars().next()?.is_ascii_uppercase() || !scope.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
        return None;
    }
    let mut digits = number.chars();
    let first = digits.next()?;
    if first < '1' || first > '9' || digits.any(|c| !c.is_ascii_digit()) {
        return None;
    }
    Some(LinearUrl { host: LINEAR_HOST.into(), workspace, scope: scope.into(), key })
}

pub fn load(path: &Path) -> Vec<Issue> {
    std::fs::read(path).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default()
}

pub fn save(path: &Path, list: &[Issue]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(list).unwrap_or_default())?;
    std::fs::rename(tmp, path)
}

pub fn list_filtered(list: &[Issue], state: ListState) -> Vec<&Issue> {
    list.iter()
        .filter(|issue| match state {
            ListState::All => true,
            ListState::Open => issue.category == Category::Open,
            ListState::Closed => issue.category == Category::Closed,
        })
        .collect()
}

fn next_local_key(list: &[Issue]) -> String {
    let n = list.iter().filter_map(|issue| issue.key.strip_prefix("RZ-")?.parse::<u64>().ok()).max().unwrap_or(0) + 1;
    format!("RZ-{n}")
}

pub fn create(list: &mut Vec<Issue>, title: &str, body: &str, url: &str, thread: &str, project: &str, now_ms: i64) -> Result<String, String> {
    let title = title.trim();
    if title.is_empty() && url.trim().is_empty() {
        return Err("Escreva o título ou cole a URL do Linear.".into());
    }
    let linear = if url.trim().is_empty() { None } else { Some(parse_linear_url(url).ok_or("URL do Linear inválida. Use https://linear.app/espaço/issue/EQUIPE-123.")?) };
    if let Some(parsed) = &linear
        && list.iter().any(|issue| issue.key == parsed.key && issue.workspace == parsed.workspace)
    {
        return Err(format!("A issue {} já está na lista.", parsed.key));
    }
    let key = linear.as_ref().map(|p| p.key.clone()).unwrap_or_else(|| next_local_key(list));
    let title = if title.is_empty() { key.clone() } else { title.to_owned() };
    list.push(Issue {
        key: key.clone(),
        title,
        body: body.trim().to_owned(),
        state: "Aberta".into(),
        category: Category::Open,
        url: linear.as_ref().map(|_| url.trim().to_owned()).unwrap_or_default(),
        tracker: if linear.is_some() { "linear".into() } else { "local".into() },
        scope: linear.as_ref().map(|p| p.scope.clone()).unwrap_or_default(),
        workspace: linear.as_ref().map(|p| p.workspace.clone()).unwrap_or_default(),
        thread: thread.to_owned(),
        project: project.to_owned(),
        created_ms: now_ms,
        updated_ms: now_ms,
        comments: Vec::new(),
    });
    Ok(key)
}

pub fn set_category(list: &mut [Issue], key: &str, category: Category, now_ms: i64) -> bool {
    let Some(issue) = list.iter_mut().find(|issue| issue.key == key) else { return false };
    issue.category = category;
    issue.state = match category {
        Category::Open => "Aberta",
        Category::Closed => "Fechada",
    }
    .into();
    issue.updated_ms = now_ms;
    true
}

pub fn comment(list: &mut [Issue], key: &str, body: &str, now_ms: i64) -> Result<(), String> {
    let body = body.trim();
    if body.is_empty() {
        return Err("Escreva o comentário.".into());
    }
    let Some(issue) = list.iter_mut().find(|issue| issue.key == key) else {
        return Err("Issue não encontrada.".into());
    };
    issue.comments.push(Comment { id: format!("c{now_ms}"), body: body.to_owned(), at_ms: now_ms });
    issue.updated_ms = now_ms;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_do_linear_guarda_equipe_e_rejeita_o_resto() {
        let ok = parse_linear_url("https://linear.app/acme/issue/ENG-123/menu-nao-fecha").unwrap();
        assert_eq!((ok.workspace.as_str(), ok.scope.as_str(), ok.key.as_str()), ("acme", "ENG", "ENG-123"));
        assert!(parse_linear_url("https://linear.app/acme/issue/eng-1").is_none());
        assert!(parse_linear_url("https://linear.app/acme/issue/ENG-0").is_none());
        assert!(parse_linear_url("http://linear.app/acme/issue/ENG-1").is_none());
        assert!(parse_linear_url("https://github.com/o/r/issues/1").is_none());
    }

    #[test]
    fn quadro_local_cria_comenta_e_fecha() {
        let mut list = Vec::new();
        let key = create(&mut list, "Menu não fecha", "No celular.", "", "t1", "site", 10).unwrap();
        assert_eq!(key, "RZ-1");
        comment(&mut list, &key, "Reproduzi.", 20).unwrap();
        assert!(set_category(&mut list, &key, Category::Closed, 30));
        assert_eq!(list_filtered(&list, ListState::Open).len(), 0);
        assert_eq!(list_filtered(&list, ListState::Closed)[0].comments.len(), 1);
        let linear = create(&mut list, "", "", "https://linear.app/acme/issue/ENG-8", "", "", 40).unwrap();
        assert_eq!(linear, "ENG-8");
        assert!(create(&mut list, "de novo", "", "https://linear.app/acme/issue/ENG-8", "", "", 50).is_err());
    }
}
