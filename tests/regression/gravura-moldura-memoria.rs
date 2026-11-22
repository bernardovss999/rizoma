//! Encaixe v0.1.6: a moldura da abertura marca o cabeçalho da Memória.

use super::*;

#[test]
fn encaixe_moldura_memoria() {
    super::tests::conferir(Placa::Moldura, Pasta::Entrada, "moldura.png", 1.3333, "memória", include_str!("../../src/desktop/memoria.rs"), "Placa::Moldura");
}
