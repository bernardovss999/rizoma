//! Bug: a barra de limite não tinha mínimo visível (1 % usado sumia) e não avisava perto do teto.

use super::*;

#[test]
fn barra_de_limite_tem_minimo_visivel_e_cores_de_aviso() {
    assert_eq!(preenchimento_do_limite(0.0, 300.0), 0.0);
    assert_eq!(preenchimento_do_limite(1.0, 300.0), 6.0, "1 % ainda aparece");
    assert_eq!(preenchimento_do_limite(50.0, 300.0), 150.0);
    assert_eq!(preenchimento_do_limite(250.0, 300.0), 300.0, "acima de 100 % trava na barra inteira");
    // v0.1.6: as cores passaram de propósito do verde-água, âmbar e coral soltos para os papéis `sucesso`, `aviso` e
    // `perigo` de `tema.rs`, que trocam com o tema; os cortes (80 % e 90 %) continuam os mesmos.
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    for escuro in [false, true] {
        crate::tema::definir_escuro(escuro);
        let p = crate::tema::papeis(escuro);
        assert_eq!(cor_do_limite(79.0), p.sucesso);
        assert_eq!(cor_do_limite(80.0), p.aviso);
        assert_eq!(cor_do_limite(90.0), p.perigo);
        for usado in [79.0, 80.0, 90.0] {
            let razao = crate::tema::contraste(cor_do_limite(usado), p.superficie);
            assert!(razao >= 3.0, "barra de {usado} % some no cartão (escuro={escuro}): {razao:.2}");
        }
    }
    crate::tema::definir_escuro(false);
    assert_ne!(cor_do_limite(79.0), TEAL, "o verde-água solto saiu");
}
