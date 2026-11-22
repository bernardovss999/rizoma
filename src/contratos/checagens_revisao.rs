//! Checagens do detalhe do pull request (`packages/client-runtime/src/pullRequestChecks.ts`).
//! Um merge já concluído não volta a "open" quando chegam checks mais novos.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestCheck {
    pub name: String,
    pub status: String,
    pub url: Option<String>,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestChecks {
    pub state: String,
    pub checks: Vec<PullRequestCheck>,
    pub observed_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestDetail {
    pub title: String,
    pub state: String,
    pub checks: Vec<PullRequestCheck>,
    pub observed_at: Option<i64>,
}

pub fn resolve_pull_request_detail_checks(
    detail: Option<&PullRequestDetail>,
    checks: Option<&PullRequestChecks>,
    checks_are_newer: bool,
) -> Option<PullRequestDetail> {
    let (Some(detail), Some(checks)) = (detail, checks) else {
        return detail.cloned();
    };
    let newer = match (detail.observed_at, checks.observed_at) {
        (Some(detail_at), Some(checks_at)) => checks_at >= detail_at,
        _ => checks_are_newer,
    };
    if !newer { return Some(detail.clone()); }
    let mut next = detail.clone();
    next.state = if detail.state == "merged" { "merged".into() } else { checks.state.clone() };
    next.checks = checks.checks.clone();
    Some(next)
}

/// Check ainda em curso pede uma sondagem mais curta do que uma cabeça já assentada.
pub fn pull_request_checks_refresh_interval_ms(checks: &[PullRequestCheck]) -> u64 {
    if checks.is_empty() || checks.iter().any(|check| check.status == "pending" || check.status == "action-required") {
        45_000
    } else {
        60_000
    }
}
