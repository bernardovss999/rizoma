//! Encaixe v0.1.6: cada tela usa a gravura do seu capítulo (`../HISTORIA.md`); uma placa trocada quebra a história.

use super::*;

#[test]
fn cada_placa_ilustra_o_capitulo_da_tabela() {
    let esperado = [
        (Placa::Olhos, Some(3)),
        (Placa::Rede, Some(4)),
        (Placa::Maos, Some(5)),
        (Placa::Mao, Some(5)),
        (Placa::Portal, Some(6)),
        (Placa::Moldura, Some(7)),
        (Placa::Oficina, Some(8)),
        (Placa::Escada, Some(9)),
        (Placa::Nuvens, None),
        (Placa::Busto, None),
        (Placa::Textura, None),
    ];
    assert_eq!(esperado.len(), Placa::TODAS.len(), "toda placa tem lugar na tabela");
    for (placa, capitulo) in esperado {
        assert_eq!(placa.capitulo(), capitulo, "{placa:?}");
    }
}

#[test]
fn cada_tela_usa_a_placa_do_seu_capitulo() {
    // (capítulo, tela, uso da placa)
    let telas: [(u8, &str, &str); 9] = [
        (3, include_str!("../../src/desktop/memoria/resultados.rs"), "Placa::Olhos"),
        (4, include_str!("../../src/desktop/grafo_view.rs"), "Placa::Rede"),
        (4, include_str!("../../src/desktop/mapa.rs"), "Placa::Rede"),
        (5, include_str!("../../src/desktop/paineis/automacoes_pagina.rs"), "Placa::Maos"),
        (5, include_str!("../../src/desktop/agenda_view.rs"), "Placa::Mao"),
        (6, include_str!("../../src/desktop/paineis/uso_assinaturas.rs"), "Placa::Portal"),
        (7, include_str!("../../src/desktop/memoria.rs"), "Placa::Moldura"),
        (8, include_str!("../../src/desktop/oficina.rs"), "Placa::Oficina"),
        (9, include_str!("../../src/desktop/t3/painel_diff.rs"), "Placa::Escada"),
    ];
    for (capitulo, tela, uso) in telas {
        assert!(tela.contains(uso), "capítulo {capitulo}: a tela não usa {uso}");
        let placa = Placa::TODAS.into_iter().find(|p| uso.ends_with(&format!("{p:?}"))).unwrap();
        assert_eq!(placa.capitulo(), Some(capitulo), "{uso} não é a gravura do capítulo {capitulo}");
    }
}
