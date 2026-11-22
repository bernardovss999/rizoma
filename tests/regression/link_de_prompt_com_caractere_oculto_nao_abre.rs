// Link de prompt só com caracteres ocultos, longo ou com repositório ilegível não abre (promptLinks.test.ts).
use crate::contratos::links_prompt::*;

#[test]
fn remove_o_que_o_leitor_nao_ve_e_conta() {
    let tagged = format!("rate me{}{}", '\u{E0041}', '\u{E0042}');
    let r = sanitize_linked_prompt(&format!("a\u{200B}b\u{202E}c\u{FEFF}{tagged}"));
    assert_eq!((r.text.as_str(), r.hidden_characters), ("abcrate me", 5));
    let r = sanitize_linked_prompt("a\u{2028}b\u{2029}c");
    assert_eq!((r.text.as_str(), r.hidden_characters), ("a\nb\nc", 0));
}

#[test]
fn emoji_composto_fica_inteiro() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let text = format!("{family} \u{2764}\u{FE0F}");
    let r = sanitize_linked_prompt(&text);
    assert_eq!((r.text.as_str(), r.hidden_characters), (text.as_str(), 0));
    assert_eq!(sanitize_linked_prompt("a\u{200D}b").hidden_characters, 1);
    assert_eq!(sanitize_linked_prompt("\u{1F468}\u{200D}").hidden_characters, 1);
    assert_eq!(sanitize_linked_prompt("\u{20000}\u{200D}\u{20001}").hidden_characters, 1);
}

#[test]
fn le_prompt_com_repositorio_e_modelo() {
    let r = parse_new_thread_link("?prompt=Rate+me&repo=https://github.com/pingdotgg/t3code.git&provider=Codex&model=gpt-5").unwrap();
    assert_eq!(
        r,
        NewThreadLink::New {
            prompt: LinkedPrompt { text: "Rate me".into(), hidden_characters: 0 },
            repository: Some(PromptLinkRepository { owner: "pingdotgg".into(), name: "t3code".into() }),
            provider: Some("codex".into()),
            model: Some("gpt-5".into()),
        }
    );
}

#[test]
fn pull_request_em_tres_formas() {
    for pr in ["pingdotgg/t3code/42", "pingdotgg/t3code%2342", "https://github.com/pingdotgg/t3code/pull/42/files"] {
        assert_eq!(
            parse_new_thread_link(&format!("?pr={pr}")).unwrap(),
            NewThreadLink::PullRequest {
                pull_request: PromptLinkPullRequest { owner: "pingdotgg".into(), name: "t3code".into(), number: 42 },
                prompt: None,
            },
            "{pr}"
        );
    }
}

#[test]
fn recusa_o_que_nao_abre_com_seguranca() {
    assert!(parse_new_thread_link("?repo=a/b").is_err());
    assert!(parse_new_thread_link("?prompt=%E2%80%8B").is_err());
    assert!(parse_thread_link_prompt("?prompt=%E2%80%8B").is_err());
    assert!(parse_new_thread_link("?prompt=x&repo=../etc").is_err());
    assert_eq!(parse_new_thread_link(&format!("?prompt={}", "x".repeat(8_001))), Err(PromptLinkError::PromptTooLong));
}

#[test]
fn link_de_thread_deixa_os_outros_parametros() {
    assert_eq!(parse_thread_link_prompt("?prompt=Fix+it").unwrap().unwrap().text, "Fix it");
    assert_eq!(parse_thread_link_prompt("?panel=diff"), Ok(None));
    assert_eq!(without_prompt_link_params("?prompt=x&panel=diff"), "?panel=diff");
}

#[test]
fn link_construido_volta_igual_e_o_esquema_do_app_mapeia() {
    let repo = PromptLinkRepository { owner: "pingdotgg".into(), name: "t3code".into() };
    let search = build_new_thread_link("Swear count & rating?", Some(&repo), Some("claudeAgent"), Some("opus"));
    match parse_new_thread_link(&search).unwrap() {
        NewThreadLink::New { prompt, .. } => assert_eq!(prompt.text, "Swear count & rating?"),
        other => panic!("{other:?}"),
    }
    assert_eq!(prompt_link_app_path("t3code://new?prompt=hi").as_deref(), Some("/new?prompt=hi"));
    assert_eq!(prompt_link_app_path("t3code-dev://threads/env-1/thread-1").as_deref(), Some("/env-1/thread-1"));
    assert_eq!(prompt_link_app_path("t3code://app/index.html"), None);
    assert_eq!(prompt_link_app_path("https://evil.test/new?prompt=hi"), None);
    let deep = prompt_link_deep_link("/env-1/mcp%3A1", "t3code");
    assert_eq!(deep, "t3code://threads/env-1/mcp%3A1");
    assert_eq!(prompt_link_app_path(&deep).as_deref(), Some("/env-1/mcp%3A1"));
}
