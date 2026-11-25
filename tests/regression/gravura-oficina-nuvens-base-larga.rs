//! Encaixe v0.1.6: as nuvens em gravura assentam na base das páginas largas, e a oficina é a faixa do projeto.
//! Mudou de propósito com a história (`../HISTORIA.md`): antes a oficina também ia na base de toda página larga; agora
//! ela é a gravura do capítulo VIII (projetos) e a base fica só com as nuvens (ociosidade). O teste segue cobrindo os
//! dois arquivos, a proporção, o papel e o lugar de cada um.

use super::*;

#[test]
fn encaixe_oficina_faixa_do_projeto() {
    super::tests::conferir(Placa::Oficina, Pasta::Interface, "oficina-gravura.png", 2.5006, "oficina / projetos", include_str!("../../src/desktop/oficina.rs"), "gravuras::faixa(ui, crate::desktop::gravuras::Placa::Oficina)");
}

#[test]
fn encaixe_nuvens_base_larga() {
    super::tests::conferir(Placa::Nuvens, Pasta::Interface, "nuvens-gravura.png", 3.0, "ociosidade e estados vazios", include_str!("../../src/desktop/pagina.rs"), "unwrap_or(gravuras::Placa::Nuvens)");
    // v0.2.1 (mudança de propósito): as nuvens são a gravura do fim das páginas sem placa própria, no espaço livre.
    assert!(include_str!("../../src/desktop/gravuras.rs").contains("pintar(ui, Placa::Nuvens, nuvens, Lado::Base"));
}

// v0.2.0: `base_larga` recebe a placa da página. Sem placa, continua só com as nuvens, só em tela larga.
#[test]
fn encaixe_base_so_aparece_em_tela_larga_e_sem_a_oficina() {
    let ctx = egui::Context::default();
    let Visual::Imagem { textura, .. } = super::tests::esperar(&ctx, Placa::Nuvens) else { panic!("as nuvens estão em assets/interface") };
    let larga = super::tests::imagens_pintadas(&ctx, 1400.0, textura, |ui| base_larga(ui, None));
    assert_eq!(larga.len(), 1, "as nuvens na base da tela larga");
    assert!(larga[0].bottom() <= 800.5);
    let estreita = super::tests::imagens_pintadas(&ctx, 900.0, textura, |ui| base_larga(ui, None));
    assert!(estreita.is_empty(), "tela estreita fica sem a base");
    let Visual::Imagem { textura: oficina, .. } = super::tests::esperar(&ctx, Placa::Oficina) else { panic!("a oficina está em assets/interface") };
    assert!(super::tests::imagens_pintadas(&ctx, 1400.0, oficina, |ui| base_larga(ui, None)).is_empty(), "a oficina é do capítulo VIII, não da base");
}

#[test]
fn encaixe_faixa_da_oficina_so_em_painel_que_cabe() {
    let ctx = egui::Context::default();
    let Visual::Imagem { textura, .. } = super::tests::esperar(&ctx, Placa::Oficina) else { panic!("a oficina está em assets/interface") };
    let larga = super::tests::imagens_pintadas(&ctx, 700.0, textura, |ui| faixa(ui, Placa::Oficina));
    assert_eq!(larga.len(), 1, "a faixa do projeto leva a oficina");
    assert!((larga[0].aspect_ratio() - Placa::Oficina.proporcao()).abs() < 0.02, "a faixa não deforma a oficina");
    assert!(larga[0].height() <= FAIXA_ALTURA + 0.5);
    assert!(super::tests::imagens_pintadas(&ctx, 300.0, textura, |ui| faixa(ui, Placa::Oficina)).is_empty(), "painel estreito fica sem a faixa");
}
