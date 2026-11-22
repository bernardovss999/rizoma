//! Encaixe v0.1.6: a figura com a esfera marca a página de Uso (contas).

use super::*;

#[test]
fn encaixe_portal_conta() {
    super::tests::conferir(Placa::Portal, Pasta::Interface, "portal.png", 0.9139, "conta", include_str!("../../src/desktop/paineis/uso_assinaturas.rs"), "Placa::Portal");
}
