//! Encaixe v0.1.6: as mãos que se multiplicam marcam a página de rotinas e os workflows vazios.

use super::*;

#[test]
fn encaixe_maos_orquestracao() {
    super::tests::conferir(Placa::Maos, Pasta::Interface, "maos.png", 1.5, "orquestração", include_str!("../../src/desktop/paineis/automacoes_pagina.rs"), "Placa::Maos");
}
