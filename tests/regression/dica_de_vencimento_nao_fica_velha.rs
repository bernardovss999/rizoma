// A dica de vencimento não sobrevive a uma escrita nem passa de 10 minutos.
use crate::contratos::dica_vencimento::DueHint;

#[test]
fn dica_ociosa_so_enquanto_e_nova_e_da_mesma_versao() {
    let mut dica = DueHint::new();
    assert!(!dica.is_idle(1_000));
    let lida = dica.version();
    dica.record(lida, 5_000, 1_000);
    assert!(dica.is_idle(1_000));
    assert!(dica.is_idle(4_999));
    assert!(!dica.is_idle(5_000));

    let mut velha = DueHint::new();
    velha.record(0, 20 * 60 * 1_000, 0);
    assert!(!velha.is_idle(10 * 60 * 1_000));
    assert!(velha.is_idle(10 * 60 * 1_000 - 1));

    let mut escrita = DueHint::new();
    let antes = escrita.version();
    escrita.invalidate();
    escrita.record(antes, 9_000, 1_000);
    assert_eq!(escrita.version(), 1);
    assert!(!escrita.is_idle(1_000));
    escrita.record(escrita.version(), 9_000, 1_000);
    assert!(escrita.is_idle(1_000));
    escrita.invalidate();
    assert!(!escrita.is_idle(1_000));
}
