// A nota de corte fica no fim da linha e agrupa milhares no padrão en-US.
use crate::contratos::linhas_cortadas::{cut_line_note, cut_line_note_start, has_cut_lines};

#[test]
fn nota_de_corte_so_no_fim() {
    let note = cut_line_note(1_234_567);
    assert_eq!(note, " …[1,234,567 more characters]");
    let line = format!("diff{note}");
    assert_eq!(cut_line_note_start(&line), Some(line.len() - note.len() + 1));
    assert!(has_cut_lines(&format!("antes\n{line}\ndepois")));
    assert_eq!(cut_line_note_start("a more characters]"), None);
    assert!(!has_cut_lines("linha inteira"));
}
