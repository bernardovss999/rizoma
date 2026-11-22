// Bug: notas de rodapé `[^1]` apareciam como texto literal em vez de número e lista de notas.
use crate::t3::markdown::{parse, Block};

#[test]
fn nota_de_rodape_vira_numero_e_lista() {
    let blocos = parse("Fato[^f].\n\n[^f]: Fonte do fato");
    assert!(blocos.iter().any(|b| matches!(b, Block::List { .. } | Block::Rule)));
    assert!(!format!("{blocos:?}").contains("[^"));
}
