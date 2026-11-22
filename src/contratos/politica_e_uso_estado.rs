//! Estado de política gerida e de uso no cliente do T3:
//! - `apps/web/src/state/managedPolicy.ts` (primeira negação entre vários alvos, aviso de dados de uso
//!   desligados, campos travados das instâncias de um driver);
//! - `packages/client-runtime/src/state/usage.ts` (filtro de modelo no pedido do resumo e releitura dos
//!   limites no máximo a cada 5 minutos quando automática, sem duas ao mesmo tempo).

use std::collections::{BTreeSet, HashMap};

use super::politica_gerida::PolicySummary;

/// Uma ação sobre vários ambientes é recusada pela primeira política que recusa.
pub fn first_managed_denial<'a>(
    politicas: impl IntoIterator<Item = Option<&'a PolicySummary>>,
    nega: impl Fn(Option<&'a PolicySummary>) -> Option<String>,
) -> Option<String> {
    politicas.into_iter().find_map(nega)
}

/// O que os avisos de dados de uso dizem quando a política desliga a análise do produto.
pub fn managed_telemetry_off_message(organizacao: &str, telemetria: Option<bool>) -> Option<String> {
    (telemetria == Some(false)).then(|| format!("{organizacao} desligou os dados de uso anônimos."))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TravasInstancia {
    /// Chaves de `config` que o usuário não pode mudar.
    pub config_keys: BTreeSet<String>,
    /// Variáveis de ambiente que o usuário não pode editar, renomear nem remover.
    pub environment_names: BTreeSet<String>,
    /// Com teto de modo de execução, todas as variáveis são do administrador.
    pub whole_environment: bool,
    pub reason: String,
}

/// O que a política fixa nas instâncias de um driver (`lockedInstanceFields[driver]`), ou `None`.
pub fn managed_instance_locks(organizacao: &str, caminhos: Option<&[String]>) -> Option<TravasInstancia> {
    let caminhos = caminhos.filter(|c| !c.is_empty())?;
    let sob = |prefixo: &str| caminhos.iter().filter_map(|c| c.strip_prefix(prefixo).map(str::to_string)).collect::<BTreeSet<_>>();
    Some(TravasInstancia {
        config_keys: sob("config."),
        environment_names: sob("environment."),
        whole_environment: caminhos.iter().any(|c| c == "environment"),
        reason: format!("Gerido por {organizacao}."),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PedidoResumoUso {
    pub janela: String,
    pub model_filter: Option<String>,
}

/// A aba Uso pede a cada ambiente com o filtro de modelo configurado nele.
pub fn usage_summary_input(pedido: &PedidoResumoUso, filtro: Option<&str>) -> PedidoResumoUso {
    match filtro {
        None => pedido.clone(),
        Some(f) => PedidoResumoUso { model_filter: Some(f.to_string()), ..pedido.clone() },
    }
}

pub const LIMITS_REFRESH_INTERVAL_MS: u64 = 5 * 60_000;

/// Decisão de `refreshUsageLimits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Releitura {
    /// Começa uma releitura agora.
    Comecar,
    /// Já há uma em andamento: o pedido manual espera por ela.
    EsperarAtual,
    /// Automática dentro dos 5 minutos, ou com outra em andamento: não faz nada.
    Pular,
}

#[derive(Debug, Default)]
pub struct ReleituraLimites {
    depois_de: HashMap<String, u64>,
    em_andamento: BTreeSet<String>,
}

impl ReleituraLimites {
    pub fn pedir(&mut self, ambiente: &str, agora_ms: u64, automatica: bool) -> Releitura {
        if self.em_andamento.contains(ambiente) {
            return if automatica { Releitura::Pular } else { Releitura::EsperarAtual };
        }
        if automatica && agora_ms < self.depois_de.get(ambiente).copied().unwrap_or(0) {
            return Releitura::Pular;
        }
        self.em_andamento.insert(ambiente.to_string());
        Releitura::Comecar
    }

    /// Fim (com sucesso ou não): a próxima automática só depois de 5 minutos.
    pub fn terminar(&mut self, ambiente: &str, agora_ms: u64) {
        self.em_andamento.remove(ambiente);
        self.depois_de.insert(ambiente.to_string(), agora_ms + LIMITS_REFRESH_INTERVAL_MS);
    }
}
