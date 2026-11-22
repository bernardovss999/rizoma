// Bug original (Bernardo, 22/11): "as imagens geradas estão minúsculas e cortadas" — placa de estado vazio de 72 px e do
// cabeçalho espremida na altura do título. Agora: mínimo de 128 px, cresce com a janela, inteira e sem deformar.
use super::*;

#[test]
fn placa_do_estado_vazio_tem_tamanho_decente_e_cresce_com_a_janela() {
    for placa in [Placa::Mao, Placa::Nuvens, Placa::Olhos, Placa::Escada, Placa::Maos] {
        let mut anterior = 0.0;
        for largura in [500.0, 700.0, 900.0, 1400.0] {
            let c = caixa_do_vazio(placa, largura);
            assert!((c.x / c.y - placa.proporcao()).abs() < 0.01, "{placa:?} deformou em {largura}: {c:?}");
            assert!(c.x <= largura + 0.01, "{placa:?} passou da largura {largura}: {c:?}");
            assert!(c.y >= ALTURA_MIN_DO_VAZIO - 0.01 || c.x >= largura - 0.01, "{placa:?} minúscula em {largura}: {c:?}");
            assert!(c.y >= anterior - 0.01, "{placa:?} não cresce com a janela");
            anterior = c.y;
        }
    }
    // Numa coluna estreita a placa encolhe inteira (largura toda, proporção mantida), nunca cortada.
    let c = caixa_do_vazio(Placa::Nuvens, 200.0);
    assert!((c.x - 200.0).abs() < 0.01 && (c.x / c.y - Placa::Nuvens.proporcao()).abs() < 0.01);
}

#[test]
fn estado_vazio_pinta_a_placa_grande_e_inteira() {
    let ctx = egui::Context::default();
    let Visual::Imagem { textura, .. } = super::tests::esperar(&ctx, Placa::Mao) else { panic!("a mão está em assets/entrada") };
    let placas = super::tests::imagens_pintadas(&ctx, 900.0, textura, |ui| {
        vazio(ui, Placa::Mao, RichText::new("Nenhuma automação ainda."));
    });
    assert_eq!(placas.len(), 1);
    assert!(placas[0].height() >= ALTURA_MIN_DO_VAZIO - 0.5, "placa com {} px de altura", placas[0].height());
    assert!((placas[0].aspect_ratio() - Placa::Mao.proporcao()).abs() < 0.02, "sem corte nem deformação");
}

#[test]
fn cabecalho_reserva_a_altura_natural_da_placa() {
    let lado = lado_do_cabecalho(1152.0).unwrap();
    assert!(lado >= 128.0);
    let alto = altura_da_placa_no_cabecalho(Placa::Moldura, lado);
    assert!((alto - lado / Placa::Moldura.proporcao()).abs() < 0.01, "a moldura (4:3) ganha a altura dela");
    assert!(altura_da_placa_no_cabecalho(Placa::Escada, lado) <= lado * 1.1 + 0.01, "a escada (2:3) não estica o cabeçalho demais");
    assert!(FAIXA_ALTURA >= 120.0, "a faixa do projeto mostra a oficina num tamanho que se vê");
}
