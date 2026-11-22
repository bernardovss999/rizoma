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

#[test]
fn deslocamento_do_servidor_prefere_zero_dentro_da_janela() {
    assert_eq!(server_clock_offset(Some(150.0), 100, 200), Some(0));
    assert_eq!(server_clock_offset(Some(300.0), 100, 200), Some(100));
    assert_eq!(server_clock_offset(Some(50.0), 100, 200), Some(-50));
    assert_eq!(server_clock_offset(None, 100, 200), None);
    assert_eq!(server_clock_offset(Some(f64::NAN), 100, 200), None);
}

#[test]
fn espera_do_ambiente_reinicia_a_cada_troca() {
    let mut h = HeldFor::new(Some("a"), DISCONNECT_DELAY_MS, 0);
    assert!(!h.step(Some("a"), DISCONNECT_DELAY_MS, 19_999));
    assert!(h.step(Some("a"), DISCONNECT_DELAY_MS, 20_000));
    assert!(!h.step(None, DISCONNECT_DELAY_MS, 20_001));
    assert!(!h.step(Some("a"), DISCONNECT_DELAY_MS, 30_000));
    assert!(h.step(Some("a"), DISCONNECT_DELAY_MS, 50_000));
}
