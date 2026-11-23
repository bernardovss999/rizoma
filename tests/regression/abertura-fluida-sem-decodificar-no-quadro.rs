//! Bug (v0.1.8): a abertura engasgava (imagens subindo no meio da coreografia e o app inteiro desenhado por baixo).

use super::*;

fn quadro(ctx: &egui::Context, entrada: &mut Entrada, agora: f64) {
    let tela = Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 850.0));
    let _ = ctx.run(egui::RawInput { screen_rect: Some(tela), time: Some(agora), ..Default::default() }, |ctx| {
        entrada.imagens.receber();
        entrada.acertar_relogio(agora);
        entrada.mostrar(ctx, agora);
    });
}

#[test]
fn quadro_da_abertura_nao_decodifica_imagem_depois_do_primeiro() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let mut entrada = Entrada::nova(0.0, Imagens::carregar_agora(&ctx));
    quadro(&ctx, &mut entrada, 0.0);
    let depois_do_primeiro = imagens::DECODIFICACOES.with(|n| n.get());
    assert!(depois_do_primeiro > 0, "as imagens embutidas foram abertas uma vez");
    let mut t = 0.0;
    while t < linha::DURACAO as f64 {
        t += 1.0 / 60.0;
        quadro(&ctx, &mut entrada, t);
    }
    assert_eq!(imagens::DECODIFICACOES.with(|n| n.get()), depois_do_primeiro, "nenhum PNG decodificado durante a coreografia");
}

#[test]
fn imagens_abrem_fora_da_thread_da_janela() {
    let ctx = egui::Context::default();
    let antes = imagens::DECODIFICACOES.with(|n| n.get());
    let mut imagens = Imagens::carregar(&ctx);
    for _ in 0..500 {
        imagens.receber();
        if imagens.todas_chegaram() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(imagens.todas_chegaram());
    assert_eq!(imagens::DECODIFICACOES.with(|n| n.get()), antes, "a decodificação foi para outras threads");
}

#[test]
fn animacao_avanca_por_tempo_e_nao_por_quadro() {
    // 30 fps e 144 fps chegam ao mesmo instante da linha do tempo no mesmo relógio.
    let mut lenta = Entrada::nova(0.0, Imagens::vazias());
    let mut rapida = Entrada::nova(0.0, Imagens::vazias());
    for i in 0..=90 {
        lenta.acertar_relogio(i as f64 / 30.0);
    }
    for i in 0..=432 {
        rapida.acertar_relogio(i as f64 / 144.0);
    }
    assert_eq!(lenta.tempo(3.0), rapida.tempo(3.0));
    assert!((lenta.tempo(3.0) - 3.0).abs() < 1e-4);
    // Um quadro atrasado (o sistema travou 0,5 s) não atrasa o fim: o relógio é o do sistema.
    assert!(lenta.terminou(linha::DURACAO as f64));
}

#[test]
fn relogio_espera_todas_as_imagens_para_nenhuma_chegar_no_meio() {
    let mut e = Entrada::nova(0.0, Imagens::esperando(3));
    e.acertar_relogio(1.0);
    assert!(e.inicio.is_none(), "com 1 s ainda espera (antes começava aos 0,4 s e a textura subia no meio)");
    assert!(ESPERA_DAS_IMAGENS >= 1.0);
}
