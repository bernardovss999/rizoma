// Issue: frases dos eventos da linha do tempo e o que o usuário pode fazer (porte do issuePresentation.test.ts).
use crate::contratos::issue_eventos::*;

fn issue(writable: bool, set_state: bool, states: &[&str]) -> DetalheIssue {
    DetalheIssue { writable, state_name: "Todo".into(), states: states.iter().map(|s| s.to_string()).collect(), viewer_permissions: Permissoes { set_state, ..Default::default() }, ..Default::default() }
}

const FLUXO: [&str; 6] = ["Backlog", "Todo", "In Progress", "Done", "Canceled", "Duplicate"];

#[test]
fn oferece_os_outros_estados_na_ordem_do_rastreador() {
    assert_eq!(issue_write_access(&issue(true, true, &FLUXO), true).states, vec!["Backlog", "In Progress", "Done", "Canceled", "Duplicate"]);
}

#[test]
fn nenhum_estado_quando_nao_pode_mover() {
    assert!(issue_write_access(&issue(true, false, &FLUXO), true).states.is_empty());
    assert!(issue_write_access(&issue(false, true, &FLUXO), true).states.is_empty());
    assert!(issue_write_access(&issue(true, true, &FLUXO), false).states.is_empty());
    assert!(issue_write_access(&issue(true, true, &[]), true).states.is_empty());
    let sem_escopo = issue_write_access(&issue(true, true, &FLUXO), false);
    assert_eq!(sem_escopo.blocked.as_deref(), Some("Writing to this tracker needs the source-control write scope."));
    let mut d = issue(true, true, &FLUXO);
    d.capabilities = Permissoes { comment: true, reactions: true, ..Default::default() };
    d.viewer_permissions.comment = true;
    let a = issue_write_access(&d, true);
    assert!(a.comment && a.react && !a.edit);
}

#[test]
fn frases_dos_eventos() {
    assert_eq!(issue_event_sentence("closed", Some("not_planned")), "closed this as not planned");
    assert_eq!(issue_event_sentence("closed", None), "closed this");
    assert_eq!(issue_event_sentence("labeled", Some("bug")), "added the bug label");
    assert_eq!(issue_event_sentence("unassigned", None), "unassigned someone");
    assert_eq!(issue_event_sentence("renamed", Some("Novo")), "renamed this to \u{201C}Novo\u{201D}");
    assert_eq!(issue_event_sentence("state-changed", Some("Done")), "moved this to Done");
    assert_eq!(issue_event_sentence("state-changed", None), "changed the state");
    assert_eq!(issue_event_sentence("reopened", Some("x")), "reopened this");
}
