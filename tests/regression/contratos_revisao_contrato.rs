// Contrato da revisão de diff: pedido da prévia, fontes com estatística, commits do ramo e conteúdo dos dois lados (review.ts).
use crate::contratos::revisao_contrato::*;
use serde_json::json;

#[test]
fn pedido_da_previa_valida_campos() {
    let p = decode_review_diff_preview_input(&json!({"cwd": " /r ", "baseRef": "main", "sourceKind": "branch-range", "ignoreWhitespace": true, "file": {"path": "a.rs", "previousPath": null, "sourceKind": "commit"}})).unwrap();
    assert_eq!(p.cwd, "/r");
    assert_eq!(p.file.unwrap().source_kind, "commit");
    assert!(decode_review_diff_preview_input(&json!({"cwd": "/r", "sourceKind": "commit"})).is_err());
    assert!(decode_review_diff_preview_input(&json!({"cwd": " "})).is_err());
    assert!(decode_review_diff_preview_input(&json!({"cwd": "/r", "file": {"path": "a", "sourceKind": "commit"}})).is_err());
    assert!(decode_review_diff_preview_input(&json!({"cwd": "/r", "baseRef": ""})).is_err());
}

#[test]
fn resultado_da_previa_e_fontes() {
    let fonte = json!({"id": "wt", "kind": "working-tree", "title": "Working tree", "baseRef": null, "headRef": "HEAD", "diff": "", "diffHash": "h1", "truncated": false,
        "files": [{"path": "a.rs", "previousPath": null, "additions": 3, "deletions": 1}, {"path": "b.rs", "previousPath": "c.rs", "changeType": "rename-changed", "additions": 0, "deletions": 0}]});
    let r = decode_review_diff_preview_result(&json!({"cwd": "/r", "generatedAt": "2026-11-23T00:00:00Z", "sources": [fonte]})).unwrap();
    let f = r.sources[0].files.as_ref().unwrap();
    assert_eq!((f[0].change_type.clone(), f[1].change_type.as_deref()), (None, Some("rename-changed")));
    assert_eq!(r.sources[0].head_ref.as_deref(), Some("HEAD"));
    assert!(decode_review_diff_preview_source(&json!({"id": "x", "kind": "stash", "title": "t", "baseRef": null, "headRef": null, "diff": "", "diffHash": "h", "truncated": false})).is_err());
    assert!(decode_review_diff_preview_source(&json!({"id": "x", "kind": "commit", "title": "t", "headRef": null, "diff": "", "diffHash": "h", "truncated": false})).is_err());
}

#[test]
fn commits_do_ramo_e_conteudo_do_arquivo() {
    let (c, t) = decode_review_branch_commits_result(&json!({"commits": [{"sha": "abc", "subject": "fix", "committedAt": "2026-11-20"}], "truncated": true})).unwrap();
    assert_eq!((c[0].subject.as_str(), t), ("fix", true));
    let i = decode_review_diff_file_contents_input(&json!({"cwd": "/r", "sourceKind": "commit", "changeType": "new", "baseRef": null, "headRef": "abc", "oldPath": "a", "newPath": "a"})).unwrap();
    assert_eq!(i.change_type, "new");
    assert!(decode_review_diff_file_contents_input(&json!({"cwd": "/r", "sourceKind": "commit", "changeType": "moved", "baseRef": null, "headRef": null, "oldPath": "a", "newPath": "a"})).is_err());
    assert_eq!(decode_review_diff_file_contents_result(&json!({"oldContents": "a", "newContents": "b"})).unwrap(), ("a".into(), "b".into()));
}
