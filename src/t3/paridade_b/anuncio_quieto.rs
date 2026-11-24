//! Anúncio de conversa em segundo plano. Origem: apps/web/src/components/backgroundThreadAnnouncement.ts
//! `resolveBackgroundThreadRunStatus` (T3 #40585): uma execução que terminou "concluída" fica em silêncio quando a
//! pessoa pediu para parar, ou quando ainda há trabalho em segundo plano segurando o fim (subagente rodando).
use crate::t3::eventos_da_conversa::StatusRun;

pub fn status_para_anuncio(status: Option<StatusRun>, parada_pedida: bool, fundo_pendente: bool) -> Option<StatusRun> {
    if status == Some(StatusRun::Concluida) && (parada_pedida || fundo_pendente) {
        return None;
    }
    status
}

/// Algum subagente do último turno ainda roda?
pub fn fundo_pendente(subagentes: &[crate::t3::subagentes::Subagent]) -> bool {
    subagentes.iter().any(|s| s.status == crate::t3::subagentes::Status::Running)
}
