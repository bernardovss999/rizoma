//! Regressão do compositor (clone do T3): os seletores do rodapé levavam uma seta de 22 px a mais; o gatilho do
//! `ProviderModelPicker` do T3 é só ícone de 16 px (px-2, gap-1.5) e nome.

use super::*;

#[test]
fn regressao_compositor_seletor_mede_px2_icone_gap_e_nome() {
    // 8 de folga + faixa do ícone (18) + 6 de intervalo + o nome + 8 de folga; antes eram 132 com a seta.
    assert_eq!(seletor_largura(80.0, false), 8.0 + 18.0 + 6.0 + 80.0 + 8.0);
    // Só ícone continua um alvo de clique confortável e bem menor que o seletor com nome.
    assert!(seletor_largura(80.0, true) >= 44.0);
    assert!(seletor_largura(80.0, true) < seletor_largura(80.0, false) - 60.0);
}
