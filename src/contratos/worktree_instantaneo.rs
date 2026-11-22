//! Instantâneo do preparo da worktree:
//! - schema de `packages/contracts/src/worktreeSetup.ts` (etapas, fases, limites; as constantes e rótulos
//!   moram em `worktree_preparo.rs`);
//! - `packages/client-runtime/src/worktreeSetup.ts` (qual instantâneo mostrar e se o agente já começou).

use serde::{Deserialize, Serialize};

use super::worktree_preparo::{DETAIL_MAX, ERROR_MAX, STAGE_ORDER, TAIL_LINE_MAX};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StatusEtapa {
    Pending,
    Running,
    Done,
    Skipped,
    Warning,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FasePreparo {
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EtapaPreparo {
    pub id: String,
    pub status: StatusEtapa,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub percent: Option<u8>,
    pub detail: Option<String>,
    #[serde(default)]
    pub tail: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptPreparo {
    pub name: String,
    pub command: String,
    pub terminal_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstantaneoPreparo {
    pub thread_id: String,
    pub phase: FasePreparo,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub branch: Option<String>,
    pub base_ref: Option<String>,
    pub worktree_path: Option<String>,
    pub setup_script: Option<ScriptPreparo>,
    #[serde(default)]
    pub stages: Vec<EtapaPreparo>,
    pub error: Option<String>,
    pub sequence: u64,
}

fn aparado_nao_vazio(v: &Option<String>) -> bool {
    v.as_ref().is_none_or(|s| !s.is_empty() && s.trim() == s)
}

impl InstantaneoPreparo {
    /// As mesmas checagens do schema do T3: etapa conhecida, percentual 0..=100, textos dentro do limite.
    pub fn valida(&self) -> Result<(), String> {
        for e in &self.stages {
            if !STAGE_ORDER.contains(&e.id.as_str()) {
                return Err(format!("etapa desconhecida: {}", e.id));
            }
            if e.percent.is_some_and(|p| p > 100) {
                return Err("percent fora de 0..100".into());
            }
            if e.detail.as_ref().is_some_and(|d| d.encode_utf16().count() > DETAIL_MAX) {
                return Err("detail longo demais".into());
            }
            if e.tail.iter().any(|l| l.encode_utf16().count() > TAIL_LINE_MAX) {
                return Err("linha de tail longa demais".into());
            }
        }
        if self.error.as_ref().is_some_and(|d| d.encode_utf16().count() > ERROR_MAX) {
            return Err("error longo demais".into());
        }
        if !(aparado_nao_vazio(&self.branch) && aparado_nao_vazio(&self.base_ref) && aparado_nao_vazio(&self.worktree_path)) {
            return Err("texto vazio ou com espaço nas pontas".into());
        }
        Ok(())
    }
}

/// O instantâneo a mostrar: o vivo vence o gravado quando é mais novo; some depois que o agente
/// rodou sem falha ou depois que o usuário já mandou outra mensagem.
pub fn resolve_visible_worktree_setup<'a>(
    vivo: Option<&'a InstantaneoPreparo>,
    gravado: Option<&'a InstantaneoPreparo>,
    alguma_rodada_comecou: bool,
    seguimento_enviado: bool,
) -> Option<&'a InstantaneoPreparo> {
    let inst = match (vivo, gravado) {
        (Some(v), Some(g)) if v.sequence >= g.sequence => Some(v),
        (Some(v), None) => Some(v),
        (_, g) => g,
    }?;
    if inst.phase == FasePreparo::Running {
        return Some(inst);
    }
    if seguimento_enviado {
        return None;
    }
    if inst.phase != FasePreparo::Done || !alguma_rodada_comecou {
        return Some(inst);
    }
    inst.stages.iter().any(|e| e.status == StatusEtapa::Failed).then_some(inst)
}

pub fn worktree_setup_agent_started(inst: &InstantaneoPreparo) -> bool {
    inst.stages.iter().any(|e| e.id == "agent" && e.status == StatusEtapa::Done)
}
