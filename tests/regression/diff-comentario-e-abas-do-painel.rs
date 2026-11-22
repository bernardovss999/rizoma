// Recurso novo: comentário de revisão vira prompt com a cerca de código; painel direito tem as 6 abas do T3.
use super::*;

#[test]
fn comentario_de_revisao_leva_arquivo_trecho_e_texto() {
    let c = build_file_review_comment("1", "src/a.rs", 2, 3, " revise ", "l1\nl2\nl3\nl4");
    let p = review_comment_prompt(&c);
    assert!(p.contains("src/a.rs") && p.contains("revise") && p.contains("l2\nl3"));
    assert!(!p.contains("l4"));
}
