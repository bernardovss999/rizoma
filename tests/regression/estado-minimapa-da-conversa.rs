//! A conversa não tinha minimapa: um ponto por pedido, salto e turno anterior/próximo.
use super::{indice_pelo_ponteiro, minimapa, minimapa_visivel, turno_adjacente};
use crate::threads::Role;

#[test]
fn pontos_salto_e_atalho_de_turno() {
    let msgs = [
        (Role::User, "primeiro pedido"),
        (Role::Agent, "resposta **um**"),
        (Role::Note, "aviso"),
        (Role::User, "segundo"),
        (Role::Agent, "fim"),
    ];
    let pontos = minimapa(&msgs);
    assert_eq!(pontos.len(), 2);
    assert_eq!(pontos[0].mensagem, 0);
    assert!(pontos[0].resposta.contains("resposta"));
    assert_eq!(pontos[1].mensagem, 3);
    assert!(!minimapa_visivel(1));
    assert!(minimapa_visivel(2));
    assert_eq!(indice_pelo_ponteiro(4, 10.0, 90.0, 10.0), Some(0));
    assert_eq!(indice_pelo_ponteiro(4, 10.0, 90.0, 100.0), Some(3));
    assert_eq!(indice_pelo_ponteiro(0, 0.0, 10.0, 1.0), None);
    assert_eq!(turno_adjacente(None, 3, true), Some(0));
    assert_eq!(turno_adjacente(Some(0), 3, false), None);
    assert_eq!(turno_adjacente(Some(1), 3, true), Some(2));
    assert_eq!(turno_adjacente(Some(2), 3, true), None);
}
