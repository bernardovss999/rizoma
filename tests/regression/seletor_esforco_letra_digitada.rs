// T3 #40798: no seletor de esforço, uma letra digitada leva à linha cujo rótulo começa com ela.
use crate::contratos::typeahead_esforco::proxima_linha_esforco as p;

const R: [&str; 4] = ["Low", "Medium", "High", "Extra high"];

#[test]
fn letra_procura_a_partir_da_linha_seguinte_e_da_a_volta() {
    assert_eq!(p(&R, Some(0), "h", false, false), Some(2));
    assert_eq!(p(&R, Some(2), "H", false, false), Some(2));
    assert_eq!(p(&R, Some(3), "m", false, false), Some(1));
    assert_eq!(p(&R, Some(0), "e", false, false), Some(3));
    assert_eq!(p(&R, Some(0), "z", false, false), None);
}

#[test]
fn modificador_composicao_e_espaco_nao_movem() {
    assert_eq!(p(&R, Some(0), "h", true, false), None);
    assert_eq!(p(&R, Some(0), "h", false, true), None);
    assert_eq!(p(&R, Some(0), " ", false, false), None);
    assert_eq!(p(&R, Some(0), "Enter", false, false), None);
}

#[test]
fn setas_continuam_presas_nas_pontas() {
    assert_eq!(p(&R, Some(3), "ArrowDown", false, false), Some(3));
    assert_eq!(p(&R, Some(0), "ArrowUp", false, false), Some(0));
    assert_eq!(p(&R, Some(1), "ArrowDown", false, false), Some(2));
}
