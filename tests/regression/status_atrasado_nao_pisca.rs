// O status só aparece depois de permanecer, e não pisca ao sumir no mesmo instante.
use crate::contratos::atraso::{
    delayed_status_deadline, shown_delayed_status, step_delayed_status, DelayedStatus,
};

fn step(state: Option<DelayedStatus<String>>, value: Option<&str>, now: i64, key: &str) -> DelayedStatus<String> {
    let deadline = state.as_ref().and_then(delayed_status_deadline);
    step_delayed_status(
        state,
        key,
        value.map(str::to_owned),
        deadline.is_some_and(|deadline| now >= deadline),
        400,
        now,
    )
}

#[test]
fn status_atrasado_nao_pisca() {
    let pending = step(None, Some("syncing"), 0, "thread-1");
    assert_eq!(delayed_status_deadline(&pending), Some(400));
    assert_eq!(step(Some(pending.clone()), Some("syncing"), 399, "thread-1"), pending);
    let shown = step(Some(pending), Some("syncing"), 400, "thread-1");
    assert_eq!(shown_delayed_status(&shown, "thread-1").map(String::as_str), Some("syncing"));

    let slow = step_delayed_status(None, "thread-1", Some("failed".to_owned()), false, 5_000, 0);
    assert_eq!(delayed_status_deadline(&slow), Some(5_000));
    assert!(shown_delayed_status(&step(Some(slow.clone()), Some("failed"), 4_999, "thread-1"), "thread-1").is_none());
    assert_eq!(
        shown_delayed_status(&step(Some(slow.clone()), Some("failed"), 5_000, "thread-1"), "thread-1").map(String::as_str),
        Some("failed")
    );
    assert!(matches!(step(Some(slow), None, 200, "thread-1"), DelayedStatus::Idle { .. }));

    let pending = step(None, Some("syncing"), 0, "thread-1");
    let cleared = step(Some(pending), None, 200, "thread-1");
    assert!(matches!(cleared, DelayedStatus::Idle { .. }));
    assert_eq!(delayed_status_deadline(&step(Some(cleared), Some("syncing"), 300, "thread-1")), Some(700));

    let pending = step(None, Some("connecting"), 0, "thread-1");
    let changed = step(Some(pending.clone()), Some("syncing"), 200, "thread-1");
    assert_eq!(changed, pending);
    assert_eq!(
        shown_delayed_status(&step(Some(changed), Some("syncing"), 400, "thread-1"), "thread-1").map(String::as_str),
        Some("syncing")
    );

    let shown = step(Some(step(None, Some("syncing"), 0, "thread-1")), Some("syncing"), 400, "thread-1");
    assert_eq!(delayed_status_deadline(&shown), Some(800));
    assert_eq!(step(Some(shown.clone()), None, 500, "thread-1"), shown);
    assert!(matches!(step(Some(shown), None, 800, "thread-1"), DelayedStatus::Idle { .. }));

    let shown = step(Some(step(None, Some("syncing"), 0, "thread-1")), Some("syncing"), 400, "thread-1");
    assert_eq!(step(Some(shown.clone()), Some("syncing"), 900, "thread-1"), shown);
    assert!(matches!(step(Some(shown), None, 1000, "thread-1"), DelayedStatus::Idle { .. }));

    let shown = step(Some(step(None, Some("syncing"), 0, "thread-1")), Some("syncing"), 400, "thread-1");
    let replaced = step(Some(shown), Some("replaying"), 600, "thread-1");
    assert_eq!(shown_delayed_status(&replaced, "thread-1").map(String::as_str), Some("replaying"));
    assert_eq!(delayed_status_deadline(&replaced), Some(1000));

    let shown = step(Some(step(None, Some("syncing"), 0, "thread-1")), Some("syncing"), 400, "thread-1");
    assert!(shown_delayed_status(&shown, "thread-2").is_none());
    let other = step(Some(shown.clone()), Some("syncing"), 500, "thread-2");
    assert!(shown_delayed_status(&other, "thread-2").is_none());
    assert_eq!(delayed_status_deadline(&other), Some(900));
    let cleared = step(Some(shown), None, 500, "cleared");
    assert!(shown_delayed_status(&cleared, "cleared").is_none());
    let retry = step_delayed_status(Some(cleared), "thread-1", Some("failed".into()), false, 5_000, 501);
    assert!(shown_delayed_status(&retry, "thread-1").is_none());
    assert_eq!(delayed_status_deadline(&retry), Some(5_501));
}
