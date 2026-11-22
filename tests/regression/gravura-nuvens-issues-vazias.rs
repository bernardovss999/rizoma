//! Encaixe v0.1.6 (nuvens, a ociosidade): a lista de issues vazia do projeto mostrava só uma linha cinza.

use super::*;

#[test]
fn encaixe_nuvens_issues_vazias() {
    super::tests::conferir(Placa::Nuvens, Pasta::Interface, "nuvens-gravura.png", 3.0, "ociosidade e estados vazios", include_str!("../../src/desktop/oficina/github.rs"), "gravuras::vazio(ui, crate::desktop::gravuras::Placa::Nuvens, RichText::new(\"Nenhuma issue aberta.\")");
}

#[test]
fn estado_vazio_com_nuvens_nao_deforma() {
    let ctx = egui::Context::default();
    let Visual::Imagem { textura, .. } = super::tests::esperar(&ctx, Placa::Nuvens) else { panic!("as nuvens estão em assets/interface") };
    let placas = super::tests::imagens_pintadas(&ctx, 900.0, textura, |ui| {
        vazio(ui, Placa::Nuvens, RichText::new("Nenhuma issue aberta."));
    });
    assert_eq!(placas.len(), 1);
    assert!((placas[0].aspect_ratio() - Placa::Nuvens.proporcao()).abs() < 0.05, "a placa larga cabe no quadrado sem deformar");
}
