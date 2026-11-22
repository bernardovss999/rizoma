//! Encaixe v0.1.6: a cabeça em rede marca a página dos bots (mapa) e a conversa entre bots vazia.

use super::*;

#[test]
fn encaixe_rede_busca_de_bots() {
    super::tests::conferir(Placa::Rede, Pasta::Interface, "rede.png", 1.0, "busca de bots / conectividade", include_str!("../../src/desktop/grafo_view.rs"), "Placa::Rede");
}

#[test]
fn encaixe_rede_tambem_na_conversa_entre_bots_vazia() {
    assert!(include_str!("../../src/desktop/mapa.rs").contains("gravuras::vazio(ui, gravuras::Placa::Rede"));
}
