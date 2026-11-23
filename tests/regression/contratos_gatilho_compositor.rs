// Gatilhos do compositor: /comando, #PR, $skill e @caminho; link de arquivo; /side (porte do composerTrigger.test.ts).
use crate::contratos::gatilho_compositor::*;

fn g(kind: TipoGatilho, query: &str, range_start: usize, range_end: usize) -> Option<GatilhoCompositor> {
    Some(GatilhoCompositor { kind, query: query.into(), range_start, range_end })
}
fn fim(t: &str) -> usize {
    t.chars().count()
}

#[test]
fn barra_nao_confunde_caminho_com_comando() {
    for (t, c) in [("Run /tmp/build.sh", 17), ("/etc/hosts", 10), ("Use /etc/hosts now", 7), (r"cmd /foo\bar", 12), (r"/Windows\System32", 17)] {
        assert_eq!(detect_composer_trigger(t, c), None, "{t}");
    }
    assert_eq!(detect_composer_trigger("/model", 6), g(TipoGatilho::SlashCommand, "model", 0, 6));
    assert_eq!(detect_composer_trigger("Question\n/MODEL", 15), g(TipoGatilho::SlashCommand, "MODEL", 9, 15));
    assert_eq!(detect_composer_trigger("/Model opus", 11), None);
    assert_eq!(detect_composer_trigger("Use /", 5), g(TipoGatilho::SlashCommand, "", 4, 5));
    assert_eq!(detect_composer_trigger("Use /review", 11), g(TipoGatilho::SlashCommand, "review", 4, 11));
    for t in ["Use/review", "https://example.com/review", "Use /review "] {
        assert_eq!(detect_composer_trigger(t, fim(t)), None, "{t}");
    }
}

#[test]
fn pr_fica_fora_dos_parenteses() {
    for (p, q, s) in [("", "", ""), ("Compare ", "8737", ""), ("Compare (", "", ")"), ("Compare(", "fix-name", ")"), ("((", "fix_name", "))"), ("[", "8737", "]"), ("{", "8737", "}"), ("【", "修正", "】")] {
        let t = format!("{p}#{q}");
        assert_eq!(detect_composer_trigger(&format!("{t}{s}"), fim(&t)), g(TipoGatilho::PullRequest, q, fim(p), fim(&t)), "{t}");
    }
    for t in ["# Heading", "issue#123", "https://example.com/#123", "(#123)", "[issue#123", "[#_fix", "]#123"] {
        assert_eq!(detect_composer_trigger(t, fim(t)), None, "{t}");
    }
    assert_eq!(detect_composer_trigger("Use @src/(#1", 12), g(TipoGatilho::Path, "src/(#1", 4, 12));
    assert_eq!(detect_composer_trigger("Use $review(#1", 14), g(TipoGatilho::Skill, "review(#1", 4, 14));
}

#[test]
fn skill_nao_confunde_dinheiro() {
    for p in ["$", "€", "𑿝"] {
        let t = format!("Use {p}review");
        assert_eq!(detect_composer_trigger(&t, fim(&t)), g(TipoGatilho::Skill, "review", 4, fim(&t)), "{p}");
    }
    for t in ["budget $9.99", "only $.99", "about €20", "raise $10k", "$1,000", "£2e6", "raise $10k."] {
        assert_eq!(detect_composer_trigger(t, fim(t)), None, "{t}");
    }
    for t in ["$", "$1password", "$2fa"] {
        let r = detect_composer_trigger(t, fim(t)).unwrap();
        assert_eq!((r.kind, r.query.as_str()), (TipoGatilho::Skill, &t[1..]), "{t}");
    }
}

#[test]
fn link_de_arquivo_troca_de_trecho_e_side() {
    assert_eq!(serialize_composer_file_link("docs/My File (draft).md"), "[My File (draft).md](docs/My%20File%20%28draft%29.md)");
    assert_eq!(serialize_composer_file_link(r"C:\repo\src\index.ts"), "[index.ts](C:%5Crepo%5Csrc%5Cindex.ts)");
    assert_eq!(serialize_composer_file_link("pkg/__init__.py"), r"[\_\_init\_\_.py](pkg/__init__.py)");
    assert_eq!(serialize_composer_file_link("notes/*draft*.md"), r"[\*draft\*.md](notes/*draft*.md)");
    assert_eq!(serialize_composer_file_link("@scope/package.json"), "[package.json](@scope/package.json)");
    assert_eq!(replace_text_range("Use @sr now", 4, 7, "[a](a) "), ("Use [a](a)  now".to_owned(), 11));
    assert_eq!(replace_text_range("ab", 5, 1, "x"), ("abx".to_owned(), 3));
    assert!(is_clear_composer_command("  /CLEAR  "));
    assert!(!is_clear_composer_command("/clear now"));
    assert_eq!(parse_side_chat_command("/side"), Some(String::new()));
    assert_eq!(parse_side_chat_command("  /SIDE  why does this fail?\nline two "), Some("why does this fail?\nline two".into()));
    assert_eq!(parse_side_chat_command("/btw check @src/a.ts"), Some("check @src/a.ts".into()));
    for t in ["/sidebar", "/btwx", "ask /side later"] {
        assert_eq!(parse_side_chat_command(t), None);
    }
}
