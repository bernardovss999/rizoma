//! Sincronizar o ramo pelo painel Git (`resolveQuickAction` de `GitActionsControl.logic.ts` e o `pull --ff-only` de
//! `GitVcsDriverCore.ts`; textos de T3 #41193): sem alterações e com upstream, o ramo só atrás vira "Fazer pull", o
//! ramo à frente e atrás ao mesmo tempo vira a dica "Sincronizar ref" desligada e o ramo só à frente oferece o envio.

use crate::gitops::{Status, git_output};
use std::path::Path;

pub const ROTULO_PULL: &str = "Fazer pull";
pub const ROTULO_SINCRONIZAR: &str = "Sincronizar ref";
pub const DICA_DIVERGIU: &str = "O branch divergiu do upstream. Faça rebase/merge primeiro.";
pub const OCUPADO_PULL: &str = "Fazendo pull…";

/// O que o painel oferece para alinhar o ramo com o upstream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sincronizar {
    /// Alterações por commitar, sem upstream, HEAD destacado ou já alinhado: nada aqui.
    Nada,
    /// Só à frente: "Enviar N commit(s)".
    Enviar(u32),
    /// Só atrás: "Fazer pull".
    Pull,
    /// À frente e atrás: "Sincronizar ref" desligado, com a dica de rebase/merge.
    Divergiu,
}

/// A mesma ordem do T3: alterações primeiro (o commit vem antes), depois divergiu, atrás e à frente.
pub fn sincronizar(status: &Status) -> Sincronizar {
    if status.branch.is_none() || !status.changed.is_empty() || status.upstream.is_none() {
        return Sincronizar::Nada;
    }
    match (status.ahead > 0, status.behind > 0) {
        (true, true) => Sincronizar::Divergiu,
        (false, true) => Sincronizar::Pull,
        (true, false) if status.has_remote => Sincronizar::Enviar(status.ahead),
        _ => Sincronizar::Nada,
    }
}

/// `git pull --ff-only` (nunca cria merge). O texto de volta segue o aviso do T3: "Pull concluído" com
/// "{ref} atualizada a partir de {upstream}", ou "Já está atualizado" com "{ref} já está sincronizada.".
pub fn pull(cwd: &Path, status: &Status) -> Result<String, String> {
    let falha = |e: String| format!("Falha no pull: {e}");
    let ramo = status.branch.as_deref().ok_or_else(|| falha("sem ramo atual (HEAD destacado).".into()))?;
    let antes = git_output(cwd, &["rev-parse", "HEAD"]).map_err(falha)?;
    git_output(cwd, &["pull", "--ff-only"]).map_err(falha)?;
    let depois = git_output(cwd, &["rev-parse", "HEAD"]).map_err(falha)?;
    Ok(if antes == depois {
        format!("Já está atualizado: {ramo} já está sincronizada.")
    } else if let Some(up) = &status.upstream {
        format!("Pull concluído: {ramo} atualizada a partir de {up}.")
    } else {
        format!("Pull concluído: {ramo} atualizada a partir do upstream.")
    })
}
