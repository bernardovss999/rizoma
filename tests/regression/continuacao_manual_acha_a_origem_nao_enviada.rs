// Porte de `orchestrationV2ManualContinuation.test.ts` (T3 #39653): a origem ainda não enviada de uma continuação manual.
use crate::contratos::continuacao_manual::{origem_nao_enviada, Execucao, Tentativa, TurnoDoProvedor};

fn run(id: &str, de: Option<&str>) -> Execucao {
    Execucao { id: id.into(), continuacao_manual_de: de.map(str::to_owned) }
}

fn tentativa(id: &str, execucao: &str, ordem: u32, motivo: &str) -> Tentativa {
    Tentativa { id: id.into(), execucao: execucao.into(), ordem, motivo: motivo.into() }
}

fn turno(tentativa: &str) -> TurnoDoProvedor {
    TurnoDoProvedor { tentativa: Some(tentativa.into()), pedido_descartado: false }
}

fn id(e: Option<&Execucao>) -> Option<&str> {
    e.map(|e| e.id.as_str())
}

#[test]
fn origem_que_sumiu_nao_conta() {
    let runs = [run("r2", None)];
    assert_eq!(id(origem_nao_enviada(Some(&run("r2", Some("ghost"))), &runs, &[], &[])), None);
}

#[test]
fn origem_sem_tentativa_aceita_e_devolvida() {
    let runs = [run("src", None)];
    assert_eq!(id(origem_nao_enviada(Some(&run("r2", Some("src"))), &runs, &[], &[])), Some("src"));
}

#[test]
fn tentativa_aceita_encerra() {
    let runs = [run("src", None)];
    let t = [tentativa("a1", "src", 1, "initial")];
    assert_eq!(id(origem_nao_enviada(Some(&run("r2", Some("src"))), &runs, &t, &[turno("a1")])), None);
    let descartado = [TurnoDoProvedor { tentativa: Some("a1".into()), pedido_descartado: true }];
    assert_eq!(id(origem_nao_enviada(Some(&run("r2", Some("src"))), &runs, &t, &descartado)), Some("src"), "pedido descartado não foi entregue");
}

#[test]
fn reinicio_por_orientacao_depois_da_aceita_fica_pendente() {
    let runs = [run("src", None)];
    let t = [tentativa("a1", "src", 1, "initial"), tentativa("a2", "src", 2, "steering_restart")];
    assert_eq!(id(origem_nao_enviada(Some(&run("r2", Some("src"))), &runs, &t, &[turno("a1")])), Some("src"));
    let antes = [tentativa("a1", "src", 1, "steering_restart"), tentativa("a2", "src", 2, "initial")];
    assert_eq!(id(origem_nao_enviada(Some(&run("r2", Some("src"))), &runs, &antes, &[turno("a2")])), None);
}

#[test]
fn corrente_de_continuacoes() {
    let runs = [run("root", None), run("mid", Some("root"))];
    assert_eq!(id(origem_nao_enviada(Some(&run("r3", Some("mid"))), &runs, &[], &[])), Some("root"));
    let t = [tentativa("a-mid", "mid", 1, "initial"), tentativa("a-root", "root", 1, "steering_restart")];
    assert_eq!(id(origem_nao_enviada(Some(&run("r3", Some("mid"))), &runs, &t, &[turno("a-mid")])), None);
}

#[test]
fn corrente_em_ciclo_para() {
    let runs = [run("a", Some("b")), run("b", Some("a"))];
    assert_eq!(id(origem_nao_enviada(Some(&run("c", Some("a"))), &runs, &[], &[])), None);
    assert_eq!(id(origem_nao_enviada(None, &runs, &[], &[])), None);
}
