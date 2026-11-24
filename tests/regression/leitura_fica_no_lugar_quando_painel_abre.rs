// Abrir o painel lateral estreita a conversa; a leitura volta ao mesmo ponto (T3 #41184, preserveReadingPosition).
// A âncora é a mensagem no topo e a fração dela já lida (a linha do tempo grava e restaura em linha_do_tempo.rs).
use crate::t3::posicao_de_leitura::{Ancora, capturar, capturar_no_bloco, recuos, restaurar, restaurar_no_bloco};

#[test]
fn ancora_volta_ao_mesmo_ponto_na_largura_nova() {
    let a = capturar(760.0, 7, 1000.0, 400.0, 1100.0, false).expect("a mensagem 7 cruza o topo");
    assert_eq!((a.mensagem, a.fracao), (7, 0.25));
    assert_eq!(restaurar(&a, 600.0, 7, 1500.0, 600.0), Some(1650.0), "um quarto da mensagem já lida, na largura nova");
    assert_eq!(restaurar(&a, 760.0, 7, 1500.0, 600.0), None, "mesma largura: nada a fazer");
    assert_eq!(restaurar(&Ancora { no_fim: true, ..a }, 600.0, 7, 1500.0, 600.0), None, "no fim, continua no fim");
    assert!(capturar(760.0, 1, 0.0, 100.0, 300.0, false).is_none(), "mensagem acima do topo não é âncora");
}

#[test]
fn ancora_no_bloco_pula_o_espaco_entre_paragrafos_e_volta_ao_ponto() {
    // preserveReadingPosition: procura de 24 a 64 px abaixo do topo, de 8 em 8; o espaço entre blocos não serve.
    assert_eq!(recuos(500.0).collect::<Vec<_>>(), vec![24.0, 32.0, 40.0, 48.0, 56.0]);
    assert_eq!(recuos(40.0).collect::<Vec<_>>(), vec![20.0, 28.0, 36.0], "área baixa: de h/2 até h");
    let blocos = [(0.0, 120.0), (130.0, 190.0), (200.0, 260.0)];
    // Topo em 100: o ponto 124 cai no espaço entre 120 e 130; o 132 cai no segundo bloco.
    let a = capturar_no_bloco(760.0, 3, &blocos, 100.0, 500.0).expect("um bloco cobre um dos pontos");
    assert_eq!((a.bloco, a.recuo), (Some(1), 32.0));
    assert!((a.fracao - 2.0 / 60.0).abs() < 1e-4);
    // Na largura nova o bloco 1 vai de 300 a 420: o mesmo ponto dele volta a 32 px do topo.
    let novos = [(0.0, 240.0), (300.0, 420.0), (430.0, 560.0)];
    let alvo = restaurar_no_bloco(&a, 600.0, 3, &novos).expect("largura mudou");
    assert!((alvo - (300.0 + 4.0 - 32.0)).abs() < 1e-3, "{alvo}");
    assert_eq!(restaurar_no_bloco(&a, 760.0, 3, &novos), None, "mesma largura");
    assert_eq!(restaurar_no_bloco(&a, 600.0, 4, &novos), None, "outra mensagem");
    assert_eq!(restaurar_no_bloco(&Ancora { no_fim: true, ..a }, 600.0, 3, &novos), None, "no fim, o fim manda");
    // O bloco mais justo vence (um item dentro da citação, não a citação inteira).
    let aninhados = [(120.0, 140.0), (100.0, 400.0)];
    assert_eq!(capturar_no_bloco(760.0, 0, &aninhados, 100.0, 500.0).and_then(|a| a.bloco), Some(0));
}
