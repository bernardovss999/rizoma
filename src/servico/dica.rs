//! Lembra quando o agendador tem trabalho, para o tick ocioso não reler o disco.
//! Origem: `apps/server/src/scheduling/DueHint.ts`. A dica vale no máximo dez minutos.

const IDADE_MAXIMA_MS: i64 = 10 * 60 * 1000;

#[derive(Clone, Debug, Default)]
pub struct Dica {
    versao: u64,
    prazo_ms: Option<i64>,
    conferida_em_ms: Option<i64>,
}

impl Dica {
    pub fn invalidar(&mut self) {
        self.versao = self.versao.saturating_add(1);
        self.prazo_ms = None;
        self.conferida_em_ms = None;
    }

    pub fn versao(&self) -> u64 {
        self.versao
    }

    pub fn ociosa(&self, agora_ms: i64) -> bool {
        match (self.prazo_ms, self.conferida_em_ms) {
            (Some(prazo), Some(conferida)) => prazo > agora_ms && agora_ms - conferida < IDADE_MAXIMA_MS,
            _ => false,
        }
    }

    /// Só grava se ninguém invalidou desde a leitura da versão.
    pub fn registrar(&mut self, versao_lida: u64, prazo_ms: i64, agora_ms: i64) {
        if versao_lida == self.versao {
            self.prazo_ms = Some(prazo_ms);
            self.conferida_em_ms = Some(agora_ms);
        }
    }
}
