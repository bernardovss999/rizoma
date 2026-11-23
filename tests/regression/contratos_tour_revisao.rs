// Tour do guia de revisão: linhas numeradas dos dois lados, recorte com as linhas substituídas, patch de volta e conteúdo antigo para expandir (porte do reviewGuideTour.test.ts).
use crate::contratos::guia_revisao::{Excerpt, GuideFile, Note, Side, Stop};
use crate::contratos::tour_revisao::*;

const PATCH: &str = "diff --git a/src/tray.ts b/src/tray.ts
--- a/src/tray.ts
+++ b/src/tray.ts
@@ -10,5 +10,6 @@ function tray()
 const a = 1;
-const size = pick();
+const size = \"xs\";
+const variant = \"tray\";
 const b = 2;
 const c = 3;
 const d = 4;
@@ -40,3 +41,2 @@ function footer()
 keep();
-dropped();
 tail();
";

fn parse(p: &str) -> FileDiff {
    parse_patch_file(p).expect("patch")
}

fn rows() -> Vec<DiffRow> {
    file_diff_rows(&parse(PATCH))
}

struct Caso {
    nome: &'static str,
    corpo: &'static str,
    old: &'static str,
    new: &'static str,
}

const CASOS: &[Caso] = &[
    Caso { nome: "adding the final newline", corpo: "@@ -1 +1 @@\n-same\n\\ No newline at end of file\n+same\n", old: "same", new: "same\n" },
    Caso { nome: "removing the final newline", corpo: "@@ -1 +1 @@\n-same\n+same\n\\ No newline at end of file\n", old: "same\n", new: "same" },
    Caso { nome: "neither side", corpo: "@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\n", old: "old", new: "new" },
    Caso { nome: "CRLF lines", corpo: "@@ -1 +1 @@\n-old\r\n+new\r\n", old: "old\r\n", new: "new\r\n" },
    Caso { nome: "CRLF to LF", corpo: "@@ -1 +1 @@\n-same\r\n+same\n", old: "same\r\n", new: "same\n" },
    Caso { nome: "context without final newline", corpo: "@@ -1,2 +1,2 @@\n-old\n+new\n tail\n\\ No newline at end of file\n", old: "old\ntail", new: "new\ntail" },
    Caso { nome: "CRLF context", corpo: "@@ -1,2 +1,2 @@\n-old\r\n+new\r\n tail\r\n", old: "old\r\ntail\r\n", new: "new\r\ntail\r\n" },
];

fn patch_de(corpo: &str) -> String {
    format!("diff --git a/src/tray.ts b/src/tray.ts\n--- a/src/tray.ts\n+++ b/src/tray.ts\n{corpo}")
}

#[test]
fn numera_os_dois_lados_por_contexto_remocao_e_adicao() {
    let got: Vec<(RowKind, Option<u32>, Option<u32>)> = rows().iter().map(|r| (r.kind, r.old_line, r.new_line)).collect();
    use RowKind::*;
    assert_eq!(
        got,
        vec![
            (Context, Some(10), Some(10)),
            (Deletion, Some(11), None),
            (Addition, None, Some(11)),
            (Addition, None, Some(12)),
            (Context, Some(12), Some(13)),
            (Context, Some(13), Some(14)),
            (Context, Some(14), Some(15)),
            (Context, Some(40), Some(41)),
            (Deletion, Some(41), None),
            (Context, Some(42), Some(42)),
        ]
    );
}

#[test]
fn recorte_que_comeca_numa_adicao_leva_as_linhas_substituidas() {
    let shown = excerpt_rows(&rows(), Side::New, 11, 12);
    assert_eq!(shown.iter().map(|r| r.kind).collect::<Vec<_>>(), vec![RowKind::Deletion, RowKind::Addition, RowKind::Addition]);
    let shown = excerpt_rows(&rows(), Side::Old, 41, 41);
    assert_eq!(shown.iter().map(|r| (r.kind, r.old_line)).collect::<Vec<_>>(), vec![(RowKind::Deletion, Some(41))]);
    assert!(excerpt_rows(&rows(), Side::New, 100, 120).is_empty());
}

#[test]
fn patch_do_recorte_le_de_volta_as_mesmas_linhas() {
    let mut casos: Vec<(String, u32, u32)> = vec![(PATCH.to_string(), 10, 13)];
    casos.extend(CASOS.iter().map(|c| (patch_de(c.corpo), 1, 2)));
    for (patch, start, end) in casos {
        let original = parse(&patch);
        let shown = excerpt_rows(&file_diff_rows(&original), Side::New, start, end);
        let slice = parse(&rows_to_patch("src/tray.ts", "src/tray.ts", &shown));
        assert_eq!(file_diff_rows(&slice), shown, "{patch}");
        let fim = |f: &FileDiff, filtro: &dyn Fn(usize) -> bool| f.hunks.iter().enumerate().filter(|(i, _)| filtro(*i)).map(|(_, h)| (h.no_eof_deletions, h.no_eof_additions)).collect::<Vec<_>>();
        assert_eq!(fim(&slice, &|_| true), fim(&original, &|i| shown.iter().any(|r| r.hunk == i)), "{patch}");
    }
}

#[test]
fn um_bloco_por_bloco_de_origem() {
    let shown = excerpt_rows(&rows(), Side::Old, 14, 42);
    let patch = rows_to_patch("src/tray.ts", "src/tray.ts", &shown);
    assert_eq!(patch.lines().filter(|l| l.starts_with("@@ ")).count(), 2);
    assert!(patch.contains("@@ -14,1 +15,1 @@"));
    assert!(patch.contains("@@ -40,3 +41,2 @@"));
    assert_eq!(rows_to_patch("a", "a", &[]), "");
}

fn arquivo_novo() -> (Vec<String>, String) {
    let mut f: Vec<String> = (1..=50).map(|i| format!("line {i}\n")).collect();
    f.splice(
        9..15,
        ["const a = 1;\n", "const size = \"xs\";\n", "const variant = \"tray\";\n", "const b = 2;\n", "const c = 3;\n", "const d = 4;\n"].iter().map(|s| s.to_string()),
    );
    f.splice(40..42, ["keep();\n".to_string(), "tail();\n".to_string()]);
    let s = f.concat();
    (f, s)
}

#[test]
fn conteudo_antigo_poe_de_volta_so_as_linhas_do_recorte() {
    let (f, novo) = arquivo_novo();
    let mut antigo: Vec<String> = f[..10].to_vec();
    antigo.push("const size = pick();\n".into());
    antigo.extend(f[12..].iter().cloned());
    let shown = excerpt_rows(&rows(), Side::New, 11, 12);
    assert_eq!(excerpt_expansion_old_contents(&novo, &shown), Some(antigo.concat()));
    for c in CASOS {
        let shown = excerpt_rows(&file_diff_rows(&parse(&patch_de(c.corpo))), Side::New, 1, 2);
        assert_eq!(excerpt_expansion_old_contents(c.new, &shown).as_deref(), Some(c.old), "{}", c.nome);
    }
    let p = patch_de("@@ -1 +1,3 @@\n-a\n\\ No newline at end of file\n+a\n+b\n+c\n");
    let shown = excerpt_rows(&file_diff_rows(&parse(&p)), Side::New, 1, 1);
    assert_eq!(excerpt_expansion_old_contents("a\nb\nc\n", &shown).as_deref(), Some("a\nb\nc\n"));
    let atravessa = excerpt_rows(&rows(), Side::Old, 14, 42);
    assert_eq!(excerpt_expansion_old_contents(&novo, &atravessa), None);
}

#[test]
fn passo_do_tour_arquivos_da_parada_e_notas_com_letra() {
    assert_eq!(step_tour_position(0, -1, 3), 0);
    assert_eq!(step_tour_position(1, 1, 3), 2);
    assert_eq!(step_tour_position(2, 1, 3), 2);
    let ex = |path: &str, start, end| Excerpt { path: path.into(), side: Side::New, start, end, caption: String::new() };
    let note = |path: &str, line, title: &str| Note { path: path.into(), line, title: title.into(), body: String::new() };
    let mut stop = Stop {
        title: "t".into(),
        summary: String::new(),
        attention: None,
        excerpts: vec![ex("a.ts", 1, 10), ex("b.ts", 5, 6)],
        files: vec![GuideFile { path: "a.ts".into(), note: None }, GuideFile { path: "c.ts".into(), note: None }],
        notes: vec![note("a.ts", 3, "um"), note("a.ts", 3, "dois"), note("b.ts", 9, "fora"), note("b.ts", 5, "tres")],
        questions: vec![],
    };
    assert_eq!(stop_file_paths(&stop), vec!["a.ts", "b.ts", "c.ts"]);
    assert_eq!(stop_subline(&stop), "3 files");
    let (letras, por_trecho) = letter_stop_notes(&stop);
    assert_eq!(letras.iter().map(|n| n.marker.as_str()).collect::<Vec<_>>(), vec!["A", "B", "C", "D"]);
    assert_eq!(por_trecho[0], vec![MarcadoresDaLinha { line: 3, markers: vec![("A".into(), "um".into()), ("B".into(), "dois".into())] }]);
    assert_eq!(por_trecho[1], vec![MarcadoresDaLinha { line: 5, markers: vec![("D".into(), "tres".into())] }]);
    stop.excerpts.clear();
    stop.files.truncate(1);
    assert_eq!(stop_subline(&stop), "1 file");
    stop.files.clear();
    assert_eq!(stop_subline(&stop), "Context, no code");
}
