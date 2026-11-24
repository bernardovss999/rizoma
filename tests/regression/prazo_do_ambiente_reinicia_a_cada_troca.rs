// Contrato dos prazos: troca de ambiente reinicia a espera e prazo nulo nunca passa.
use crate::contratos::prazo::*;

#[test]
fn prazo_nulo_nunca_passa_e_o_exato_passa() {
    assert!(!deadline_passed(None, i64::MAX));
    assert!(!deadline_passed(Some(100), 99));
    assert!(deadline_passed(Some(100), 100));
}

#[test]
fn temporizador_respeita_o_teto_de_32_bits() {
    assert_eq!(timer_delay(10_000_000_000, 0), MAX_TIMEOUT_MS);
    assert_eq!(timer_delay(5, 10), 0);
}

#[test]
fn tique_cai_na_fronteira_do_relogio() {
    assert_eq!(tick_delay(1000, 1250), 750);
    assert_eq!(tick_delay(1000, 2000), 1000);
    assert_eq!(second_tick(5999), 5000);
}

