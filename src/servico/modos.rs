//! Teto de modo de execução. Origem: `packages/contracts/src/providerPolicy.ts`,
//! `packages/contracts/src/managedPolicy.ts` e `apps/server/src/orchestration-v2/DispatchModeLimit.ts`.

use crate::contratos::comandos::{InteractionMode, RuntimeMode};

pub fn posto(modo: RuntimeMode) -> u8 {
    match modo {
        RuntimeMode::ApprovalRequired => 0,
        RuntimeMode::AutoAcceptEdits => 1,
        RuntimeMode::Auto => 2,
        RuntimeMode::FullAccess => 3,
    }
}

/// `true` quando `modo` dá mais liberdade que o teto. Sem teto, tudo passa.
pub fn acima_do_teto(modo: RuntimeMode, teto: Option<RuntimeMode>) -> bool {
    teto.is_some_and(|teto| posto(modo) > posto(teto))
}

pub fn rotulo(modo: RuntimeMode) -> &'static str {
    match modo {
        RuntimeMode::ApprovalRequired => "Supervisionado",
        RuntimeMode::AutoAcceptEdits => "Aceitar edições",
        RuntimeMode::Auto => "Automático",
        RuntimeMode::FullAccess => "Acesso total",
    }
}

pub fn mensagem_do_teto(organizacao: &str, teto: RuntimeMode) -> String {
    format!("{organizacao} limita as conversas a {}.", rotulo(teto))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModosDespacho {
    pub execucao: RuntimeMode,
    pub interacao: InteractionMode,
}

fn posto_interacao(modo: InteractionMode) -> u8 {
    match modo {
        InteractionMode::Plan => 0,
        InteractionMode::Default => 1,
    }
}

/// `Some("execucao")` ou `Some("interacao")` quando o pedido passa do limite combinado.
pub fn passou_do_limite(limite: ModosDespacho, pedido: ModosDespacho) -> Option<&'static str> {
    if acima_do_teto(pedido.execucao, Some(limite.execucao)) {
        Some("execucao")
    } else if posto_interacao(pedido.interacao) > posto_interacao(limite.interacao) {
        Some("interacao")
    } else {
        None
    }
}

/// Abaixa o modo do chamador até o teto da organização. A interação não muda.
pub fn estreitar_ao_teto(limite: Option<ModosDespacho>, teto: Option<RuntimeMode>) -> Option<ModosDespacho> {
    let Some(limite) = limite else { return None };
    match teto {
        Some(teto) if acima_do_teto(limite.execucao, Some(teto)) => Some(ModosDespacho { execucao: teto, ..limite }),
        _ => Some(limite),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventoPlanejado {
    ThreadCriada { id: String, modo: RuntimeMode },
    ModoAtualizado { id: String, modo: RuntimeMode },
    RunCriado { id: String },
    TentativaCriada { id: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecusaTeto {
    pub thread_id: String,
    pub modo: RuntimeMode,
    /// `modo` cria ou troca o modo; `turno` ia rodar acima do teto.
    pub recusa: &'static str,
}

/// O que um comando planejado faria acima do teto. Baixar o modo continua permitido.
pub fn recusa_do_teto(teto: RuntimeMode, eventos: &[EventoPlanejado], modos: &[(String, RuntimeMode)]) -> Option<RecusaTeto> {
    let mut planejado: Vec<(String, RuntimeMode)> = modos.to_vec();
    for evento in eventos {
        match evento {
            EventoPlanejado::ThreadCriada { id, modo } | EventoPlanejado::ModoAtualizado { id, modo } => {
                if let Some(slot) = planejado.iter_mut().find(|(existente, _)| existente == id) {
                    slot.1 = *modo;
                } else {
                    planejado.push((id.clone(), *modo));
                }
                if acima_do_teto(*modo, Some(teto)) {
                    return Some(RecusaTeto { thread_id: id.clone(), modo: *modo, recusa: "modo" });
                }
            }
            EventoPlanejado::RunCriado { id } | EventoPlanejado::TentativaCriada { id } => {
                if let Some((_, modo)) = planejado.iter().find(|(existente, _)| existente == id)
                    && acima_do_teto(*modo, Some(teto))
                {
                    return Some(RecusaTeto { thread_id: id.clone(), modo: *modo, recusa: "turno" });
                }
            }
        }
    }
    None
}

/// Conversas que já existiam e nas quais o plano começa trabalho.
pub fn conversas_que_comecam_trabalho(eventos: &[EventoPlanejado]) -> Vec<String> {
    let mut criadas = Vec::new();
    let mut comecam = Vec::new();
    for evento in eventos {
        match evento {
            EventoPlanejado::ThreadCriada { id, .. } => criadas.push(id.clone()),
            EventoPlanejado::RunCriado { id } | EventoPlanejado::TentativaCriada { id } if !criadas.iter().any(|c| c == id) => {
                if !comecam.iter().any(|c| c == id) {
                    comecam.push(id.clone());
                }
            }
            _ => {}
        }
    }
    comecam
}

/// O modo que o provedor aceita. Lista vazia ou ausente mantém o pedido; senão cai em supervisionado.
pub fn modo_do_provedor(pedido: RuntimeMode, aceitos: Option<&[RuntimeMode]>) -> RuntimeMode {
    match aceitos {
        Some(lista) if !lista.is_empty() && !lista.contains(&pedido) => RuntimeMode::ApprovalRequired,
        _ => pedido,
    }
}
