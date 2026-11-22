// Bug: tabela sem copiar Markdown/CSV e cartão de arquivos alterados em lista plana (T3: árvore com pastas).
use crate::t3::{arquivos_alterados, diff::Stat};
use crate::t3::markdown::{parse, Block};
use crate::t3::markdown_blocos::{tabela_csv, tabela_markdown};

#[test]
fn tabela_copia_em_csv_com_aspas() {
    let Block::Table { header, rows, .. } = parse("| a | b |\n|---|---|\n| 1,5 | x |\n").remove(0) else { panic!("tabela") };
    assert_eq!(tabela_csv(&header, &rows), "a,b\n\"1,5\",x\n");
}

#[test]
fn tabela_copia_em_markdown_com_alinhamento() {
    let Block::Table { header, align, rows } = parse("| a |\n|--:|\n| 1 |\n").remove(0) else { panic!("tabela") };
    assert!(tabela_markdown(&header, &align, &rows).contains("---:"));
}

#[test]
fn arquivos_agrupam_por_pasta() {
    let linhas = arquivos_alterados::linhas(&[("src/a.rs".into(), Some(Stat { additions: 1, deletions: 0 })), ("src/b.rs".into(), None)]);
    assert!(linhas.iter().any(|l| l.is_dir && l.name == "src"));
}
