//! Encaixe v0.1.6 (capítulo V, as mãos): a página de rotinas sem bot com rotina mostrava só uma linha cinza.

use super::*;

#[test]
fn encaixe_maos_bot_sem_rotina() {
    super::tests::conferir(Placa::Maos, Pasta::Interface, "maos.png", 1.5, "orquestração", include_str!("../../src/desktop/agentico/automacao.rs"), "gravuras::vazio(ui, crate::desktop::gravuras::Placa::Maos, RichText::new(\"Nenhum bot com rotina.\")");
}
