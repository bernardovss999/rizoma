// O link de arquivo guarda a linha, a coluna e o sufixo do pai; `file:` não vira unidade de disco.
use crate::contratos::links_arquivo::{
    file_link_label, parent_suffixes, parent_suffixes_counted, parse_file_url_href, resolve_path_link_target, split_file_path_position, FilePathPosition,
};

#[test]
fn sufixo_do_pai_separa_o_mesmo_nome() {
    let cases: &[(&[&str], &[(&str, &str)])] = &[
        (&["", "/", "index.ts", "/repo/src/index.ts"], &[("/repo/src/index.ts", "repo/src")]),
        (&["/repo/a.ts", "/repo/b.ts", "/repo/a.ts"], &[]),
        (&["/repo/src/index.ts", "/repo/test/index.ts"], &[("/repo/src/index.ts", "repo/src"), ("/repo/test/index.ts", "repo/test")]),
        (&["/repo/a/src/index.ts", "/repo/b/src/index.ts"], &[("/repo/a/src/index.ts", "a/src"), ("/repo/b/src/index.ts", "b/src")]),
        (&["/a/pkg/src/index.ts", "/b/pkg/src/index.ts"], &[("/a/pkg/src/index.ts", "a/pkg/src"), ("/b/pkg/src/index.ts", "b/pkg/src")]),
        (&["src/index.ts", "/repo/src/index.ts"], &[("src/index.ts", "src"), ("/repo/src/index.ts", "repo/src")]),
        (&["/repo//src/index.ts", "/repo/src/index.ts"], &[("/repo//src/index.ts", "repo/src"), ("/repo/src/index.ts", "repo/src")]),
        (&[r"C:\repo\src\index.ts", "C:/repo/src/index.ts"], &[]),
        (&[r"C:\repo\src\index.ts", r"D:\repo\src\index.ts"], &[("C:/repo/src/index.ts", "C:/repo/src"), ("D:/repo/src/index.ts", "D:/repo/src")]),
        (&[r"\\one\share\src\index.ts", r"\\two\share\src\index.ts"], &[("//one/share/src/index.ts", "one/share/src"), ("//two/share/src/index.ts", "two/share/src")]),
    ];
    for (paths, expected) in cases {
        let got = parent_suffixes(paths);
        let expected: Vec<(String, String)> = expected.iter().map(|(path, suffix)| ((*path).to_owned(), (*suffix).to_owned())).collect();
        assert_eq!(got, expected, "{paths:?}");
    }
    let paths: Vec<String> = (0..128).map(|index| format!("/repo/packages/pkg-{index}/src/index.ts")).collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let (got, joins) = parent_suffixes_counted(&refs);
    assert_eq!(got.len(), 128);
    assert_eq!(got[0].1, "pkg-0/src");
    assert_eq!(got[127].1, "pkg-127/src");
    assert!(joins < paths.len() * 20, "junções {joins}");
}

fn pair(value: Option<(String, String)>) -> Option<(String, String)> {
    value
}

#[test]
fn url_de_arquivo_e_posicao() {
    assert_eq!(pair(parse_file_url_href("file:///D:/Programme/t3code/OpenInPicker.tsx#L69", None)), Some(("D:/Programme/t3code/OpenInPicker.tsx".into(), "#L69".into())));
    assert_eq!(pair(parse_file_url_href("file://server/share/workspace-image.svg", Some("box-node"))), Some((r"\\server\share\workspace-image.svg".into(), "".into())));
    assert_eq!(pair(parse_file_url_href("file://localhost/home/me/notes.md", None)), Some(("/home/me/notes.md".into(), "".into())));
    assert_eq!(pair(parse_file_url_href("file://box-node/var/tmp/report.txt", Some("Box-Node"))), Some(("/var/tmp/report.txt".into(), "".into())));
    assert_eq!(pair(parse_file_url_href("file://1234/var/tmp/report.txt", Some("1234"))), Some(("/var/tmp/report.txt".into(), "".into())));
    assert_eq!(pair(parse_file_url_href("file://böx/var/tmp/report.txt", Some("böx"))), Some(("/var/tmp/report.txt".into(), "".into())));
    assert_eq!(pair(parse_file_url_href("file://server/share/report.txt", Some("09"))), Some((r"\\server\share\report.txt".into(), "".into())));
    assert_eq!(pair(parse_file_url_href("file://a/share/report.txt", Some("a#b"))), Some((r"\\a\share\report.txt".into(), "".into())));
    assert_eq!(parse_file_url_href("file:///Users/julius/project/file%2520name.md", None).unwrap().0, "/Users/julius/project/file%2520name.md");
    assert_eq!(parse_file_url_href("file:///c%3A/Users/x/shot.png", None).unwrap().0, "/c%3A/Users/x/shot.png");
    for href in ["https://example.com/a.ts", "file://%", "/Users/julius/a.ts", "d:x"] {
        assert_eq!(parse_file_url_href(href, None), None, "{href}");
    }
    assert_eq!(
        split_file_path_position("src/main.ts:12:5", ""),
        FilePathPosition { path: "src/main.ts".into(), line: Some(12), column: Some(5), end_line: None }
    );
    assert_eq!(
        split_file_path_position("src/main.ts", "#L18C2"),
        FilePathPosition { path: "src/main.ts".into(), line: Some(18), column: Some(2), end_line: None }
    );
    assert_eq!(
        split_file_path_position("src/main.ts:3", "#L18C2"),
        FilePathPosition { path: "src/main.ts".into(), line: Some(3), column: None, end_line: None }
    );
    assert_eq!(
        split_file_path_position("src/main.ts:0", ""),
        FilePathPosition { path: "src/main.ts".into(), line: None, column: None, end_line: None }
    );
    assert_eq!(
        split_file_path_position("src/main.ts:42-64", ""),
        FilePathPosition { path: "src/main.ts".into(), line: Some(42), column: None, end_line: Some(64) }
    );
    assert_eq!(
        split_file_path_position("src/main.ts", "#L42-L64"),
        FilePathPosition { path: "src/main.ts".into(), line: Some(42), column: None, end_line: Some(64) }
    );
    assert_eq!(
        split_file_path_position("src/main.ts:42-42", ""),
        FilePathPosition { path: "src/main.ts".into(), line: Some(42), column: None, end_line: None }
    );
}

#[test]
fn resolve_contra_a_pasta_e_o_rotulo() {
    assert_eq!(resolve_path_link_target(r"src\index.ts:12:7", r"C:\Users\Jane Doe\project"), r"C:\Users\Jane Doe\project\src\index.ts:12:7");
    assert_eq!(resolve_path_link_target(r".\src\index.ts:12", r"\\server\share\project"), r"\\server\share\project\.\src\index.ts:12");
    assert_eq!(resolve_path_link_target("src/index.ts:12", "/home/jane/project"), "/home/jane/project/src/index.ts:12");
    assert_eq!(resolve_path_link_target("./reports/draft.md:2", "/home/jane/project"), "/home/jane/project/reports/draft.md:2");
    assert_eq!(resolve_path_link_target("C:/Users/julius/project/src/main.ts:12", r"C:\Users\julius\project"), "C:/Users/julius/project/src/main.ts:12");
    assert_eq!(resolve_path_link_target("~/notes.md:3", r"C:\users\alice\project"), r"C:\users\alice\notes.md:3");
    assert_eq!(resolve_path_link_target("~/notes.md:3", "C:/uSeRs/alice/project"), r"C:/uSeRs/alice\notes.md:3");
    for cwd in ["C:/work/project", "/Home/alice/project", "/users/alice/project"] {
        assert_eq!(resolve_path_link_target("~/notes.md:3", cwd), "~/notes.md:3");
    }
    assert_eq!(
        file_link_label(&FilePathPosition { path: "/repo/src/http.ts".into(), line: Some(42), column: Some(7), end_line: None }, &[]),
        "http.ts · L42:C7"
    );
    assert_eq!(
        file_link_label(&FilePathPosition { path: "/repo/src/http.ts".into(), line: Some(42), column: None, end_line: Some(64) }, &[]),
        "http.ts · L42–64"
    );
}
