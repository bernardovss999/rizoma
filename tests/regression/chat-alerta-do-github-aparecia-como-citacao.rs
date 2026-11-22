// Bug: `> [!NOTE]` aparecia como citação com a marca literal; o T3 mostra um alerta com título.
use crate::t3::markdown::{parse, Block};
use crate::t3::markdown_blocos::{alerta, Alerta};

#[test]
fn marca_vira_alerta_e_some_do_corpo() {
    let Block::Quote(inner) = parse("> [!IMPORTANT]\n> Leia isto.").remove(0) else { panic!("citação") };
    let (tipo, corpo) = alerta(&inner).expect("alerta");
    assert_eq!(tipo, Alerta::Importante);
    assert!(!format!("{corpo:?}").contains("[!"));
}
