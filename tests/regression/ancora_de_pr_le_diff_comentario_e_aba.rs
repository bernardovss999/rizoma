// Âncora de link de PR: comentário vira timeline, diff traz digest e faixa, aba vence hash desconhecido, GitLab aceita linha antiga.
use crate::contratos::ancora_pr::*;

const URL: &str = "https://github.com/owner/repo/pull/7";
const GITLAB: &str = "https://gitlab.com/group/repo/-/merge_requests/7";
const FORGEJO: &str = "https://codeberg.org/owner/repo/pulls/7";

fn parse(u: &str) -> Option<PullRequestAnchor> {
    parse_pull_request_anchor(Some(u))
}

fn timeline(a: &str) -> Option<PullRequestAnchor> {
    Some(PullRequestAnchor::Timeline { anchor: a.to_string() })
}

fn range(start: u64, side: Side, end: u64, end_side: Side, old_line: Option<u64>) -> PullRequestAnchorRange {
    PullRequestAnchorRange { start, side, end, end_side, old_line }
}

fn diff(digest: &str, r: Option<PullRequestAnchorRange>) -> Option<PullRequestAnchor> {
    Some(PullRequestAnchor::Diff { digest: digest.to_string(), range: r })
}

#[test]
fn apelidos_de_comentario_de_revisao() {
    for hash in ["discussion_r123", "r123", "discussion-diff-123R5-L9", "discussion-diff-123"] {
        assert_eq!(parse(&format!("{URL}#{hash}")), timeline("discussion_r123"), "{hash}");
        assert!(pull_request_anchor_matches_url("discussion_r123", Some(&format!("{URL}#{hash}"))));
    }
    for a in ["pullrequestreview-123", "issuecomment-123", "commitcomment-123", "event-123", "note_123", "comment-123"] {
        assert_eq!(parse(&format!("{URL}#{a}")), timeline(a));
    }
}

#[test]
fn digest_e_faixa_entre_lados() {
    for digest in ["a".repeat(32), "b".repeat(64)] {
        assert_eq!(parse(&format!("{URL}/files#diff-{digest}")), diff(&digest, None));
        assert_eq!(
            parse(&format!("{URL}/changes#diff-{digest}L12-R15")),
            diff(&digest, Some(range(12, Side::Left, 15, Side::Right, None)))
        );
        assert_eq!(
            parse(&format!("{URL}#diff-{digest}R42")),
            diff(&digest, Some(range(42, Side::Right, 42, Side::Right, None)))
        );
    }
}

#[test]
fn digest_do_caminho_em_md5_sha256_e_sha1() {
    let casos = [
        ("src/hello world.ts", "bcea8deb9d67b305e28c4a0b0d021615", "066802cf2cf056706e4e4951cb7dff2717a2ae32fd9797c1f1b41062d57db929", "f3f78c2026bd34f4ad36bf36e9c557dd9df528fb"),
        ("src/日本語.ts", "5c66d5d565666e46924cf80d7bbfdab3", "191b8ebf2241225db999eaf8b6ff44b07934d577f347d0ff684591eecad34944", "2ec8ce696c4c6df9419ad640fbc0d6ef4d79ebad"),
        ("old/path.ts", "f5d455478d496859b654884654393a61", "aa38d67014e2c59d51ea456a155e039f4e32f636a4c450714c3b517bb8bde7e7", "ca0d69af01140f25bafd6ab7aec204ce52a9bbb3"),
    ];
    for (path, legacy, current, gitlab) in casos {
        for digest in [legacy, current, gitlab, &gitlab[..9]] {
            assert!(pull_request_diff_path_matches(digest, path), "{path} {digest}");
            assert!(!pull_request_diff_path_matches(digest, "other.ts"), "{path} {digest}");
        }
    }
}

#[test]
fn hash_codificado_linha_invalida_e_url_invalida() {
    assert_eq!(parse(&format!("{URL}#%64iscussion_r123")), timeline("discussion_r123"));
    assert_eq!(parse(&format!("{URL}#diff-abcR0")), None);
    assert_eq!(parse(&format!("{URL}#diff-abcR9999999999999999999")), None);
    let sha = "c".repeat(40);
    for a in [format!("{sha}_0_0"), format!("{sha}_1_9999999999999999999"), format!("line_{}_0", &sha[..9])] {
        match parse(&format!("{GITLAB}/diffs#{a}")) {
            Some(PullRequestAnchor::Diff { range: None, .. }) => {}
            other => panic!("{a}: {other:?}"),
        }
    }
    assert_eq!(parse(&format!("{GITLAB}/diffs#{sha}_0_5")), diff(&sha, Some(range(5, Side::Right, 5, Side::Right, None))));
    assert_eq!(parse("invalid"), None);
    assert_eq!(parse(URL), None);
    assert_eq!(parse(&format!("{URL}#unknown")), Some(PullRequestAnchor::Summary { anchor: "unknown".into() }));
    assert_eq!(parse(&format!("{URL}/files-not-a-tab")), None);
    assert_eq!(parse(&format!("{URL}/commits/main")), None);
    assert_eq!(parse(&format!("{URL}/checks/extra")), None);
}

#[test]
fn commit_do_permalink() {
    let sha = "a".repeat(40);
    let l = |u: String| pull_request_link_commit(Some(&u));
    assert_eq!(l(format!("{URL}/commits/{sha}#diff-abcR5")), Some(sha.clone()));
    assert_eq!(l(format!("{FORGEJO}/commits/{sha}#diff-abcR5")), Some(sha.clone()));
    assert_eq!(l(format!("{URL}/files#diff-abcR5")), None);
    assert_eq!(l(format!("{GITLAB}/diffs?commit_id={sha}#{}", "b".repeat(40))), Some(sha.clone()));
    assert_eq!(l(format!("{GITLAB}/diffs?commit_id=main")), None);
    assert_eq!(l(format!("{GITLAB}?commit_id={sha}")), None);
}

#[test]
fn ancoras_do_gitlab_e_linha_removida() {
    let digest = "c".repeat(40);
    let line = |s: u64, side| range(s, side, s, side, None);
    assert_eq!(parse(&format!("{GITLAB}/diffs#{digest}")), diff(&digest, None));
    assert_eq!(parse(&format!("{GITLAB}/diffs#diff-content-{digest}")), diff(&digest, None));
    assert_eq!(parse(&format!("{GITLAB}/diffs?file={digest}")), diff(&digest, None));
    assert_eq!(parse(&format!("{GITLAB}/diffs?file={digest}#note_5")), timeline("note_5"));
    let code = parse(&format!("{GITLAB}/diffs#{digest}_248_253"));
    let with_old = PullRequestAnchorRange { old_line: Some(248), ..line(253, Side::Right) };
    assert_eq!(code, diff(&digest, Some(with_old.clone())));
    assert_eq!(resolve_pull_request_anchor_range(&with_old, |_| false), with_old);
    assert_eq!(resolve_pull_request_anchor_range(&with_old, |o| o == 248), line(248, Side::Left));
    assert_eq!(parse(&format!("{GITLAB}/diffs#{digest}_12_0")), diff(&digest, Some(line(12, Side::Left))));
    let short = &digest[..9];
    assert_eq!(parse(&format!("{GITLAB}/diffs#line_{short}_A12")), diff(short, Some(line(12, Side::Right))));
    assert_eq!(parse(&format!("{GITLAB}/diffs#line_{short}_12")), diff(short, Some(line(12, Side::Left))));
    assert_eq!(parse(&format!("{GITLAB}#{digest}_248_253")), code);
    assert_eq!(parse(&format!("{GITLAB}#{digest}")), diff(&digest, None));
    assert_eq!(parse(&format!("{GITLAB}?file={digest}")), None);
}

#[test]
fn aba_vence_hash_desconhecido() {
    let sha = "a".repeat(40);
    let casos = [
        (format!("{URL}/files"), PullRequestAnchor::Code),
        (format!("{URL}/files/"), PullRequestAnchor::Code),
        (format!("{URL}/changes"), PullRequestAnchor::Code),
        (format!("{URL}/commits/{sha}"), PullRequestAnchor::Code),
        (format!("{URL}/commits"), PullRequestAnchor::Commits),
        (format!("{URL}/checks?check_run_id=1"), PullRequestAnchor::Checks),
        (format!("{FORGEJO}/files"), PullRequestAnchor::Code),
        (format!("{GITLAB}/diffs"), PullRequestAnchor::Code),
        (format!("{GITLAB}/commits"), PullRequestAnchor::Commits),
        (format!("{GITLAB}/pipelines"), PullRequestAnchor::Checks),
    ];
    for (path, kind) in casos {
        for hash in ["", "#unknown", "#diff-abcR0", "#diff-abcR9999999999999999999", "#%ZZ"] {
            assert_eq!(parse(&format!("{path}{hash}")), Some(kind.clone()), "{path}{hash}");
        }
        assert_eq!(parse(&format!("{path}#issuecomment-123")), timeline("issuecomment-123"));
    }
}

#[test]
fn revisao_sem_texto_vai_ao_comentario_mais_antigo() {
    let review = format!("{URL}#pullrequestreview-9");
    let c = |n: u32, t: &str, r: Option<&str>| AnchoredComment {
        url: Some(format!("{URL}#discussion_r{n}")),
        created_at: t.into(),
        review_url: r.map(Into::into),
    };
    let threads = vec![vec![
        c(3, "2026-07-01T00:02:00Z", Some(&review)),
        c(2, "2026-07-01T00:01:00Z", Some(&review)),
        c(1, "2026-07-01T00:00:00Z", None),
    ]];
    assert_eq!(resolve_pull_request_review_anchor("pullrequestreview-9", &[], &threads), "discussion_r2");
    assert_eq!(resolve_pull_request_review_anchor("pullrequestreview-9", &[Some(review.clone())], &threads), "pullrequestreview-9");
    assert_eq!(resolve_pull_request_review_anchor("pullrequestreview-8", &[], &threads), "pullrequestreview-8");
    assert_eq!(resolve_pull_request_review_anchor("issuecomment-9", &[], &threads), "issuecomment-9");
}
