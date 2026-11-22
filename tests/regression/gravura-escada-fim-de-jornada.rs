//! Encaixe v0.1.6: a figura subindo ao sol fecha a jornada: diff limpo e nada para commit.

use super::*;

#[test]
fn encaixe_escada_fim_de_jornada() {
    super::tests::conferir(Placa::Escada, Pasta::Interface, "escada.png", 0.6667, "fechamento de jornada", include_str!("../../src/desktop/t3/painel_diff.rs"), "Placa::Escada");
}

#[test]
fn encaixe_escada_tambem_quando_nao_ha_nada_para_commit() {
    assert!(include_str!("../../src/desktop/extras/painel_git.rs").contains("gravuras::vazio(ui, gravuras::Placa::Escada"));
}
