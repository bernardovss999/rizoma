// Bug: a execução que esperou na fila da thread ficava "na fila" para sempre no histórico, mesmo depois do turno.
use crate::agenda::{Agendado, Execucao, Status};

#[test]
fn execucao_que_esperou_na_fila_fecha_com_o_resultado() {
    let mut a = Agendado::default();
    a.push_run(Execucao { at_ms: 100, status: Status::NaFila, thread: "t1".into(), ..Default::default() });
    assert!(a.finish_run(100, 160, Status::Ok, "feito"), "a execução da fila não fechou");
    let r = a.last_run().unwrap();
    assert_eq!((r.status, r.end_ms, r.output.as_str()), (Status::Ok, 160, "feito"));
}
