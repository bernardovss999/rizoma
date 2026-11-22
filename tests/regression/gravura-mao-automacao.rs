//! Encaixe v0.1.6: a mão da abertura aparece nas automações do Rizoma vazias.

use super::*;

#[test]
fn encaixe_mao_automacao() {
    super::tests::conferir(Placa::Mao, Pasta::Entrada, "mao.png", 2.0, "automação", include_str!("../../src/desktop/agenda_view.rs"), "Placa::Mao");
}
