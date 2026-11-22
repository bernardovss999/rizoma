//! Janela em que uma conversa ociosa do Claude deve compactar, antes do cache do prompt expirar.
//! Origem: `apps/server/src/orchestration-v2/IdleCompaction.ts` e
//! `packages/shared/src/claudeCompaction.ts` (`COMPACTION_SUGGESTION_MIN_TOKENS`).

pub const MINIMO_TOKENS: u64 = 200_000;
pub const ANTECEDENCIA_MS: i64 = 2 * 60_000;

#[derive(Clone, Debug)]
pub struct ConversaOciosa {
    pub apagada: bool,
    pub arquivada: bool,
    pub resolvida: bool,
    pub adiada_ate_ms: Option<i64>,
    /// `root` ou `fork` entram; subagente e chat lateral ficam de fora.
    pub linhagem: &'static str,
    pub driver: &'static str,
    pub sessao_ativa: bool,
    pub ultima_concluida: bool,
    pub pedido_compactar: bool,
    pub pedido_pendente: bool,
    pub fusao_pendente: bool,
    pub trabalho_de_fundo: bool,
    pub tokens: u64,
    pub cache_expira_em_ms: Option<i64>,
    pub run_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Janela {
    pub run_id: String,
    pub comeca_em_ms: i64,
    pub termina_em_ms: i64,
}

pub fn janela(conversa: &ConversaOciosa, agora_ms: i64) -> Option<Janela> {
    if conversa.apagada || conversa.arquivada || conversa.resolvida {
        return None;
    }
    if conversa.adiada_ate_ms.is_some_and(|ate| ate > agora_ms) {
        return None;
    }
    if !matches!(conversa.linhagem, "root" | "fork") {
        return None;
    }
    if !conversa.ultima_concluida || conversa.pedido_compactar {
        return None;
    }
    if conversa.pedido_pendente || conversa.fusao_pendente || conversa.trabalho_de_fundo {
        return None;
    }
    if conversa.driver != "claudeAgent" || !conversa.sessao_ativa {
        return None;
    }
    if conversa.tokens < MINIMO_TOKENS {
        return None;
    }
    let fim = conversa.cache_expira_em_ms?;
    if agora_ms >= fim {
        return None;
    }
    Some(Janela { run_id: conversa.run_id.clone(), comeca_em_ms: fim - ANTECEDENCIA_MS, termina_em_ms: fim })
}
