//! Resposta atrasada de PR (`packages/client-runtime/src/pullRequestReply.ts`): descarta a resposta
//! mais velha que o que já está na tela, pela hora do host, depois pela hora da leitura, ou um merge desfeito.

use super::data_iso::parse_iso_ms;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoPr {
    Open,
    Closed,
    Merged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrObservado {
    pub estado: EstadoPr,
    pub updated_at: Option<String>,
    pub observed_at: Option<i64>,
}

pub fn is_stale_pull_request_reply(mostrado: &PrObservado, resposta: &PrObservado) -> bool {
    if mostrado.estado == EstadoPr::Merged && resposta.estado != EstadoPr::Merged {
        return true;
    }
    if let (Some(a), Some(b)) = (&mostrado.updated_at, &resposta.updated_at) {
        if let (Some(a), Some(b)) = (parse_iso_ms(a), parse_iso_ms(b)) {
            let diferenca = b - a;
            if diferenca != 0 {
                return diferenca < 0;
            }
        }
    }
    resposta.observed_at.unwrap_or(i64::MIN) < mostrado.observed_at.unwrap_or(i64::MIN)
}
