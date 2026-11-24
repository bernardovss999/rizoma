//! Agrupamento de projetos por repositório e o checkout em que a conversa nova do grupo começa: a raiz do
//! repositório no mesmo ambiente, senão o próprio projeto (T3 #37191).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/client-runtime/src/state/
//! projectGrouping.ts` (`isRepositoryRootProject`, `selectGroupDefaultProject`, `deriveLogicalProjectKeyFromSettings`,
//! `resolveGroupDefaultProject`) e `packages/shared/src/path.ts` (`normalizeProjectPathForComparison`).

use std::collections::HashMap;

/// `resolveScopedNewThreadProjectRef` (T3 #35185): com a barra lateral filtrada a um projeto, o botão Nova começa a
/// conversa nele, sem perguntar. Shift+clique, nenhum escopo ou mais de um projeto no escopo devolvem `None` (vale a
/// regra de sempre). O Rizoma tem um ambiente só, então o projeto do escopo é o próprio membro.
pub fn projeto_do_escopo_para_nova(shift: bool, escopo: &[&str]) -> Option<String> {
    match escopo {
        [unico] if !shift && !unico.trim().is_empty() => Some((*unico).to_owned()),
        _ => None,
    }
}
