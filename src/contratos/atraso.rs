//! Status que só aparece depois de ficar parado um instante.
//! Espelha `delayedStatus.ts`: 400 ms para mostrar e 400 ms no mínimo visível.

pub const STATUS_SHOW_DELAY_MS: i64 = 400;
pub const STATUS_MIN_VISIBLE_MS: i64 = 400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DelayedStatus<T> {
    Idle { key: String },
    Pending { key: String, show_at: i64 },
    Shown { key: String, value: T, hold_until: i64 },
}

pub fn delayed_status_deadline<T>(state: &DelayedStatus<T>) -> Option<i64> {
    match state {
        DelayedStatus::Idle { .. } => None,
        DelayedStatus::Pending { show_at, .. } => Some(*show_at),
        DelayedStatus::Shown { hold_until, .. } => Some(*hold_until),
    }
}

pub fn shown_delayed_status<'a, T>(state: &'a DelayedStatus<T>, key: &str) -> Option<&'a T> {
    match state {
        DelayedStatus::Shown { key: shown, value, .. } if shown == key => Some(value),
        _ => None,
    }
}

pub fn step_delayed_status<T: Clone + PartialEq>(
    state: Option<DelayedStatus<T>>,
    key: &str,
    value: Option<T>,
    deadline_passed: bool,
    show_delay_ms: i64,
    now: i64,
) -> DelayedStatus<T> {
    let idle = || DelayedStatus::Idle { key: key.to_owned() };
    let pending = || DelayedStatus::Pending {
        key: key.to_owned(),
        show_at: now + show_delay_ms,
    };
    let shown = |shown_value: T| DelayedStatus::Shown {
        key: key.to_owned(),
        value: shown_value,
        hold_until: now + STATUS_MIN_VISIBLE_MS,
    };
    let Some(state) = state else {
        return if value.is_none() { idle() } else { pending() };
    };
    if state_key(&state) != key {
        return if value.is_none() { idle() } else { pending() };
    }
    match state {
        DelayedStatus::Idle { .. } => {
            if value.is_none() {
                state
            } else {
                pending()
            }
        }
        DelayedStatus::Pending { .. } => match value {
            None => idle(),
            Some(value) if deadline_passed => shown(value),
            Some(_) => state,
        },
        DelayedStatus::Shown { value: ref current, .. } => match value {
            None if deadline_passed => idle(),
            None => state,
            Some(value) if &value == current => state,
            Some(value) => shown(value),
        },
    }
}

fn state_key<T>(state: &DelayedStatus<T>) -> &str {
    match state {
        DelayedStatus::Idle { key } | DelayedStatus::Pending { key, .. } | DelayedStatus::Shown { key, .. } => key,
    }
}
