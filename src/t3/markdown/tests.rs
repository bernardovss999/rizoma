//! Testes do leitor de Markdown: blocos, trechos, streaming, listas, tabelas, fórmulas e destinos de link.

use super::*;

fn t(s: &str) -> Inline {
    Inline::Text(s.into())
}

fn par(s: &str) -> Block {
    Block::Paragraph(vec![t(s)])
}

#[test]
fn titulos_paragrafos_e_linhas() {
    let blocos = parse("# Título\n\nUm parágrafo\ncom duas linhas.\n\n---\n\n### Três ###\nSubtítulo\n---\nOutro\n===");
    assert_eq!(
        blocos,
        vec![
            Block::Heading { level: 1, text: vec![t("Título")] },
            par("Um parágrafo com duas linhas."),
            Block::Rule,
            Block::Heading { level: 3, text: vec![t("Três")] },
            Block::Heading { level: 2, text: vec![t("Subtítulo")] },
            Block::Heading { level: 1, text: vec![t("Outro")] },
        ]
    );
    assert_eq!(parse("#sem espaço"), vec![par("#sem espaço")]);
}

#[test]
fn negrito_italico_codigo_link_e_riscado() {
    assert_eq!(
        parse_inline("**forte** e *leve* com `x = 1`, [site](https://sett.company \"t\") e ~~velho~~"),
        vec![
            Inline::Bold(vec![t("forte")]),
            t(" e "),
            Inline::Italic(vec![t("leve")]),
            t(" com "),
            Inline::Code("x = 1".into()),
            t(", "),
            Inline::Link { text: "site".into(), url: "https://sett.company".into() },
            t(" e "),
            Inline::Strike(vec![t("velho")]),
        ]
    );
    assert_eq!(parse_inline("***os dois***"), vec![Inline::Bold(vec![Inline::Italic(vec![t("os dois")])])]);
    assert_eq!(parse_inline("**negrito com *itálico* dentro**"), vec![Inline::Bold(vec![t("negrito com "), Inline::Italic(vec![t("itálico")]), t(" dentro")])]);
}

#[test]
fn sublinhado_no_meio_da_palavra_escape_e_asterisco_solto_ficam_texto() {
    assert_eq!(parse_inline("snake_case_nome e __init__"), vec![t("snake_case_nome e "), Inline::Bold(vec![t("init")])]);
    assert_eq!(parse_inline("\\*literal\\* e 2 * 3 = 6"), vec![t("*literal* e 2 * 3 = 6")]);
    assert_eq!(parse_inline("*sem par"), vec![t("*sem par")]);
    assert_eq!(parse_inline("`a ** b`"), vec![Inline::Code("a ** b".into())]);
}

#[test]
fn streaming_negrito_sem_par_fica_em_negrito_sem_asteriscos() {
    assert_eq!(parse_inline("Resultado: **quase pron"), vec![t("Resultado: "), Inline::Bold(vec![t("quase pron")])]);
    assert_eq!(parse_inline("ver `cód"), vec![t("ver `cód")]);
    assert_eq!(parse_inline("[link](https://ex"), vec![t("[link](https://ex")]);
}

#[test]
fn streaming_cerca_de_codigo_aberta_vira_bloco_ainda_aberto() {
    assert_eq!(
        parse("Veja:\n\n```rust\nfn main() {\n    println!(\"oi\");"),
        vec![par("Veja:"), Block::CodeBlock { lang: "rust".into(), code: "fn main() {\n    println!(\"oi\");".into(), closed: false }]
    );
    assert_eq!(
        parse("~~~\n**não é negrito**\n~~~\ndepois"),
        vec![Block::CodeBlock { lang: String::new(), code: "**não é negrito**".into(), closed: true }, par("depois")]
    );
    assert_eq!(parse("````md\n```\ndentro\n```\n````"), vec![Block::CodeBlock { lang: "md".into(), code: "```\ndentro\n```".into(), closed: true }]);
}

#[test]
fn listas_aninhadas_numeradas_e_de_tarefas() {
    let blocos = parse("- um\n- dois\n  - dois.a\n  - dois.b\n- três\n\n3. c\n4. d\n\n- [x] feito\n- [ ] falta");
    assert_eq!(blocos.len(), 3);
    let Block::List { ordered: false, items, .. } = &blocos[0] else { panic!("{blocos:?}") };
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].blocks, vec![par("um")]);
    let Block::List { items: sub, .. } = &items[1].blocks[1] else { panic!("{:?}", items[1]) };
    assert_eq!(sub.iter().map(|i| i.blocks.clone()).collect::<Vec<_>>(), vec![vec![par("dois.a")], vec![par("dois.b")]]);
    assert_eq!(blocos[1], Block::List { ordered: true, start: 3, items: vec![ListItem { checked: None, blocks: vec![par("c")] }, ListItem { checked: None, blocks: vec![par("d")] }] });
    let Block::List { items: tarefas, .. } = &blocos[2] else { panic!() };
    assert_eq!(tarefas.iter().map(|i| i.checked).collect::<Vec<_>>(), vec![Some(true), Some(false)]);
    assert_eq!(tarefas[0].blocks, vec![par("feito")]);
}

// markdownListIndentation.test.tsx: "renders same-line over-indented list content as list text"
#[test]
fn item_com_recuo_exagerado_e_texto_da_lista_nao_codigo() {
    let blocos = parse("why did you do this?\n\n-       for (const step of rest.steps) {\n-           if (step.request.body) {\n-               step.request.body = \"<redacted>\";\n-           }\n-       }");
    let Block::List { items, .. } = &blocos[1] else { panic!("{blocos:?}") };
    assert_eq!(items[0].blocks, vec![par("for (const step of rest.steps) {")]);
    assert_eq!(items[2].blocks, vec![par("step.request.body = \"<redacted>\";")]);
    assert!(!format!("{blocos:?}").contains("CodeBlock"));
}

// markdownListIndentation.test.tsx: "preserves every recovered block separated by blank lines" e "recursively
// normalizes lists in recovered tail blocks"
#[test]
fn blocos_do_item_separados_por_linha_em_branco_continuam_no_item() {
    let blocos = parse("-       **first block**\n\n        [second block](https://example.com)");
    let Block::List { items, .. } = &blocos[0] else { panic!() };
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].blocks[0], Block::Paragraph(vec![Inline::Bold(vec![t("first block")])]));
    assert_eq!(items[0].blocks[1], Block::Paragraph(vec![Inline::Link { text: "second block".into(), url: "https://example.com".into() }]));

    let blocos = parse("-       first block\n\n        -       nested block");
    let Block::List { items, .. } = &blocos[0] else { panic!() };
    let Block::List { items: sub, .. } = &items[0].blocks[1] else { panic!("{items:?}") };
    assert_eq!(sub[0].blocks, vec![par("nested block")]);
}

#[test]
fn codigo_cercado_dentro_de_item_de_lista() {
    let blocos = parse("1. Rode:\n   ```sh\n   cargo test\n   ```\n2. Pronto");
    let Block::List { items, .. } = &blocos[0] else { panic!() };
    assert_eq!(items[0].blocks[1], Block::CodeBlock { lang: "sh".into(), code: "cargo test".into(), closed: true });
    assert_eq!(items[1].blocks, vec![par("Pronto")]);
}

#[test]
fn citacao_com_lista_e_continuacao_preguicosa() {
    let blocos = parse("> Nota:\n> - a\n> - b\n\n> linha um\nlinha dois");
    let Block::Quote(dentro) = &blocos[0] else { panic!() };
    assert_eq!(dentro[0], par("Nota:"));
    assert!(matches!(dentro[1], Block::List { .. }));
    assert_eq!(blocos[1], Block::Quote(vec![par("linha um linha dois")]));
}

#[test]
fn tabela_com_alinhamento_celulas_vazias_e_barra_escapada() {
    let blocos = parse("| Nome | Valor | Obs |\n|:-----|------:|:---:|\n| a | `1|2` | **x** |\n| b \\| c | 3 |\n\ndepois");
    assert_eq!(
        blocos[0],
        Block::Table {
            header: vec![vec![t("Nome")], vec![t("Valor")], vec![t("Obs")]],
            align: vec![Align::Left, Align::Right, Align::Center],
            rows: vec![
                vec![vec![t("a")], vec![Inline::Code("1|2".into())], vec![Inline::Bold(vec![t("x")])]],
                vec![vec![t("b | c")], vec![t("3")], vec![]],
            ],
        }
    );
    assert_eq!(blocos[1], par("depois"));
    // sem a linha de delimitação (ainda chegando) é parágrafo
    assert_eq!(parse("| a | b |"), vec![par("| a | b |")]);
}

#[test]
fn links_automaticos_e_quebra_de_linha_forcada() {
    assert_eq!(
        parse_inline("veja https://sett.company/a?b=1. e <https://x.dev>"),
        vec![
            t("veja "),
            Inline::Link { text: "https://sett.company/a?b=1".into(), url: "https://sett.company/a?b=1".into() },
            t(". e "),
            Inline::Link { text: "https://x.dev".into(), url: "https://x.dev".into() },
        ]
    );
    assert_eq!(parse_inline("um  \ndois"), vec![t("um"), Inline::LineBreak, t("dois")]);
    assert_eq!(parse_inline("![logo](img/a.png)"), vec![Inline::Link { text: "logo".into(), url: "img/a.png".into() }]);
    assert_eq!(parse_inline("hhttps://x"), vec![t("hhttps://x")]);
}

#[test]
fn texto_simples_e_crlf() {
    let blocos = parse("**Oi**\r\nmundo\r\n");
    assert_eq!(blocos, vec![Block::Paragraph(vec![Inline::Bold(vec![t("Oi")]), t(" mundo")])]);
    let Block::Paragraph(p) = &blocos[0] else { panic!() };
    assert_eq!(to_plain(p), "Oi mundo");
    assert!(parse("").is_empty());
    assert!(parse("\n\n  \n").is_empty());
}

#[test]
fn math_inline_em_todos_os_delimitadores_e_rotulo_de_link() {
    assert_eq!(
        parse_inline("x = $y^2$ e $$\\frac{1}{2}$$ mais \\(\\alpha\\) ou \\[x_1\\]"),
        vec![
            t("x = "),
            Inline::Math { tex: "y^2".into(), display: false },
            t(" e "),
            Inline::Math { tex: r"\frac{1}{2}".into(), display: true },
            t(" mais "),
            Inline::Math { tex: r"\alpha".into(), display: false },
            t(" ou "),
            Inline::Math { tex: "x_1".into(), display: true },
        ]
    );
    assert_eq!(
        parse_inline("[área $x^2$](https://example.test/?select=$select)"),
        vec![Inline::Link { text: "área x²".into(), url: "https://example.test/?select=$select".into() }]
    );
}

#[test]
fn math_em_bloco_fence_e_delimitadores_de_linha() {
    assert_eq!(parse("$$\nx^2 + 1\n$$"), vec![Block::Math("x^2 + 1".into())]);
    assert_eq!(parse("\\[\n\\alpha + \\beta\n\\]"), vec![Block::Math(r"\alpha + \beta".into())]);
    assert_eq!(parse("```math\nx^2\n```"), vec![Block::Math("x^2".into())]);
    assert_eq!(
        parse("```math\nx^2"),
        vec![Block::CodeBlock { lang: "math".into(), code: "x^2".into(), closed: false }]
    );
    assert_eq!(parse("$$\nx^2"), vec![par("$$ x^2")]);
}

#[test]
fn math_nao_consume_codigo_dolares_escapados_precos_ou_variaveis() {
    assert_eq!(
        parse_inline("`$x$` e \\$x$; preço $5 e $10; $HOME,$PATH"),
        vec![Inline::Code("$x$".into()), t(" e $x$; preço $5 e $10; $HOME,$PATH")]
    );
    assert_eq!(parse_inline("$E$ = mc^2"), vec![Inline::Math { tex: "E".into(), display: false }, t(" = mc^2")]);
}

#[test]
fn tabela_nao_separa_barra_vertical_dentro_de_formula() {
    let blocks = parse("| Fórmula | valor |\n| --- | --- |\n| $a|b$ | 2 |");
    let Block::Table { rows, .. } = &blocks[0] else { panic!("tabela") };
    assert_eq!(rows[0][0], vec![Inline::Math { tex: "a|b".into(), display: false }]);
    assert_eq!(rows[0][1], vec![t("2")]);
}

#[test]
fn destinos_de_link_seguros_para_web_editor_e_arquivos_locais() {
    assert_eq!(resolve_link_target("https://example.test/a", "C:/repo"), Some(LinkTarget::Browser("https://example.test/a".into())));
    assert_eq!(resolve_link_target("//example.test/a", "C:/repo"), Some(LinkTarget::Browser("https://example.test/a".into())));
    assert_eq!(resolve_link_target("mailto:dev@example.test", "C:/repo"), Some(LinkTarget::Browser("mailto:dev@example.test".into())));
    let Some(LinkTarget::Editor { path, line, column }) = resolve_link_target("src/main.ts:42:7", "C:/repo") else { panic!("arquivo local") };
    assert!(path.to_string_lossy().replace('\\', "/").ends_with("C:/repo/src/main.ts"));
    assert_eq!((line, column), (Some(42), Some(7)));
    let Some(LinkTarget::Editor { path, line, column }) = resolve_link_target("vscode://file/C:/repo/a.ts:24:9", "C:/repo") else { panic!("link do editor") };
    assert!(path.to_string_lossy().replace('\\', "/").ends_with("C:/repo/a.ts"));
    assert_eq!((line, column), (Some(24), Some(9)));
    let Some(LinkTarget::Editor { path, line, .. }) = resolve_link_target("file:///D:/repo/a%20b.ts#L69", "C:/repo") else { panic!("URI local") };
    assert!(path.to_string_lossy().replace('\\', "/").ends_with("D:/repo/a b.ts"));
    assert_eq!(line, Some(69));
    let Some(LinkTarget::Editor { line, .. }) = resolve_link_target("file://localhost/C:/repo/a.ts#L3C8", "C:/repo") else { panic!("URI localhost") };
    assert_eq!((line, resolve_link_target("file://localhost/C:/repo/a.ts#L3C8", "C:/repo").and_then(|target| match target { LinkTarget::Editor { column, .. } => column, _ => None })), (Some(3), Some(8)));
}

#[test]
fn destinos_de_link_rejeitam_esquemas_rotas_e_remotos_nao_confiaveis() {
    for unsafe_href in ["javascript:alert(1)", "data:text/html,x", "ftp://example.test/a", "cursor://prompt/open", "vscode://file/user@host/path", "/chat/settings#L3", "example.com/index.html"] {
        assert_eq!(resolve_link_target(unsafe_href, "C:/repo"), None, "{unsafe_href}");
    }
    assert_eq!(resolve_link_target("file://attacker/share/a.ts", "\\\\server\\share\\repo"), None);
    assert!(matches!(resolve_link_target("file://server/share/a.ts", "\\\\server\\share\\repo"), Some(LinkTarget::Editor { .. })));
}
