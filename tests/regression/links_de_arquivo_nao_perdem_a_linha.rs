// O link de arquivo guarda a linha, a coluna e o sufixo do pai; `file:` não vira unidade de disco.
use crate::contratos::links_arquivo::parse_file_url_href;
use crate::contratos::links_arquivo::resolve_path_link_target;
use crate::contratos::links_arquivo::split_file_path_position;
use crate::contratos::links_arquivo::FilePathPosition;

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

