//! Encaixe v0.1.6: o busto da abertura marca o cabeçalho de Configurações.

use super::*;

#[test]
fn encaixe_busto_seguranca() {
    super::tests::conferir(Placa::Busto, Pasta::Entrada, "busto.png", 0.75, "segurança", include_str!("../../src/desktop/ajustes.rs"), "Placa::Busto");
}
