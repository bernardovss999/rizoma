// Check mais novo atualiza a lista; um pull request já merged não reabre.
use crate::contratos::checagens_revisao::{
    pull_request_checks_refresh_interval_ms, resolve_pull_request_detail_checks, PullRequestCheck, PullRequestChecks, PullRequestDetail,
};

fn check(name: &str, status: &str) -> PullRequestCheck {
    PullRequestCheck { name: name.into(), status: status.into(), url: None, description: None }
}

fn detail(state: &str, checks: Vec<PullRequestCheck>, observed_at: Option<i64>) -> PullRequestDetail {
    PullRequestDetail { title: "Cache the title".into(), state: state.into(), checks, observed_at }
}

#[test]
fn checagem_nova_preserva_o_resto_e_o_merge() {
    let original = detail("open", vec![check("build", "pending"), check("test", "pending")], None);
    let checks = vec![check("build", "pending"), check("test", "success")];
    let frescas = PullRequestChecks { state: "closed".into(), checks: checks.clone(), observed_at: None };
    let aplicado = resolve_pull_request_detail_checks(Some(&original), Some(&frescas), true).unwrap();
    assert_eq!(aplicado.title, "Cache the title");
    assert_eq!(aplicado.state, "closed");
    assert_eq!(aplicado.checks, checks);
    let igual = resolve_pull_request_detail_checks(Some(&original), Some(&frescas), false).unwrap();
    assert_eq!(igual, original);
    assert_eq!(resolve_pull_request_detail_checks(Some(&original), None, true).unwrap(), original);
    assert!(resolve_pull_request_detail_checks(None, Some(&frescas), true).is_none());

    let cached = detail("open", vec![check("build", "pending")], Some(1_000));
    let mais_novas = PullRequestChecks {
        state: "open".into(),
        checks: vec![check("build", "success")],
        observed_at: Some(2_000),
    };
    let resolvido = resolve_pull_request_detail_checks(Some(&cached), Some(&mais_novas), false).unwrap();
    assert_eq!(resolvido.checks[0].status, "success");
    assert_eq!(resolvido.observed_at, Some(1_000));
    let sem_carimbo = PullRequestChecks { observed_at: None, ..mais_novas.clone() };
    assert_eq!(
        resolve_pull_request_detail_checks(Some(&cached), Some(&sem_carimbo), true).unwrap().checks[0].status,
        "success"
    );
    let refreshed = detail("open", vec![check("build", "pending")], Some(3_000));
    assert_eq!(resolve_pull_request_detail_checks(Some(&refreshed), Some(&mais_novas), true).unwrap(), refreshed);

    let merged = detail("merged", vec![], Some(1_000));
    let aberto = PullRequestChecks { state: "open".into(), observed_at: Some(2_000), checks: vec![check("build", "success")] };
    let ficou = resolve_pull_request_detail_checks(Some(&merged), Some(&aberto), true).unwrap();
    assert_eq!(ficou.state, "merged");
    assert_eq!(ficou.checks[0].status, "success");

    assert_eq!(pull_request_checks_refresh_interval_ms(&[]), 45_000);
    assert_eq!(pull_request_checks_refresh_interval_ms(&[check("build", "pending")]), 45_000);
    assert_eq!(pull_request_checks_refresh_interval_ms(&[check("build", "action-required")]), 45_000);
    assert_eq!(pull_request_checks_refresh_interval_ms(&[check("build", "success")]), 60_000);
}
