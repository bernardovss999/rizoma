// Habilidade e menção dentro de TeX não viram chip; preço e pacote com escopo continuam texto.
use crate::contratos::tokens_compositor::{collect_composer_inline_tokens, composer_math_ranges, serialize_composer_file_link};

fn sources(text: &str) -> Vec<String> {
    collect_composer_inline_tokens(text, &[]).into_iter().map(|token| token.source).collect()
}

#[test]
fn coleta_links_mencoes_e_habilidades() {
    let text = "Use $ui and inspect [Chat.tsx](src/Chat.tsx) with @AGENTS.md please";
    let tokens = collect_composer_inline_tokens(text, &[]);
    let found: Vec<_> = tokens.iter().map(|token| (token.kind, token.value.as_str(), token.source.as_str(), token.start, token.end)).collect();
    assert_eq!(
        found,
        vec![
            ("skill", "ui", "$ui", 4, 7),
            ("mention", "src/Chat.tsx", "[Chat.tsx](src/Chat.tsx)", 20, 44),
            ("mention", "AGENTS.md", "@AGENTS.md", 50, 60),
        ]
    );
    for prefix in ["$", "€", "𑿝"] {
        let text = format!("Use {prefix}2spec next");
        let tokens = collect_composer_inline_tokens(&text, &[]);
        assert_eq!(tokens.len(), 1, "{prefix}");
        assert_eq!(tokens[0].value, "2spec");
        assert_eq!(tokens[0].source, format!("{prefix}2spec"));
        assert_eq!(tokens[0].start, 4);
        assert_eq!(tokens[0].end, 9 + prefix.encode_utf16().count());
    }
    for prose in ["I'll pay $20 tomorrow", "Budget is $1_000 total", "Budget is $20k tomorrow", "Cost is $100M total", "Limit is $1e6 here", "Use $ui", "Inspect @AGENTS.md"] {
        assert_eq!(sources(prose), Vec::<String>::new(), "{prose}");
    }
    let with_delimiter = "[package.json](package.json) ";
    let confirmed = collect_composer_inline_tokens(with_delimiter, &[]);
    assert_eq!(collect_composer_inline_tokens(with_delimiter.trim_end(), &confirmed), confirmed);
    assert!(collect_composer_inline_tokens("[package.json](package-json)", &confirmed).is_empty());
    for reference in ["@expo/ui", "@jane/foo.js", "@scope/pkg/sub/path"] {
        assert!(collect_composer_inline_tokens(&format!("Install {reference} next"), &[]).is_empty(), "{reference}");
    }
    for reference in ["@namespace.foo(bar)", "@écrire(option)", "@e\u{0301}crire(option)"] {
        assert!(collect_composer_inline_tokens(&format!("{reference}\nclass Example {{}}"), &[]).is_empty(), "{reference}");
    }
    for reference in ["@\"foo(bar)\"", "[foo(bar)](foo%28bar%29)"] {
        let tokens = collect_composer_inline_tokens(&format!("{reference} "), &[]);
        assert_eq!(tokens.len(), 1, "{reference}");
        assert_eq!(tokens[0].kind, "mention");
        assert_eq!(tokens[0].value, "foo(bar)");
        assert_eq!(tokens[0].source, reference);
    }
    let agents = collect_composer_inline_tokens("Inspect @README.md (notes)", &[]);
    assert_eq!(agents[0].value, "README.md");
    assert_eq!(agents[0].start, 8);
    assert_eq!(agents[0].end, 18);
    let scoped = collect_composer_inline_tokens("Inspect [sub](@scope/pkg/sub) next", &[]);
    assert_eq!(scoped[0].value, "@scope/pkg/sub");
    let quoted = collect_composer_inline_tokens("Inspect @\"expo/ui\" next", &[]);
    assert_eq!(quoted[0].value, "expo/ui");
    assert_eq!(quoted[0].source, "@\"expo/ui\"");

    let label = format!("{}.tsx", "a".repeat(508));
    let kept = collect_composer_inline_tokens(&format!("see [{label}](src/{label}) ok"), &[]);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].value, format!("src/{label}"));
    let label = format!("{}.tsx", "a".repeat(509));
    assert!(collect_composer_inline_tokens(&format!("see [{label}](src/{label}) ok"), &[]).is_empty());
    assert!(collect_composer_inline_tokens("see [checkout.png](t3-context://v1/image/ctx_abc) ok", &[]).is_empty());
    assert!(collect_composer_inline_tokens("see ![ctx_abc](t3-context://v1/image/ctx_abc) ok", &[]).is_empty());

    let source = "\\[\\text{use $browser and @README.md here}\\] then $real-skill ";
    assert_eq!(sources(source), vec!["$real-skill".to_owned()]);
    for path in ["app/routes/posts.$postId.tsx", "src/routes/_chat.$environmentId.$threadId.tsx", "pages/posts/[id].tsx", "app/blog/[...slug].tsx"] {
        let link = serialize_composer_file_link(path);
        let tokens = collect_composer_inline_tokens(&format!("fix {link} please"), &[]);
        assert_eq!(tokens.len(), 1, "{path} {link}");
        assert_eq!(tokens[0].kind, "mention");
        assert_eq!(tokens[0].value, path);
        assert_eq!(tokens[0].source, link);
    }
    for path in ["app/routes/posts.$postId.tsx", "pages/posts/[id].tsx"] {
        let link = serialize_composer_file_link(path);
        let confirmed = collect_composer_inline_tokens(&format!("fix {link} "), &[]);
        assert_eq!(confirmed.len(), 1);
        assert_eq!(collect_composer_inline_tokens(&format!("fix {link}"), &confirmed), confirmed);
        assert!(collect_composer_inline_tokens(&format!("fix {link}"), &[]).is_empty());
    }
    for source in ["before $x + @README.md$ after", "before \\(x + @README.md\\) after", "\\[x + @README.md\\] after", "\\[\\text{use @README.md}\\] then go "] {
        assert!(collect_composer_inline_tokens(source, &[]).is_empty(), "{source}");
    }
    let link = serialize_composer_file_link("app/routes/posts.$postId.tsx");
    let text = format!("{link} sets $x_i$");
    let mentions = collect_composer_inline_tokens(&text, &[]);
    let formulas = composer_math_ranges(&text, &mentions);
    assert_eq!(formulas.iter().map(|formula| formula.source.as_str()).collect::<Vec<_>>(), vec!["$x_i$"]);
}
