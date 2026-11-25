// Bug original (Bernardo, 22/11): "as imagens geradas estão minúsculas e cortadas" — placa de estado vazio de 72 px e do
// cabeçalho espremida na altura do título. Agora: mínimo de 128 px, cresce com a janela, inteira e sem deformar.
use super::*;
use eframe::egui::{Rect, pos2, vec2};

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

// v0.2.0: mudou de propósito. A placa do cabeçalho virou o fundo grande da página; o que se confere agora é que a
// gravura de fundo é grande (não minúscula) e inteira (na proporção, dentro da área).
#[test]
fn gravura_de_fundo_e_grande_e_inteira() {
    let area = Rect::from_min_size(pos2(256.0, 40.0), vec2(1152.0, 760.0));
    for placa in [Placa::Moldura, Placa::Escada, Placa::Portal, Placa::Maos, Placa::Busto, Placa::Rede] {
        let r = caixa_do_fundo(area, placa);
        assert!(r.height() >= 300.0 || r.width() >= area.width() * 0.5 - 0.5, "{placa:?} pequena: {r:?}");
        assert!((r.aspect_ratio() - placa.proporcao()).abs() < 0.01, "{placa:?} deformou");
        assert!(area.expand(0.5).contains_rect(r), "{placa:?} saiu da área");
    }
    assert!(FAIXA_ALTURA >= 120.0, "a faixa do projeto mostra a oficina num tamanho que se vê");
}
