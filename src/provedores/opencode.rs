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
    fn uso_de_mensagem_assistente() {
        let json = r#"{"role":"assistant","id":"m1","sessionID":"s1","modelID":"big-pickle-free","providerID":"opencode","time":{"created":1780000000000},"tokens":{"input":100,"output":20,"reasoning":5,"cache":{"read":3,"write":1}},"cost":0}"#;
        let r = registro_de_uso(json, None, None, None).unwrap();
        assert_eq!(r.modelo, "big-pickle-free");
        assert_eq!(r.custo_usd, Some(0.0));
        assert_eq!(r.saida, 25);
        assert_eq!(r.chave.as_deref(), Some("opencode:m1"));
        assert!(registro_de_uso(r#"{"role":"user","modelID":"x","time":{"created":1},"tokens":{"input":1}}"#, None, None, None).is_none());
    }

    #[test]
    fn modelo_go_ganha_prefixo_de_preco() {
        let json = r#"{"model":{"id":"kimi","providerID":"opencode-go"},"time":{"created":10},"tokens":{"input":1,"output":1},"cost":0}"#;
        let r = registro_de_uso(json, Some("a"), None, None).unwrap();
        assert_eq!(r.modelo_preco.as_deref(), Some("opencode_go/kimi"));
        assert!(r.custo_usd.is_none());
    }

    #[test]
    fn shell_com_saida_diferente_de_zero_falha() {
        let estado = serde_json::json!({"status":"completed","metadata":{"exit":1},"input":{"command":"false"}});
        assert!(comando_falhou("bash", &estado));
        assert!(!comando_falhou("bash", &serde_json::json!({"metadata":{"exit":0}})));
        assert!(!comando_falhou("write", &estado));
    }

    #[test]
    fn edicao_preserva_string_vazia() {
        let entrada = serde_json::json!({"filePath":"src/index.ts","oldString":"old\n","newString":"","newText":"fallback"});
        assert_eq!(conteudo_de_arquivo(&entrada), (Some("old\n".into()), Some(String::new())));
        assert_eq!(nome_de_arquivo(&entrada, "edit"), "src/index.ts");
        let vazio = serde_json::json!({"content":""});
        assert_eq!(conteudo_de_arquivo(&vazio).1.as_deref(), Some(""));
    }

    #[test]
    fn leitura_tira_o_envelope() {
        let bruto = "<path>/tmp/a.rs</path>\n<type>file</type>\n<content>\n1|fn main() {}\n</content>\nleia com cuidado";
        assert_eq!(saida_de_leitura(bruto), "1|fn main() {}\nleia com cuidado");
        assert_eq!(saida_de_leitura("texto cru"), "texto cru");
        assert_eq!(preview(&"a".repeat(8_001)).len(), 8_000);
    }
}
