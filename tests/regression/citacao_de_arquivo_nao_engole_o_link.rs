// Caminho com % # ? ganha ./ e o nome visível escapa o Markdown.
use crate::contratos::alerta_github::{apply_github_alerts, MdNode};
use crate::contratos::citacao_arquivo::{codex_file_citation_markdown, resolve_codex_file_citation};
use crate::contratos::lista_numerada::{keep_ordered_list_numbers, ListNode};
use crate::contratos::tarefa_markdown::{set_markdown_task_checked, task_list_marker_offset};

#[test]
fn atributos_do_codex() {
    let file = resolve_codex_file_citation(Some("/workspace/outputs/issue-2387-sparse-diagonal.xlsx"), None).unwrap();
    assert_eq!(file.href, "/workspace/outputs/issue-2387-sparse-diagonal.xlsx");
    assert_eq!(file.label, "issue-2387-sparse-diagonal.xlsx");
    let line = resolve_codex_file_citation(Some("src/main.ts"), Some("42")).unwrap();
    assert_eq!(line.href, "src/main.ts#L42");
    assert_eq!(line.line_range_start, Some(42));
    assert!(resolve_codex_file_citation(None, None).is_none());
    let bad = resolve_codex_file_citation(Some("src/main.ts"), Some("not-a-line")).unwrap();
    assert_eq!(bad.href, "src/main.ts");
    let odd = resolve_codex_file_citation(Some("reports/100% #1? draft.md"), Some("7")).unwrap();
    assert_eq!(odd.href, "./reports/100%25 %231%3F draft.md#L7");
    assert_eq!(odd.label, "100% #1? draft.md");
    let citation = resolve_codex_file_citation(Some("reports/*draft*_[copy]`<&.txt"), None).unwrap();
    assert_eq!(codex_file_citation_markdown(&citation), "[\\*draft\\*\\_\\[copy\\]\\`\\<\\&.txt](<./reports/*draft*_[copy]`%3C%26.txt>)");
}

#[test]
fn alerta_e_numero_escrito() {
    let mut tree = MdNode { kind: "blockquote".into(), value: None, alert: None, children: vec![MdNode { kind: "paragraph".into(), value: None, alert: None, children: vec![MdNode { kind: "text".into(), value: Some("[!WARNING]\nbody".into()), alert: None, children: Vec::new() }] }] };
    apply_github_alerts(&mut tree);
    assert_eq!(tree.alert.as_deref(), Some("warning"));
    assert_eq!(tree.children[0].children[0].value.as_deref(), Some("body"));
    let source = "3. three\n5. five\n";
    let mut list = ListNode { kind: "list", ordered: true, start: Some(3), offset: None, value: None, children: vec![
        ListNode { kind: "item", ordered: false, start: None, offset: Some(0), value: None, children: Vec::new() },
        ListNode { kind: "item", ordered: false, start: None, offset: Some(9), value: None, children: Vec::new() },
    ] };
    keep_ordered_list_numbers(&mut list, source);
    assert!(list.children[0].value.is_none());
    assert_eq!(list.children[1].value.as_deref(), Some("5"));
}

#[test]
fn checkbox_no_offset_errado_nao_muda() {
    let markdown = "- [ ] First\n- [x] Second\n";
    assert_eq!(set_markdown_task_checked(markdown, 2, true), "- [x] First\n- [x] Second\n");
    assert_eq!(set_markdown_task_checked(markdown, 14, false), "- [ ] First\n- [ ] Second\n");
    assert_eq!(set_markdown_task_checked(markdown, 0, true), markdown);
    assert_eq!(task_list_marker_offset(markdown, 0), Some(2));
}
