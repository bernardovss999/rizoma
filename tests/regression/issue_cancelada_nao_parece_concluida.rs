// Porte de issuePresentation do T3: issue fechada sem concluir (cancelada, não planejada) usa o círculo cortado e o tom de rascunho, nunca o visto de concluída; o rótulo é o nome do rastreador.
use crate::contratos::issue_apresentacao::*;
use crate::contratos::issues::Category;

#[test]
fn aberta_concluida_e_interrompida() {
    let aberta = estado(Category::Open, "In Review", None);
    assert_eq!((aberta.rotulo.as_str(), aberta.glifo, aberta.tom), ("In Review", Glifo::Aberta, Tom::Aberto));
    let feita = estado(Category::Closed, "Done", Some("completed"));
    assert_eq!((feita.glifo, feita.tom), (Glifo::Concluida, Tom::Mesclado));
    let sem_motivo = estado(Category::Closed, "Fechada", None);
    assert_eq!(sem_motivo.glifo, Glifo::Concluida);
    let parada = estado(Category::Closed, "Closed", Some("not_planned"));
    assert_eq!((parada.glifo, parada.tom), (Glifo::Interrompida, Tom::Rascunho));
}

#[test]
fn nome_cancelado_sem_motivo_tambem_e_interrompida() {
    assert_eq!(estado(Category::Closed, "Canceled", None).glifo, Glifo::Interrompida);
    assert_eq!(estado(Category::Closed, "Não planejada", None).glifo, Glifo::Interrompida);
    assert_eq!(estado(Category::Closed, "Duplicate", None).tom, Tom::Rascunho);
}

#[test]
fn rastreador_do_host_usa_o_nome_do_host_e_o_desconhecido_vira_bilhete() {
    assert_eq!(rastreador("github"), ("GitHub".to_string(), false));
    assert_eq!(rastreador("linear"), ("Linear".to_string(), false));
    assert_eq!(rastreador("jira"), ("jira".to_string(), true));
}
