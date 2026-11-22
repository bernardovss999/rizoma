//! Detalhe da linha de meta do turno: o que o T3 esconde no hover (cache e raciocínio).

use crate::fontes;
use crate::sessions::TokenDetails;

/// Texto do hover. Vazio quando o provedor não informou nenhum componente.
pub fn detalhe(d: &TokenDetails) -> String {
    let mut partes = Vec::new();
    if let Some(n) = d.cache_read {
        partes.push(format!("cache lido: {}", fontes::human_tokens(n)));
    }
    if let Some(n) = d.cache_write {
        partes.push(format!("cache escrito: {}", fontes::human_tokens(n)));
    }
    if let Some(n) = d.reasoning {
        partes.push(format!("raciocínio: {}", fontes::human_tokens(n)));
    }
    if let Some(n) = d.uncached {
        partes.push(format!("entrada sem cache: {}", fontes::human_tokens(n)));
    }
    partes.join(" · ")
}
