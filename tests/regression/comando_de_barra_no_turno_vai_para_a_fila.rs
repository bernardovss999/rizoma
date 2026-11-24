// Comando de barra mandado com um turno em andamento espera na fila, não vira orientação (steer) (T3 #40316, CommandPolicy.test.ts).
use crate::t3::paridade_b::comando_barra::e_comando_de_barra;

#[test]
fn so_comando_de_barra_de_verdade_fica_fora_do_steer() {
    for t in ["/compact", "/context", " /context all\n", "/plugin:review-pr 12"] {
        assert!(e_comando_de_barra(t, false), "{t:?} vai para a fila");
    }
    for t in ["/home/me/x.ts fails", "/ context", "$skill /context", "texto /compact"] {
        assert!(!e_comando_de_barra(t, false), "{t:?} pode orientar o turno");
    }
    assert!(!e_comando_de_barra("/compact", true), "com anexo não é comando");
}
