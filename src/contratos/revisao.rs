//! Pull request no fio. Espelha trechos de `pullRequest.ts` e `threadPullRequest.ts`.

use serde_json::Value;

const ACTIONS: &[&str] = &[
    "merge",
    "ready",
    "draft",
    "close",
    "reopen",
    "delete-branch",
    "update-branch",
    "enable-auto-merge",
    "disable-auto-merge",
    "revert",
    "approve-workflows",
];
const MERGE_METHODS: &[&str] = &["merge", "squash", "rebase", "fast-forward"];
const UPDATE_METHODS: &[&str] = &["merge", "rebase"];
const VERDICTS: &[&str] = &["comment", "approve", "request-changes"];

fn keep(value: Option<&Value>, allowed: &[&str]) -> Vec<String> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_str)
        .filter(|item| allowed.contains(item))
        .map(str::to_owned)
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NarrowedReview {
    pub title: String,
    pub actions: Vec<String>,
    pub merge_methods: Vec<String>,
    pub update_methods: Vec<String>,
    pub verdicts: Vec<String>,
    pub viewer_actions: Vec<String>,
    pub viewer_verdicts: Vec<String>,
    pub viewer_update_methods: Vec<String>,
}

/// Opção que este app não conhece sai da lista e a ordem das conhecidas fica.
pub fn narrow_pull_request_detail(detail: &Value) -> Result<NarrowedReview, String> {
    let title = detail.get("title").and_then(Value::as_str).ok_or("title ausente")?;
    let capabilities = detail.get("capabilities").and_then(Value::as_object).ok_or("capabilities ausente")?;
    let review = capabilities.get("review").and_then(Value::as_object).ok_or("review ausente")?;
    let viewer = detail.get("viewerPermissions").and_then(Value::as_object).ok_or("viewerPermissions ausente")?;
    for key in ["diff", "comment", "search"] {
        if !capabilities.get(key).is_some_and(Value::is_boolean) {
            return Err(format!("{key} ausente"));
        }
    }
    Ok(NarrowedReview {
        title: title.to_owned(),
        actions: keep(capabilities.get("actions"), ACTIONS),
        merge_methods: keep(capabilities.get("mergeMethods"), MERGE_METHODS),
        update_methods: keep(capabilities.get("updateMethods"), UPDATE_METHODS),
        verdicts: keep(review.get("verdicts"), VERDICTS),
        viewer_actions: keep(viewer.get("actions"), ACTIONS),
        viewer_verdicts: keep(viewer.get("verdicts"), VERDICTS),
        viewer_update_methods: keep(viewer.get("updateMethods"), UPDATE_METHODS),
    })
}

/// `me` e `@me` são a conta logada no host. Sem conta, o texto aparado segue literal.
pub fn resolve_pull_request_author_filter(author: &str, viewer: Option<&str>) -> String {
    let trimmed = author.trim();
    let is_me = trimmed.eq_ignore_ascii_case("me") || trimmed.eq_ignore_ascii_case("@me");
    if !is_me {
        return trimmed.to_owned();
    }
    match viewer.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => name.to_owned(),
        None => trimmed.to_owned(),
    }
}

/// Vigilância gravada antes de existir `passedChecks` lê a lista vazia.
pub fn passed_checks_from_watch(watch: &Value) -> Result<Vec<String>, String> {
    for key in ["startedAt", "remarksThrough"] {
        if !watch.get(key).is_some_and(Value::is_string) {
            return Err(format!("{key} ausente"));
        }
    }
    if !watch.get("passed").is_some_and(Value::is_boolean) || !watch.get("conflicting").is_some_and(Value::is_boolean) {
        return Err("bandeira da vigilância ausente".into());
    }
    if !watch.get("wakes").is_some_and(Value::is_number) {
        return Err("wakes ausente".into());
    }
    match watch.get("passedChecks") {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items.iter().filter_map(Value::as_str).map(str::to_owned).collect()),
        Some(_) => Err("passedChecks inválido".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn detail() -> Value {
        json!({
            "title": "Add a pull requests page",
            "capabilities": {
                "diff": true,
                "comment": true,
                "actions": ["close", "archive", "merge"],
                "mergeMethods": ["squash", "semi-linear", "merge"],
                "search": true,
                "updateMethods": ["rebase", "fast-forward", "merge"],
                "review": {
                    "inlineComment": true,
                    "reply": true,
                    "resolve": true,
                    "verdicts": ["request-changes", "block", "approve"]
                },
                "reviewers": { "request": true, "listCandidates": true }
            },
            "viewerPermissions": {
                "actions": ["close", "archive", "merge"],
                "verdicts": ["request-changes", "block", "approve"],
                "updateMethods": ["rebase", "fast-forward", "merge"],
                "comment": true,
                "resolve": true,
                "requestReviewers": true
            }
        })
    }

    #[test]
    fn opcao_nova_de_revisao_sai_e_me_vira_a_conta() {
        let narrowed = narrow_pull_request_detail(&detail()).unwrap();
        assert_eq!(narrowed.actions, ["close", "merge"]);
        assert_eq!(narrowed.merge_methods, ["squash", "merge"]);
        assert_eq!(narrowed.update_methods, ["rebase", "merge"]);
        assert_eq!(narrowed.verdicts, ["request-changes", "approve"]);
        assert_eq!(narrowed.viewer_actions, ["close", "merge"]);
        assert_eq!(narrowed.viewer_verdicts, ["request-changes", "approve"]);
        assert_eq!(narrowed.viewer_update_methods, ["rebase", "merge"]);
        assert_eq!(narrowed.title, "Add a pull requests page");

        assert_eq!(resolve_pull_request_author_filter("me", Some("bilal")), "bilal");
        assert_eq!(resolve_pull_request_author_filter(" @Me ", Some("bilal")), "bilal");
        assert_eq!(resolve_pull_request_author_filter("me", None), "me");
        assert_eq!(resolve_pull_request_author_filter("@me", Some(" ")), "@me");
        assert_eq!(resolve_pull_request_author_filter(" ana ", Some("bilal")), "ana");
        assert_eq!(resolve_pull_request_author_filter("meredith", Some("bilal")), "meredith");
    }

    #[test]
    fn vigia_antiga_de_revisao_sem_checks_passados() {
        let watch = json!({
            "startedAt": "2026-01-01T00:00:00.000Z",
            "headSha": "abc123",
            "failedChecks": [],
            "passed": true,
            "remarksThrough": "2026-01-01T00:00:00.000Z",
            "remarkIds": [],
            "conflicting": false,
            "wakes": 0
        });
        assert!(passed_checks_from_watch(&watch).unwrap().is_empty());
    }
}
