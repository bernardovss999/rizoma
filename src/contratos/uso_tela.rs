//! Painel de uso: o que cada ambiente respondeu, a seleção de ambientes, os provedores escondidos
//! e a mescla do que respondeu (`apps/web/src/state/usage.ts`, sem os átomos de leitura).
//!
//! Portions adapted from t3code (`apps/web/src/state/usage.ts`), Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::fusao_uso::{merge_usage, EnvironmentUsage, MergedUsage};
use crate::contratos::uso_resumo::{UsageBucket, UsageSummary, USAGE_CONTRACT_VERSION};
use std::collections::HashSet;

/// `EnvironmentUsageStatus`: o ambiente e o resumo que respondeu (`None` enquanto não respondeu).
#[derive(Clone, Debug, PartialEq)]
pub struct StatusUsoAmbiente {
    pub environment_id: String,
    pub label: String,
    pub summary: Option<UsageSummary>,
}

/// `mergeAnsweredUsage`: mescla só quem respondeu, com o filtro de baldes opcional.
pub fn merge_answered_usage(ambientes: &[StatusUsoAmbiente], manter: Option<&dyn Fn(&UsageBucket) -> bool>) -> MergedUsage {
    let respondidos: Vec<EnvironmentUsage> = ambientes
        .iter()
        .filter_map(|a| {
            let mut s = a.summary.clone()?;
            if let Some(f) = manter {
                s.buckets.retain(|b| f(b));
            }
            Some(EnvironmentUsage { environment_id: a.environment_id.clone(), label: a.label.clone(), summary: s })
        })
        .collect();
    merge_usage(&respondidos, USAGE_CONTRACT_VERSION)
}

/// `withoutProviders`: tira os baldes e as fontes dos provedores escondidos.
pub fn without_providers(ambientes: &[StatusUsoAmbiente], escondidos: &HashSet<String>) -> Vec<StatusUsoAmbiente> {
    if escondidos.is_empty() {
        return ambientes.to_vec();
    }
    ambientes
        .iter()
        .map(|a| {
            let mut a = a.clone();
            if let Some(s) = &mut a.summary {
                s.buckets.retain(|b| !escondidos.contains(&b.provider));
                s.sources.retain(|f| !escondidos.contains(&f.fingerprint.provider));
            }
            a
        })
        .collect()
}

/// O que `deriveSelection` devolve: os ambientes escolhidos e a mescla deles sem os escondidos.
#[derive(Clone, Debug, PartialEq)]
pub struct SelecaoUso {
    pub selected_environments: Vec<StatusUsoAmbiente>,
    pub merged: MergedUsage,
}

/// `deriveSelection`: sem seleção, todos os ambientes.
pub fn derive_selection(ambientes: &[StatusUsoAmbiente], selecionados: Option<&HashSet<String>>, escondidos: &HashSet<String>) -> SelecaoUso {
    let escolhidos: Vec<StatusUsoAmbiente> = match selecionados {
        None => ambientes.to_vec(),
        Some(s) => ambientes.iter().filter(|a| s.contains(&a.environment_id)).cloned().collect(),
    };
    let merged = merge_answered_usage(&without_providers(&escolhidos, escondidos), None);
    SelecaoUso { selected_environments: escolhidos, merged }
}
