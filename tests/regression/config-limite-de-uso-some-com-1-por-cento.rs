//! Bug: a barra de limite não tinha mínimo visível (1 % usado sumia) e não avisava perto do teto.

use super::*;

#[test]
fn barra_de_limite_tem_minimo_visivel_e_cores_de_aviso() {
    assert_eq!(preenchimento_do_limite(0.0, 300.0), 0.0);
    assert_eq!(preenchimento_do_limite(1.0, 300.0), 6.0, "1 % ainda aparece");
    assert_eq!(preenchimento_do_limite(50.0, 300.0), 150.0);
    assert_eq!(preenchimento_do_limite(250.0, 300.0), 300.0, "acima de 100 % trava na barra inteira");
    assert_eq!(cor_do_limite(79.0), TEAL);
    assert_eq!(cor_do_limite(80.0), AMBER);
    assert_eq!(cor_do_limite(90.0), CORAL);
}
