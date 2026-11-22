// Vigilância de pull request gravada antes de `passedChecks` lê a lista vazia.
use crate::contratos::revisao::passed_checks_from_watch;
use serde_json::json;

#[test]
fn vigia_antiga_de_revisao_sem_checks() {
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
