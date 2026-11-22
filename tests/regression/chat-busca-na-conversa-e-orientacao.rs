// Bug: a conversa não tinha busca (Ctrl+F) nem mostrava as orientações enviadas no meio do turno.
use crate::t3::busca_conversa::{achados, passo, rotulo_orientacao};

#[test]
fn busca_acha_e_percorre_em_volta() {
    let a = achados(["um erro", "ok", "outro ERRO"], "erro");
    assert_eq!(a, vec![0, 2]);
    assert_eq!(passo(1, a.len(), 1), 0);
    assert_eq!(rotulo_orientacao(false), "Orientação · aguardando leitura");
}
