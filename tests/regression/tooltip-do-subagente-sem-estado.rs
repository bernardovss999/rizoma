//! A dica do subagente não dizia ocioso, aguardando, interrompido, cancelado nem o tempo.
use super::*;
use crate::t3::subagentes::Status;

#[test]
fn dica_cobre_os_estados_e_o_tempo() {
    assert_eq!(classificar_subagente(Status::Running, 0, "").rotulo(), "ocioso");
    assert_eq!(classificar_subagente(Status::Running, 2, "").rotulo(), "aguardando");
    assert_eq!(classificar_subagente(Status::Stopped, 1, "").rotulo(), "interrompido");
    assert_eq!(classificar_subagente(Status::Failed, 1, "cancelled by user").rotulo(), "cancelado");
    assert_eq!(estado_explicito("idle"), Some(EstadoDica::Idle));
    assert_eq!(estado_explicito("waiting"), Some(EstadoDica::Waiting));
    let tempo = tempo_do_subagente(0, 0, 12_000, EstadoDica::Waiting);
    assert_eq!(tempo, "há 12s");
    let fim = tempo_do_subagente(0, 65_000, 99_000, EstadoDica::Interrupted);
    assert_eq!(fim, "em 1m 05s");
    let dica = dica_subagente("Explore", "haiku", "Achar testes", EstadoDica::Idle, &tempo);
    assert!(dica.contains("ocioso"), "{dica}");
    assert!(dica.contains("há 12s"), "{dica}");
    assert!(dica.contains("Achar testes"), "{dica}");
}
