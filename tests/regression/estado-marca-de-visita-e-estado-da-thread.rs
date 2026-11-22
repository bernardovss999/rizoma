//! Não havia a marca "Novas desde a última visita" nem o estado (pronto/rodando/aprovação/erro/não lido) na timeline.
use super::{primeira_nova, rotulo_na_timeline, MARCA_VISITA};
use crate::t3::timeline::{thread_status, StatusInput, ThreadStatus};

#[test]
fn marca_so_o_que_chegou_depois_da_visita() {
    assert_eq!(MARCA_VISITA, "Novas desde a última visita");
    assert!(primeira_nova(&[10, 20], None).is_none());
    assert!(primeira_nova(&[10, 20], Some(20)).is_none());
    assert_eq!(primeira_nova(&[0, 10, 30], Some(15)), Some(2));
    let visto = StatusInput { running: false, needs_input: false, last_ok: Some(true), last_error: None, completed_ms: Some(50), visited_ms: Some(10) };
    assert_eq!(thread_status(&visto), ThreadStatus::Done);
    assert_eq!(rotulo_na_timeline(thread_status(&visto)), "Não lido");
    let erro = StatusInput { last_ok: Some(false), visited_ms: None, ..visto.clone() };
    assert_eq!(rotulo_na_timeline(thread_status(&erro)), "Erro");
    let roda = StatusInput { running: true, ..visto };
    assert_eq!(rotulo_na_timeline(thread_status(&roda)), "Rodando");
}
