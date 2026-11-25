// Bug original (Bernardo, 24/11): "as imagens meio cortadas" — figuras que encostam na borda do arquivo (busto, portal,
// rede, mão, escada, oficina) terminavam numa linha reta de tinta e pareciam recortadas; e a placa ficava numa caixa ao
// lado do título. Agora a tinta se desfaz até zero na borda tocada e a gravura da página vai para o fundo.
use super::*;
use crate::desktop::entrada::imagens::esfumar_bordas;

/// Tinta média (alfa da máscara, 0 a 1) de uma linha ou coluna da imagem decodificada.
fn tinta(d: &Decodificada, linha: Option<usize>, coluna: Option<usize>) -> f32 {
    let [w, h] = d.imagem.size;
    let px = &d.imagem.pixels;
    let pontos: Vec<usize> = match (linha, coluna) {
        (Some(y), _) => (0..w).map(|x| y * w + x).collect(),
        (_, Some(x)) => (0..h).map(|y| y * w + x).collect(),
        _ => unreachable!(),
    };
    pontos.iter().map(|&i| px[i].a() as f32 / 255.0).sum::<f32>() / pontos.len() as f32
}

#[test]
fn figura_que_encosta_na_borda_se_desfaz_em_vez_de_parecer_cortada() {
    // O busto (armadura) toca a base do arquivo; o portal (a menina) toca a base e os lados.
    for placa in [Placa::Busto, Placa::Portal, Placa::Rede, Placa::Mao] {
        let d = decodificar(placa, placa.embutido()).expect("placa embutida");
        assert_eq!(d.tratamento, Tratamento::Duotone);
        let [w, h] = d.imagem.size;
        let bordas = [tinta(&d, Some(0), None), tinta(&d, Some(h - 1), None), tinta(&d, None, Some(0)), tinta(&d, None, Some(w - 1))];
        for (lado, t) in ["topo", "base", "esquerda", "direita"].iter().zip(bordas) {
            assert!(t < 0.01, "{placa:?}: a tinta ainda termina reta na borda ({lado}: {t:.3})");
        }
        let miolo = tinta(&d, Some(h / 2), None);
        assert!(miolo > 0.02, "{placa:?}: o miolo da gravura continua com tinta ({miolo:.3})");
    }
}

#[test]
fn esfumar_so_mexe_no_lado_que_tem_tinta_na_borda() {
    // 100×100: tinta cheia numa faixa que encosta só na base; o topo fica branco (sem tinta).
    let (w, h) = (100, 100);
    let mut px = vec![0u8; w * h * 4];
    for y in 60..h {
        for x in 0..w {
            px[(y * w + x) * 4 + 3] = 255;
        }
    }
    esfumar_bordas(&mut px, w, h);
    let a = |x: usize, y: usize| px[(y * w + x) * 4 + 3];
    assert!(a(50, h - 1) < 10, "a base, que tocava a borda, se desfez");
    assert!(a(50, 70) > a(50, h - 1), "e cresce para dentro");
    // Os lados também tinham tinta (a faixa vai de ponta a ponta), então também se desfazem.
    assert!(a(0, 75) < 10 && a(w - 1, 75) < 10);
    // Sem tinta nenhuma na borda: nada muda.
    let mut limpo = vec![0u8; w * h * 4];
    for y in 30..70 {
        for x in 30..70 {
            limpo[(y * w + x) * 4 + 3] = 200;
        }
    }
    let antes = limpo.clone();
    esfumar_bordas(&mut limpo, w, h);
    assert_eq!(limpo, antes, "gravura que não toca a borda fica intacta");
}

#[test]
fn gravura_da_pagina_vai_para_o_fundo_grande_e_nao_para_a_caixa_do_titulo() {
    let ctx = egui::Context::default();
    let Visual::Imagem { textura, .. } = super::tests::esperar(&ctx, Placa::Portal) else { panic!("o portal está em assets/interface") };
    let fundo = super::tests::imagens_pintadas(&ctx, 1400.0, textura, |ui| base_larga(ui, Some(Placa::Portal)));
    assert_eq!(fundo.len(), 1, "a placa da página é pintada no fundo");
    assert!(fundo[0].height() >= 400.0, "grande: {:?}", fundo[0]);
    assert!((fundo[0].aspect_ratio() - Placa::Portal.proporcao()).abs() < 0.02, "inteira, sem deformar");
    assert_eq!(lado_do_cabecalho(1152.0), None, "o título não reserva mais a caixa da placa");
}
