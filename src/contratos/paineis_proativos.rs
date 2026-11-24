//! Painéis proativos: o painel direito abre sozinho quando há algo novo para ver (um pedido de
//! mudança ligado à conversa ou o diff de um turno que acabou de concluir). Um painel que o
//! usuário abriu ou fechou depois vence (a revisão da ação do usuário vai junto em cada abertura).
//!
//! Portions adapted from t3code (`apps/web/src/hooks/useProactivePanels.ts`, as funções proativas
//! de `apps/web/src/components/ChatView.logic.ts` e `checkpointFileTotals` de
//! `packages/client-runtime/src/state/threadCheckpoints.ts`), Copyright (c) 2026 T3 Tools Inc., MIT.

use std::collections::HashMap;

/// Um arquivo mudado num checkpoint de turno.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArquivoCheckpoint {
    pub path: String,
    pub kind: String,
    pub additions: u64,
    pub deletions: u64,
}

/// `OrchestrationV2CheckpointFileTotals`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TotaisCheckpoint {
    pub count: u64,
    pub additions: u64,
    pub deletions: u64,
}

/// O resumo do diff de um turno (`TurnDiffSummary`, só o que a decisão lê).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumoDiffTurno {
    pub run_id: String,
    /// `ready`, `missing`, `error` ou `stale`.
    pub status: String,
    /// Um prefixo dos arquivos quando `files_total` existe.
    pub files: Vec<ArquivoCheckpoint>,
    pub files_total: Option<TotaisCheckpoint>,
}

/// `checkpointFileTotals`: o total guardado, ou a soma dos arquivos.
pub fn checkpoint_file_totals(files: &[ArquivoCheckpoint], files_total: Option<TotaisCheckpoint>) -> TotaisCheckpoint {
    if let Some(t) = files_total {
        return t;
    }
    TotaisCheckpoint {
        count: files.len() as u64,
        additions: files.iter().map(|f| f.additions).sum(),
        deletions: files.iter().map(|f| f.deletions).sum(),
    }
}

/// `shouldOpenProactiveTurnDiff`.
pub fn should_open_proactive_turn_diff(
    anterior_rodando: Option<Option<&str>>,
    rodando: Option<&str>,
    assentado: Option<&str>,
    turno_concluido: bool,
) -> bool {
    rodando.is_none()
        && turno_concluido
        && assentado.is_some()
        && match anterior_rodando {
            None => true,
            Some(a) => assentado == a,
        }
}

/// `resolveProactiveTurnDiffAction`: `defer` enquanto falta checkpoint ou o repositório; abre com
/// três arquivos ou cinquenta linhas.
pub fn resolve_proactive_turn_diff_action(checkpoint: Option<&ResumoDiffTurno>, is_git_repo: Option<bool>) -> &'static str {
    let Some(c) = checkpoint.filter(|c| c.status != "missing") else { return "defer" };
    let Some(git) = is_git_repo else { return "defer" };
    if !git || c.status != "ready" || c.files.is_empty() {
        return "ignore";
    }
    let t = checkpoint_file_totals(&c.files, c.files_total);
    if t.count >= 3 || t.additions + t.deletions >= 50 {
        "open"
    } else {
        "ignore"
    }
}

