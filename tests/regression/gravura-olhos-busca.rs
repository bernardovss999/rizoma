//! Encaixe v0.1.6: o olho na lupa aparece quando a busca da Memória não acha nada.

use super::*;

#[test]
fn encaixe_olhos_busca() {
    super::tests::conferir(Placa::Olhos, Pasta::Interface, "olhos.png", 1.0, "busca", include_str!("../../src/desktop/memoria/resultados.rs"), "Placa::Olhos");
}
