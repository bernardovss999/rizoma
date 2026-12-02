//! Bug: "Parando…" aparecia em toda pergunta (qualquer run ativa) e ressurgia numa pergunta nova com o pedido de parada velho.
use super::Estado;
use std::collections::HashSet;

#[test]
fn rodando_sem_pedido_de_parada_nao_mostra_parando() {
    let mut e = Estado::default();
    assert!(e.linha_de_parada_de("c", true).is_none(), "uma pergunta rodando normalmente não está parando");
}

#[test]
fn parando_aparece_so_depois_do_stop() {
    let mut e = Estado::default();
    e.anotar_parada("c");
    assert_eq!(e.linha_de_parada_de("c", true).map(|l| l.titulo), Some("Parando…"));
    assert!(e.linha_de_parada_de("outra", true).is_none(), "o pedido é por conversa");
}

#[test]
fn o_pedido_de_parada_velho_nao_vale_para_a_pergunta_seguinte() {
    let mut e = Estado::default();
    e.anotar_parada("c");
    // a conversa terminou fora da vista (a linha não foi desenhada) e mais tarde roda de novo
    e.esquecer_paradas_sem_run(&HashSet::new());
    assert!(e.linha_de_parada_de("c", true).is_none());
}
