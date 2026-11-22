//! A timeline não dizia "Pergunta pendente" nem oferecia "Abrir pergunta".
use super::{linha_pergunta, rotulo_na_timeline};
use crate::t3::timeline::ThreadStatus;

#[test]
fn pergunta_aprovacao_e_o_estado_na_timeline() {
    assert!(linha_pergunta(false, false).is_none());
    let p = linha_pergunta(false, true).unwrap();
    assert_eq!((p.titulo, p.acao), ("Pergunta pendente", "Abrir pergunta"));
    let a = linha_pergunta(true, true).unwrap();
    assert_eq!((a.titulo, a.acao), ("Aprovação pendente", "Abrir aprovação"));
    assert_eq!(rotulo_na_timeline(ThreadStatus::Idle), "Pronto");
    assert_eq!(rotulo_na_timeline(ThreadStatus::Working), "Rodando");
    assert_eq!(rotulo_na_timeline(ThreadStatus::NeedsAttention), "Aprovação");
    assert_eq!(rotulo_na_timeline(ThreadStatus::Error), "Erro");
    assert_eq!(rotulo_na_timeline(ThreadStatus::Done), "Não lido");
}
