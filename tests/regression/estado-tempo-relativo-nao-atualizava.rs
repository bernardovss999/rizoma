//! `relative_refresh_ms` existia e ninguém pedia a próxima repintura: "5min" ficava parado.
use super::menor_repintura;

#[test]
fn a_proxima_repintura_e_o_menor_prazo_e_a_barra_lateral_a_usa() {
    let agora = 10_000_000u64;
    assert_eq!(menor_repintura(agora, &[0, agora + 10]), None, "carimbo no futuro ou vazio não agenda");
    let cedo = agora - 10_000;
    let tarde = agora - 90 * 60_000;
    let menor = menor_repintura(agora, &[tarde, cedo]).unwrap();
    assert!(menor <= 50_000, "o rótulo de menos de uma hora muda em até um minuto, {menor}");
    let fonte = include_str!("../../src/desktop/barra_lateral.rs");
    assert!(fonte.contains("menor_repintura"), "a idade da thread na barra lateral tem de agendar a repintura");
}
