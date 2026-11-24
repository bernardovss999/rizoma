//! Conversa nova como o T3: o projeto padrão é o último usado (se ainda existe e não foi arquivado), senão o
//! primeiro na ordem preferida da barra lateral; e abrir o rascunho depois de uma espera (ler o arquivo de projeto)
//! desiste se a pessoa foi para outra tela ou o projeto sumiu, reaproveita o rascunho que outro caminho abriu nesse
//! meio-tempo e nunca escreve o pedido por cima do texto que a pessoa já digitou.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useHandleNewThread.ts`
//! (`resolveDefaultProjectRef`, `useNewThreadHandler`) e `components/Sidebar.logic.ts` (`orderItemsByPreferredIds`).

use std::collections::{HashMap, HashSet};

/// `offersWorkspaceModes` (T3 #41269): a conversa nova escolhe entre a pasta atual e uma worktree nova só
/// com projeto de git. "Sem projeto" nunca tem git, mesmo enquanto o estado ainda carrega.
pub fn offers_workspace_modes(is_scratch_project: bool, is_git_repo: bool, tracks_git_repositories: bool) -> bool {
    !is_scratch_project && (is_git_repo || tracks_git_repositories)
}
