// Ação, método e veredito que o app não conhece saem da ficha do pull request, na ordem.
use crate::contratos::revisao::narrow_pull_request_detail;
use serde_json::json;

#[test]
fn opcao_nova_de_revisao_sai_da_lista() {
    let narrowed = narrow_pull_request_detail(&json!({
        "title": "Add a pull requests page",
        "capabilities": {
            "diff": true,
            "comment": true,
            "actions": ["close", "archive", "merge"],
            "mergeMethods": ["squash", "semi-linear", "merge"],
            "search": true,
            "updateMethods": ["rebase", "fast-forward", "merge"],
            "review": {"inlineComment": true, "reply": true, "resolve": true, "verdicts": ["request-changes", "block", "approve"]},
            "reviewers": {"request": true, "listCandidates": true}
        },
        "viewerPermissions": {
            "actions": ["close", "archive", "merge"],
            "verdicts": ["request-changes", "block", "approve"],
            "updateMethods": ["rebase", "fast-forward", "merge"],
            "comment": true,
            "resolve": true,
            "requestReviewers": true
        }
    })).unwrap();
    assert_eq!(narrowed.actions, ["close", "merge"]);
    assert_eq!(narrowed.merge_methods, ["squash", "merge"]);
    assert_eq!(narrowed.update_methods, ["rebase", "merge"]);
    assert_eq!(narrowed.verdicts, ["request-changes", "approve"]);
    assert_eq!(narrowed.viewer_update_methods, ["rebase", "merge"]);
    assert_eq!(narrowed.title, "Add a pull requests page");
}
