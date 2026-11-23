// Edição de mensagem na fila: sai quando a execução deixa a fila, salvar pausa a vigia, um salvar por vez (porte do queuedRunEdit.test.ts).
use crate::contratos::edicao_fila::*;

#[derive(Clone, Debug, PartialEq)]
struct Ed {
    run: String,
    texto: String,
}
impl EdicaoNaFila for Ed {
    fn run_id(&self) -> &str {
        &self.run
    }
}
fn ed(t: &str) -> Ed {
    Ed { run: "r1".into(), texto: t.into() }
}
fn na_fila() -> Vec<EstadoExecucao> {
    vec![EstadoExecucao { id: "r1".into(), status: "queued".into() }]
}
fn rodando() -> Vec<EstadoExecucao> {
    vec![EstadoExecucao { id: "r1".into(), status: "running".into() }]
}

#[test]
fn saida_bloqueio_e_execucoes_da_conversa() {
    assert_eq!(resolve_queued_edit_exit(false, true), SaidaEdicao::Clean);
    assert_eq!(resolve_queued_edit_exit(true, true), SaidaEdicao::Kept);
    assert_eq!(resolve_queued_edit_exit(true, false), SaidaEdicao::Discarded);
    assert!(queued_run_edit_blocked_reason(1).is_some());
    assert_eq!(queued_run_edit_blocked_reason(0), None);
    assert_eq!(queued_runs(true, "ready", Some(&na_fila())), Some(vec![]));
    assert_eq!(queued_runs(false, "deleted", Some(&na_fila())), Some(vec![]));
    assert_eq!(queued_runs(false, "ready", Some(&na_fila())), Some(na_fila()));
    assert_eq!(queued_runs(false, "loading", None), None);
}

#[test]
fn sai_uma_vez_com_a_edicao_mais_nova() {
    let mut a = ArmazemEdicaoFila::<Ed>::default();
    a.begin("t", ed("a"), Some(&na_fila()));
    a.update("t", |e| Ed { texto: "b".into(), ..e.clone() });
    a.observar_execucoes("t", None); // desconhecido: espera
    assert!(a.sairam.is_empty());
    a.observar_execucoes("t", Some(&rodando()));
    a.observar_execucoes("t", Some(&[]));
    assert_eq!(a.sairam, vec![("t".to_owned(), ed("b"))]);
    assert!(a.get("t").is_none());
    // já fora da fila: sai na hora
    let mut b = ArmazemEdicaoFila::<Ed>::default();
    b.begin("t", ed("x"), Some(&[]));
    assert_eq!(b.sairam.len(), 1);
    // encerrar para de vigiar
    let mut c = ArmazemEdicaoFila::<Ed>::default();
    c.begin("t", ed("x"), Some(&na_fila()));
    c.end("t");
    c.observar_execucoes("t", Some(&[]));
    assert!(c.sairam.is_empty());
}

#[test]
fn salvar_pausa_a_vigia_e_um_por_vez() {
    let mut a = ArmazemEdicaoFila::<Ed>::default();
    a.begin("t", ed("a"), Some(&na_fila()));
    let f = a.start_save("t").unwrap();
    assert!(a.salvando("t"));
    assert_eq!(a.start_save("t"), None, "um salvar por vez");
    a.observar_execucoes("t", Some(&[]));
    assert!(a.sairam.is_empty(), "o salvar segura a saída");
    // falha: retoma a vigia e repete a saída
    assert!(!a.finish_save("t", f, false, Some(&[])));
    assert_eq!(a.sairam.len(), 1);
    // falha com a execução ainda na fila: a edição continua aberta
    let mut b = ArmazemEdicaoFila::<Ed>::default();
    b.begin("t", ed("a"), Some(&na_fila()));
    let f = b.start_save("t").unwrap();
    assert!(b.finish_save("t", f, false, Some(&na_fila())));
    assert!(b.get("t").is_some());
    // sucesso encerra
    let f = b.start_save("t").unwrap();
    assert!(b.finish_save("t", f, true, Some(&na_fila())));
    assert!(b.get("t").is_none() && !b.salvando("t"));
}

#[test]
fn salvar_velho_nao_mexe_em_edicao_nova_nem_revive_cancelada() {
    let mut a = ArmazemEdicaoFila::<Ed>::default();
    a.begin("t", ed("a"), Some(&na_fila()));
    let f = a.start_save("t").unwrap();
    a.begin("t", ed("nova"), Some(&na_fila()));
    assert_eq!(a.start_save("t"), None, "a reserva dura até o salvar terminar");
    assert!(!a.finish_save("t", f, true, Some(&na_fila())));
    assert_eq!(a.get("t"), Some(&ed("nova")));
    assert!(a.start_save("t").is_some());
    let mut b = ArmazemEdicaoFila::<Ed>::default();
    b.begin("t", ed("a"), Some(&na_fila()));
    let f = b.start_save("t").unwrap();
    b.end("t");
    assert!(!b.finish_save("t", f, false, Some(&na_fila())));
    assert!(b.get("t").is_none());
}
