// Abrir o painel lateral estreita a conversa; a leitura volta ao mesmo ponto (T3 #41184, preserveReadingPosition).
// A âncora é a mensagem no topo e a fração dela já lida (a linha do tempo grava e restaura em linha_do_tempo.rs).
use crate::t3::posicao_de_leitura::{Ancora, capturar, restaurar};

#[test]
fn ancora_volta_ao_mesmo_ponto_na_largura_nova() {
    let a = capturar(760.0, 7, 1000.0, 400.0, 1100.0, false).expect("a mensagem 7 cruza o topo");
    assert_eq!((a.mensagem, a.fracao), (7, 0.25));
    assert_eq!(restaurar(&a, 600.0, 7, 1500.0, 600.0), Some(1650.0), "um quarto da mensagem já lida, na largura nova");
    assert_eq!(restaurar(&a, 760.0, 7, 1500.0, 600.0), None, "mesma largura: nada a fazer");
    assert_eq!(restaurar(&Ancora { no_fim: true, ..a }, 600.0, 7, 1500.0, 600.0), None, "no fim, continua no fim");
    assert!(capturar(760.0, 1, 0.0, 100.0, 300.0, false).is_none(), "mensagem acima do topo não é âncora");
}
