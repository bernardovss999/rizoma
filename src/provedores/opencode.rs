//! Tradução dos eventos do OpenCode (`provider-opencode`: ferramentas, uso e saída de comando).

use serde_json::Value;

use crate::sessions::TokenDetails;

/// Componentes do `step_finish` do CLI, para o evento `Usage` da sessão.
pub fn detalhes_de_tokens(tokens: &Value) -> Option<TokenDetails> {
    let cache = tokens.get("cache").cloned().unwrap_or(Value::Null);
    let detalhes = TokenDetails {
        uncached: positivo(tokens.get("input")),
        cache_read: positivo(cache.get("read")),
        cache_write: positivo(cache.get("write")),
        reasoning: positivo(tokens.get("reasoning")),
    };
    (detalhes != TokenDetails::default()).then_some(detalhes)
}

fn positivo(v: Option<&Value>) -> Option<u64> {
    let n = v.and_then(|v| v.as_u64().or_else(|| v.as_f64().filter(|n| n.is_finite() && *n > 0.0).map(|n| n.trunc() as u64)))?;
    (n > 0).then_some(n)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoFerramenta {
    Comando,
    Arquivo,
    BuscaArquivo,
    BuscaWeb,
    Dinamica,
}

pub fn tipo_da_ferramenta(nome: &str) -> TipoFerramenta {
    if nome.starts_with("mcp__") { return TipoFerramenta::Dinamica; }
    let n = nome.to_ascii_lowercase();
    if n == "todowrite" || n == "read" { return TipoFerramenta::Dinamica; }
    if n.contains("bash") || n.contains("shell") { return TipoFerramenta::Comando; }
    if n.contains("edit") || n.contains("write") || n.contains("patch") { return TipoFerramenta::Arquivo; }
    if n.contains("web") || n == "codesearch" || n == "code_search" { return TipoFerramenta::BuscaWeb; }
    if n.contains("glob") || n.contains("grep") || n.contains("search") || n.contains("lsp") {
        return TipoFerramenta::BuscaArquivo;
    }
    TipoFerramenta::Dinamica
}

fn numero(v: &Value, chaves: &[&str]) -> Option<i64> {
    let obj = v.as_object()?;
    for chave in chaves {
        if let Some(n) = obj.get(*chave).and_then(|x| x.as_i64().or_else(|| x.as_f64().filter(|f| f.is_finite()).map(|f| f as i64))) {
            return Some(n);
        }
    }
    None
}

/// O shell do OpenCode "conclui" mesmo quando o processo sai com código diferente de zero.
pub fn comando_falhou(nome: &str, estado: &Value) -> bool {
    if tipo_da_ferramenta(nome) != TipoFerramenta::Comando { return false; }
    let meta = estado.get("metadata").unwrap_or(estado);
    numero(meta, &["exit", "exitCode"]).is_some_and(|c| c != 0)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn shell_com_saida_diferente_de_zero_falha() {
        let estado = serde_json::json!({"status":"completed","metadata":{"exit":1},"input":{"command":"false"}});
        assert!(comando_falhou("bash", &estado));
        assert!(!comando_falhou("bash", &serde_json::json!({"metadata":{"exit":0}})));
        assert!(!comando_falhou("write", &estado));
    }

}
