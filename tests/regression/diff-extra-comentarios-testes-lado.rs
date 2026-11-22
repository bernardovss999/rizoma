// Regressão: classificação de arquivos de teste, cercas de comentário de revisão e pareamento lado a lado (portado do T3).
use super::*;

#[test]
fn classifica_como_o_t3() {
    assert_eq!(classify_changed_file("src/app.test.ts"), Tipo::Tests);
    assert_eq!(classify_changed_file("pkg/foo_test.go"), Tipo::Tests);
    assert_eq!(classify_changed_file("tests/a.rs"), Tipo::Tests);
    assert_eq!(classify_changed_file("test_x.py"), Tipo::Tests);
    assert_eq!(classify_changed_file("src/FooTest.java"), Tipo::Tests);
    assert_eq!(classify_changed_file("src/Latest.java"), Tipo::Code);
    assert_eq!(classify_changed_file("a/__snapshots__/x.snap"), Tipo::Mocks);
    assert_eq!(classify_changed_file("src/user.mock.ts"), Tipo::Mocks);
    assert_eq!(classify_changed_file("fixtures_data.json"), Tipo::Mocks);
    assert_eq!(classify_changed_file("Cargo.lock"), Tipo::Generated);
    assert_eq!(classify_changed_file("dist/app.min.js"), Tipo::Generated);
    assert_eq!(classify_changed_file("README.md"), Tipo::Docs);
    assert_eq!(classify_changed_file("requirements.txt"), Tipo::Code);
    assert_eq!(classify_changed_file("robots.txt"), Tipo::Code);
    assert_eq!(classify_changed_file("src\\main.rs"), Tipo::Code);
}

#[test]
fn ocultar_testes_mantem_o_selecionado() {
    assert!(visible_with_hide_tests(false, "a.test.ts", None));
    assert!(!visible_with_hide_tests(true, "a.test.ts", None));
    assert!(visible_with_hide_tests(true, "a.test.ts", Some("a.test.ts")));
    assert!(visible_with_hide_tests(true, "a.ts", None));
}

#[test]
fn cerca_cresce_com_crases_do_conteudo() {
    assert_eq!(format_review_comment_fence("rs", "x  \n"), "```rs\nx\n```");
    assert_eq!(format_review_comment_fence("md", "a ```b``` c"), "````md\na ```b``` c\n````");
}

#[test]
fn linguagem_da_cerca() {
    assert_eq!(infer_fence_language("src/a.TS"), "ts");
    assert_eq!(infer_fence_language(".gitignore"), "gitignore");
    assert_eq!(infer_fence_language("Makefile"), "text");
    assert_eq!(infer_fence_language("a\\b\\c.rs"), "rs");
}

#[test]
fn comentario_de_arquivo_limita_intervalo() {
    let c = build_file_review_comment("1", "a.rs", 3, 2, "  oi  ", "l1\nl2\nl3\nl4");
    assert_eq!((c.start_index, c.end_index), (1, 2));
    assert_eq!(c.range_label, "L2 a L3");
    assert_eq!(c.diff, "l2\nl3");
    assert_eq!(c.text, "oi");
    let u = build_file_review_comment("2", "a.rs", 0, 0, "x", "l1");
    assert_eq!(u.range_label, "L1");
    assert!(review_comment_prompt(&u).contains("```rs\nl1\n```"));
}

#[test]
fn caminho_do_diff_no_workspace() {
    assert_eq!(resolve_diff_path_for_workspace("C:/p/", "b/src/a.rs"), "C:/p/src/a.rs");
    assert_eq!(resolve_diff_path_for_workspace("/p", "src\\a.rs"), "/p/src/a.rs");
    assert_eq!(resolve_diff_path_for_workspace("/p", "/x/a.rs"), "/x/a.rs");
}

#[test]
fn pareia_remocoes_e_adicoes() {
    let l = |t, a, n, s: &str| (t, a, n, s.to_string());
    let v = pair_split(&[
        l(Lado::Ctx, Some(1), Some(1), "c"),
        l(Lado::Del, Some(2), None, "a"),
        l(Lado::Del, Some(3), None, "b"),
        l(Lado::Add, None, Some(2), "A"),
        l(Lado::Ctx, Some(4), Some(3), "d"),
        l(Lado::Add, None, Some(4), "Z"),
    ]);
    assert_eq!(v.len(), 5);
    assert_eq!(v[1].esq.as_ref().unwrap().texto, "a");
    assert_eq!(v[1].dir.as_ref().unwrap().texto, "A");
    assert!(v[2].dir.is_none());
    assert!(v[4].esq.is_none() && v[4].dir.is_some());
}
