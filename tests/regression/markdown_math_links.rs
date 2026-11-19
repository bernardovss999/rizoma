use crate::t3::markdown::{self, Block, Inline, LinkTarget};

#[test]
fn formulas_do_markdown_nao_comem_precos_codigo_ou_variaveis_de_shell() {
    let inlines = markdown::parse_inline("`$x$` \u{24}5,00 e \u{24}HOME,$PATH; $x^2$");
    assert_eq!(
        inlines,
        vec![
            Inline::Code("$x$".into()),
            Inline::Text(" $5,00 e $HOME,$PATH; ".into()),
            Inline::Math { tex: "x^2".into(), display: false },
        ]
    );
    assert_eq!(
        markdown::parse("$$\nx^2\n$$"),
        vec![Block::Math("x^2".into())]
    );
}

#[test]
fn links_de_resposta_abrem_no_destino_local_sem_aceitar_esquema_arbitrario() {
    let Some(LinkTarget::Editor { path, line, column }) = markdown::resolve_link_target("src/main.rs:42:7", "C:/projeto") else {
        panic!("deve reconhecer caminho local com posição");
    };
    assert!(path.to_string_lossy().replace('\\', "/").ends_with("C:/projeto/src/main.rs"));
    assert_eq!((line, column), (Some(42), Some(7)));
    assert_eq!(markdown::resolve_link_target("https://example.test", "C:/projeto"), Some(LinkTarget::Browser("https://example.test".into())));
    assert_eq!(markdown::resolve_link_target("javascript:alert(1)", "C:/projeto"), None);
}
