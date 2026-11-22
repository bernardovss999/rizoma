// A prévia de CSV corta em unidades UTF-16 e não parte um emoji no meio.
use crate::contratos::preview_delimitado::{
    csv_preview_delimiter, file_preview_delimiter, parse_delimited_preview, Delimiter, PreviewLimits,
};

#[test]
fn separador_aspas_e_emoji() {
    assert_eq!(file_preview_delimiter("a.csv", Some("binary/octet-stream")), Some(Delimiter::Comma));
    assert_eq!(file_preview_delimiter("a.tsv", Some("application/unknown")), Some(Delimiter::Tab));
    assert_eq!(file_preview_delimiter("a.csv", Some("text/html")), None);

    let preview = parse_delimited_preview(
        "\u{feff}name,notes,empty\r\n\"A, B\",\"say \"\"hi\"\"\nagain\",\r\n",
        Delimiter::Comma,
        PreviewLimits::default(),
    );
    assert_eq!(
        preview.rows,
        vec![vec!["name".to_owned(), "notes".to_owned(), "empty".to_owned()], vec!["A, B".to_owned(), "say \"hi\"\nagain".to_owned(), String::new()]]
    );
    assert!(!preview.truncated);
    assert_eq!(parse_delimited_preview("a;b\r\n1;2,5", Delimiter::Comma, PreviewLimits::default()).rows, vec![vec!["a", "b"], vec!["1", "2,5"]]);
    assert_eq!(csv_preview_delimiter("a,b;c"), Delimiter::Comma);

    let prefix = "x".repeat(1999);
    let value = format!("{prefix}😀tail");
    let input = format!("{value},next\nlast");
    let cut = parse_delimited_preview(&input, Delimiter::Comma, PreviewLimits::default());
    assert_eq!(cut.rows, vec![vec![prefix.clone(), "next".to_owned()], vec!["last".to_owned()]]);
    assert!(cut.truncated);

    let fitted = format!("{}😀", "x".repeat(1998));
    let kept = parse_delimited_preview(&fitted, Delimiter::Comma, PreviewLimits::default());
    assert_eq!(kept.rows, vec![vec![fitted]]);
    assert!(!kept.truncated);
    assert!(parse_delimited_preview("a,\"unfinished", Delimiter::Comma, PreviewLimits::default()).truncated);
    assert!(parse_delimited_preview("", Delimiter::Comma, PreviewLimits::default()).rows.is_empty());
}
