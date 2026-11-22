// Guia de revisão: trechos presos às linhas alteradas, fundidos e limitados; arquivos fora entram num passo final.
use crate::contratos::guia_revisao::*;

const PATCH: &str = "diff --git a/src/a.ts b/src/a.ts\nindex 1111111..2222222 100644\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -9,0 +10,5 @@ export const x = 1;\n+added\n@@ -30 +34,0 @@ function y() {\n-removed\n@@ -35,0 +40,20 @@\n+added\ndiff --git a/src/gone.ts b/src/gone.ts\ndeleted file mode 100644\n--- a/src/gone.ts\n+++ /dev/null\n@@ -1,20 +0,0 @@\n-removed\ndiff --git a/docs/readme.md b/docs/readme.md\n--- a/docs/readme.md\n+++ b/docs/readme.md\n@@ -2,0 +3 @@\n+added\n";

fn change() -> ReviewGuideChange {
    parse_review_guide_change("src/a.ts\0src/gone.ts\0docs/readme.md\0", PATCH)
}

fn stop(excerpts: Vec<Excerpt>, files: Vec<GuideFile>, notes: Vec<Note>) -> Stop {
    Stop { title: "Stop".into(), summary: String::new(), attention: None, excerpts, files, notes, questions: vec![] }
}

fn ex(path: &str, start: u32, end: u32, side: Side) -> Excerpt {
    Excerpt { path: path.into(), side, start, end, caption: String::new() }
}

fn f(path: &str) -> GuideFile {
    GuideFile { path: path.into(), note: None }
}

fn r(start: u32, end: u32) -> LineRange {
    LineRange { start, end }
}

#[test]
fn linha_que_parece_cabecalho_e_linha_de_codigo() {
    let tricky = "diff --git a/notes.md b/notes.md\n--- a/notes.md\n+++ b/notes.md\n@@ -3,1 +3,2 @@\n--- a/old-heading\n+++ b/other.ts\n+tail\n@@ -9,0 +10,1 @@\n+later\n";
    let p = parse_review_guide_change("notes.md\0", tricky);
    assert_eq!(p.order, vec!["notes.md"]);
    assert_eq!(p.hunks["notes.md"], FileHunks { new: vec![r(3, 4), r(10, 10)], old: vec![r(3, 3)] });
}

#[test]
fn arquivo_apagado_usa_o_caminho_antigo() {
    let c = change();
    assert_eq!(c.files, vec!["src/a.ts", "src/gone.ts", "docs/readme.md"]);
    assert_eq!(c.hunks["src/a.ts"], FileHunks { new: vec![r(10, 14), r(40, 59)], old: vec![r(30, 30)] });
    assert_eq!(c.hunks["src/gone.ts"], FileHunks { new: vec![], old: vec![r(1, 20)] });
    assert_eq!(c.hunks["docs/readme.md"], FileHunks { new: vec![r(3, 3)], old: vec![] });
}

#[test]
fn nomes_com_aspas_ou_tabulacao() {
    let unusual = "diff --git a/with space.txt b/with space.txt\n--- a/with space.txt\t\n+++ b/with space.txt\t\n@@ -1,0 +2 @@\ndiff --git \"a/tab\\tname.txt\" \"b/tab\\tname.txt\"\n--- \"a/tab\\tname.txt\"\n+++ \"b/tab\\tname.txt\"\n@@ -1,0 +2 @@\ndiff --git \"a/back\\\\slash.txt\" \"b/back\\\\slash.txt\"\n--- \"a/back\\\\slash.txt\"\n+++ \"b/back\\\\slash.txt\"\n@@ -1,0 +2 @@\ndiff --git \"a/gone\\tfile.txt\" \"b/gone\\tfile.txt\"\n--- \"a/gone\\tfile.txt\"\n+++ /dev/null\n@@ -1 +0,0 @@\n";
    let names = ["with space.txt", "tab\tname.txt", "back\\slash.txt", "gone\tfile.txt"];
    let p = parse_review_guide_change(&names.join("\0"), unusual);
    assert_eq!(p.order, names);
    assert_eq!(p.hunks["gone\tfile.txt"], FileHunks { new: vec![], old: vec![r(1, 1)] });
    let exs = names[..3].iter().map(|n| ex(n, 1, 5, Side::New)).collect();
    let out = normalize_review_guide(vec![stop(exs, vec![], vec![])], &p);
    let want: Vec<Excerpt> = names[..3].iter().map(|n| ex(n, 2, 2, Side::New)).collect();
    assert_eq!(out[0].excerpts, want);
}

#[test]
fn caminho_do_git_vai_e_volta() {
    assert_eq!(quote_git_patch_path("a/tab\tname"), "\"a/tab\\tname\"");
    assert_eq!(quote_git_patch_path("a/plain.txt"), "a/plain.txt");
    assert_eq!(unquote_git_patch_path("\"a/caf\\303\\251.txt\""), "a/café.txt");
    assert_eq!(unquote_git_patch_path(&quote_git_patch_path("x\u{1}y\"z")), "x\u{1}y\"z");
}

#[test]
fn trechos_prendem_funde_e_limitam() {
    let c = change();
    let mut second = ex("src/a.ts", 20, 25, Side::New);
    second.caption = String::new();
    let s = stop(
        vec![
            ex("src/a.ts", 5, 12, Side::New),
            ex("src/a.ts", 13, 14, Side::New),
            ex("src/a.ts", 38, 80, Side::New),
            second,
            ex("src/gone.ts", 2, 8, Side::Old),
        ],
        vec![GuideFile { path: "docs/readme.md".into(), note: Some(String::new()) }],
        vec![],
    );
    let out = normalize_review_guide(vec![s], &c);
    assert_eq!(
        out[0].excerpts,
        vec![ex("src/a.ts", 10, 14, Side::New), ex("src/a.ts", 40, 59, Side::New), ex("src/gone.ts", 2, 8, Side::Old)]
    );
    assert_eq!(out[0].files, vec![f("docs/readme.md")]);
    assert_eq!(out.len(), 1);
}

#[test]
fn trecho_ponte_junta_os_dois() {
    let c = change();
    let mut mid = ex("src/a.ts", 50, 51, Side::New);
    mid.caption = "Second".into();
    let out = normalize_review_guide(
        vec![stop(vec![ex("src/a.ts", 40, 41, Side::New), mid, ex("src/a.ts", 41, 50, Side::New)], vec![], vec![])],
        &c,
    );
    let mut want = ex("src/a.ts", 40, 51, Side::New);
    want.caption = "Second".into();
    assert_eq!(out[0].excerpts, vec![want]);

    let wide = parse_review_guide_change(
        "src/a.ts\0",
        "diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -0,0 +1,60 @@\n+added",
    );
    let mut late = ex("src/a.ts", 30, 45, Side::New);
    late.caption = "Second".into();
    let note = Note { path: "src/a.ts".into(), line: 40, title: "Tail".into(), body: "Keep this note.".into() };
    let out = normalize_review_guide(
        vec![stop(vec![ex("src/a.ts", 1, 25, Side::New), late, ex("src/a.ts", 24, 32, Side::New)], vec![], vec![note])],
        &wide,
    );
    let mut want = ex("src/a.ts", 1, 25, Side::New);
    want.caption = "Second".into();
    assert_eq!(out[0].excerpts, vec![want]);
    assert!(out[0].notes.is_empty());
}

#[test]
fn nota_fora_dos_trechos_cai() {
    let n = |path: &str, line: u32, title: &str| Note { path: path.into(), line, title: title.into(), body: String::new() };
    let out = normalize_review_guide(
        vec![stop(
            vec![ex("src/a.ts", 5, 12, Side::New)],
            vec![],
            vec![n("src/a.ts", 11, "Inside"), n("src/a.ts", 6, "Clamped away"), n("src/other.ts", 11, "Other file")],
        )],
        &change(),
    );
    let titles: Vec<&str> = out[0].notes.iter().map(|x| x.title.as_str()).collect();
    assert_eq!(titles, vec!["Inside"]);
}

#[test]
fn arquivo_fora_da_mudanca_sai() {
    let out = normalize_review_guide(
        vec![stop(
            vec![ex("src/unchanged.ts", 1, 5, Side::New)],
            vec![GuideFile { path: "src/a.ts".into(), note: Some("edited".into()) }, f("src/unchanged.ts")],
            vec![],
        )],
        &change(),
    );
    assert!(out[0].excerpts.is_empty());
    assert_eq!(out[0].files, vec![GuideFile { path: "src/a.ts".into(), note: Some("edited".into()) }]);
}

#[test]
fn arquivos_esquecidos_vao_para_o_passo_final() {
    let out = normalize_review_guide(vec![stop(vec![ex("src/a.ts", 10, 12, Side::New)], vec![], vec![])], &change());
    let last = out.last().unwrap();
    assert_eq!(last.title, "Other files");
    assert_eq!(last.files, vec![f("src/gone.ts"), f("docs/readme.md")]);
}

#[test]
fn arquivo_sem_trecho_aparece_uma_vez() {
    let mut shape = stop(vec![ex("src/a.ts", 10, 14, Side::New)], vec![f("docs/readme.md")], vec![]);
    shape.title = "Shape".into();
    let mut imp = stop(
        vec![ex("src/a.ts", 40, 50, Side::New)],
        vec![f("src/a.ts"), f("docs/readme.md"), f("src/gone.ts")],
        vec![],
    );
    imp.title = "Implementation".into();
    let out = normalize_review_guide(vec![shape, imp], &change());
    let got: Vec<(String, Vec<u32>, Vec<GuideFile>)> = out
        .iter()
        .map(|s| (s.title.clone(), s.excerpts.iter().map(|e| e.start).collect(), s.files.clone()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("Shape".to_string(), vec![10], vec![f("docs/readme.md")]),
            ("Implementation".to_string(), vec![40], vec![f("src/gone.ts")]),
        ]
    );
}
