// O rodapé da lista cresce com o compositor e para no teto.
use super::espaco_rodape;

#[test]
fn rodape_acompanha_o_compositor_ate_o_teto() {
    assert_eq!(espaco_rodape(0.0), 12.0);
    assert_eq!(espaco_rodape(88.0), 12.0);
    assert!((espaco_rodape(100.0) - 24.0).abs() < 0.1);
    assert_eq!(espaco_rodape(5_000.0), 132.0);
}
