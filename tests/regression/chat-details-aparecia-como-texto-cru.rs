// Bug: `<details><summary>` aparecia como texto literal em vez de bloco recolhível.
use crate::t3::markdown::{parse, Block};

#[test]
fn details_vira_bloco_recolhivel_com_resumo_e_corpo() {
    let blocos = parse("antes\n\n<details>\n<summary>Ver mais</summary>\n\ncorpo **forte**\n\n</details>\n\ndepois");
    assert_eq!(blocos.len(), 3);
    match &blocos[1] {
        Block::Details { summary, open, body } => {
            assert_eq!(summary, "Ver mais");
            assert!(!open);
            assert_eq!(body.len(), 1);
        }
        outro => panic!("esperava Details, veio {outro:?}"),
    }
}

#[test]
fn details_sem_fechar_no_streaming_pega_o_resto() {
    let blocos = parse("<details open>\n<summary>X</summary>\ntexto");
    assert!(matches!(&blocos[0], Block::Details { open: true, .. }));
}
