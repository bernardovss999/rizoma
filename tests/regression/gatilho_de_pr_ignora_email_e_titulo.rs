// Gatilho de PR no compositor: e-mail, `@-x`, `C#` e `## Título` não disparam; completar reaproveita o espaço seguinte.
use crate::contratos::gatilho_pr::*;

fn gitlab() -> PullRequestCompletionSupport {
    PullRequestCompletionSupport { mentions: true, reference_sigils: vec!['#', '!'] }
}

#[test]
fn acha_o_gatilho() {
    let casos: [(&str, usize, char, &str); 11] = [
        ("@", 0, '@', ""), ("cc @ju", 3, '@', "ju"), ("line one\n@first.last", 9, '@', "first.last"),
        ("@jane-doe more", 0, '@', "jane-doe"), ("cc @김철", 3, '@', "김철"), ("@ㄱ", 0, '@', "ㄱ"),
        ("@प्रिया", 0, '@', "प्रिया"), ("fixes #", 6, '#', ""), ("see #12", 4, '#', "12"),
        ("after !5", 6, '!', "5"), ("#crash", 0, '#', "crash"),
    ];
    for (text, start, sigil, query) in casos {
        let cursor = start + 1 + query.chars().count();
        let t = detect_pull_request_composer_trigger(text, cursor, &gitlab()).unwrap_or_else(|| panic!("{text:?}"));
        assert_eq!((t.sigil, t.query.as_str(), t.range_start, t.range_end), (sigil, query, start, cursor), "{text:?}");
        assert_eq!(t.kind == PullRequestTriggerKind::Mention, sigil == '@');
    }
}

#[test]
fn ignora_o_que_nao_e_gatilho() {
    for (text, cursor) in [
        ("mail me at jane@example.com", 27), ("@jane done", 10), ("@-jane", 6), ("`@decorator`", 11),
        ("@jane", 3), ("C#", 2), ("![image", 7), ("## Heading", 2),
    ] {
        assert!(detect_pull_request_composer_trigger(text, cursor, &gitlab()).is_none(), "{text:?}");
    }
}

#[test]
fn host_sem_o_sinal_nao_completa() {
    let so_mencao = PullRequestCompletionSupport { mentions: true, reference_sigils: vec!['#'] };
    assert!(detect_pull_request_composer_trigger("@ju", 3, &PullRequestCompletionSupport::default()).is_none());
    assert!(detect_pull_request_composer_trigger("#12", 3, &PullRequestCompletionSupport { mentions: true, reference_sigils: vec![] }).is_none());
    assert!(detect_pull_request_composer_trigger("!important", 10, &so_mencao).is_none());
}

#[test]
fn completar_poe_espaco_ou_reaproveita() {
    for suffix in ["", "\nnext line", "\r\nnext line"] {
        let text = format!("thanks @ju{suffix}");
        let t = detect_pull_request_composer_trigger(&text, "thanks @ju".chars().count(), &gitlab()).unwrap();
        let (out, cursor) = insert_pull_request_completion(&text, &t, "@julius");
        assert_eq!(out, format!("thanks @julius {suffix}"));
        assert_eq!(cursor, "thanks @julius ".chars().count());
    }
    let t = detect_pull_request_composer_trigger("#1 please look", 2, &gitlab()).unwrap();
    let (out, cursor) = insert_pull_request_completion("#1 please look", &t, "#123");
    assert_eq!((out.as_str(), cursor), ("#123 please look", 5));
    assert!(detect_pull_request_composer_trigger(&out, cursor, &gitlab()).is_none());
}

#[test]
fn busca_com_debounce() {
    assert_eq!(debounced_pull_request_completion_search('#', Some("#crash")).as_deref(), Some("crash"));
    assert_eq!(debounced_pull_request_completion_search('@', Some("@")), None);
    assert_eq!(debounced_pull_request_completion_search('#', Some("#cra")).as_deref(), Some("cra"));
    assert_eq!(debounced_pull_request_completion_search('!', Some("#12")), None);
    assert_eq!(debounced_pull_request_completion_search('#', None), None);
    assert_eq!(pull_request_completion_key(None), None);
}

#[test]
fn estreita_mencoes_e_referencias() {
    let u = |l: &str, n: Option<&str>| PullRequestMentionUser { login: l.into(), name: n.map(Into::into) };
    let users = [u("TonybynMp4", None), u("16g", Some("Tom")), u("theo", Some("Theo"))];
    let logins: Vec<_> = narrow_pull_request_mentions(&users, "to", 5).into_iter().map(|x| x.login).collect();
    assert_eq!(logins, ["TonybynMp4", "16g"]);
    assert_eq!(narrow_pull_request_mentions(&users, "", 2).len(), 2);
    let c = |r: &str, n: i64, t: &str| PullRequestReferenceCandidate { reference: r.into(), number: n, title: t.into() };
    let cands = [c("#12", 12, "Crash on start"), c("!12", 12, "Fix the crash"), c("#3", 3, "Issue 12 follow-up"), c("#120", 120, "Docs")];
    let refs = |s, q| narrow_pull_request_references(&cands, s, q, 5).into_iter().map(|x| x.reference).collect::<Vec<_>>();
    assert_eq!(refs('#', "12"), ["#12", "#3", "#120"]);
    assert_eq!(refs('!', "CRASH"), ["!12"]);
    assert_eq!(refs('#', ""), ["#12", "#3", "#120"]);
}
