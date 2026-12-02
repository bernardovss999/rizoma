//! Bug: "Próximo turno"/"Turno anterior" perdiam o turno atual (o salto era consumido pela rolagem) e sempre voltavam ao primeiro. (v0.2.7: a barra some; Alt+↑/↓ e o minimapa seguem usando este foco.)
use super::Estado;
use crate::t3::estado_conversa::turno_adjacente;

#[test]
fn proximo_e_anterior_andam_a_partir_do_turno_em_que_a_conversa_esta() {
    let pedidos = [0usize, 3, 6, 9];
    let mut e = Estado::default();
    let passo = |e: &mut Estado, frente: bool| {
        let atual = e.turno_atual("c").and_then(|m| pedidos.iter().position(|p| *p == m));
        let i = turno_adjacente(atual, pedidos.len(), frente).expect("há turno");
        e.ir_ao_turno("c", pedidos[i]);
        // a rolagem consome o salto no mesmo quadro
        e.pular = None;
        pedidos[i]
    };
    assert_eq!(passo(&mut e, true), 0);
    assert_eq!(passo(&mut e, true), 3, "o segundo clique em Próximo tem de ir ao segundo turno");
    assert_eq!(passo(&mut e, true), 6);
    assert_eq!(passo(&mut e, false), 3, "Turno anterior volta um turno");
    assert_eq!(e.turno_atual("outra"), None, "o foco é por conversa");
}
