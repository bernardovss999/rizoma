// Terminal dividido (Dividir/Unir): a aba nova aparece ao lado da ativa, que continua ativa, e fechar a dividida une de volta.
use crate::desktop::terminal_abas::Abas;

#[test]
fn dividir_abre_aba_ao_lado_e_unir_volta() {
    let mut abas = Abas::default();
    abas.add("/tmp");
    assert_eq!(abas.posicao_dividida(0), None);
    abas.alternar_divisao("/tmp");
    assert_eq!(abas.tabs.len(), 2);
    assert_eq!(abas.active, 0, "a ativa continua a primeira");
    assert_eq!(abas.posicao_dividida(0), Some(1));
    assert_eq!(abas.posicao_dividida(1), None, "a ativa nunca aparece dos dois lados");
    abas.alternar_divisao("/tmp");
    assert_eq!(abas.posicao_dividida(0), None);
    assert_eq!(abas.tabs.len(), 2, "unir não fecha a aba");
}

#[test]
fn fechar_a_aba_dividida_desfaz_a_divisao() {
    let mut abas = Abas::default();
    abas.add("/tmp");
    abas.alternar_divisao("/tmp");
    abas.close(1);
    assert_eq!(abas.split, None);
    assert_eq!(abas.posicao_dividida(0), None);
}
