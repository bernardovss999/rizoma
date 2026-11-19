//! Tradução dos eventos do OpenCode (`provider-opencode`: ferramentas, uso e saída de comando).

use serde_json::Value;

use crate::sessions::TokenDetails;

const PREVIEW_BUSCA: usize = 8_000;

#[derive(Clone, Debug, PartialEq)]
pub struct RegistroUso {
    pub modelo: String,
    pub modelo_preco: Option<String>,
    pub sessao: String,
    pub instante_ms: f64,
    pub entrada: u64,
    pub cache_lido: u64,
    pub cache_escrito: u64,
    pub saida: u64,
    pub raciocinio: u64,
    pub custo_usd: Option<f64>,
    pub chave: Option<String>,
}

fn objeto(v: &Value) -> Option<&serde_json::Map<String, Value>> {
    v.as_object()
}

fn tokens_positivos(v: &Value) -> u64 {
    v.as_f64().filter(|n| n.is_finite() && *n > 0.0).map(|n| n.trunc() as u64).unwrap_or(0)
}

fn texto(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

/// Uma mensagem de assistente do banco do OpenCode, como `parseOpenCodeMessage`.
pub fn registro_de_uso(fonte: &str, id: Option<&str>, sessao: Option<&str>, instante: Option<f64>) -> Option<RegistroUso> {
    let parsed: Value = serde_json::from_str(fonte).ok()?;
    let mensagem = objeto(&parsed)?;
    if let Some(papel) = mensagem.get("role").and_then(|r| r.as_str()) {
        if papel != "assistant" { return None; }
    }
    let uso = mensagem.get("tokens").and_then(objeto);
    let cache = uso.and_then(|u| u.get("cache")).and_then(objeto);
    let modelo_ref = mensagem.get("model").and_then(objeto);
    let modelo = modelo_ref.and_then(|m| m.get("id").or_else(|| m.get("modelID"))).map(texto).filter(|s| !s.is_empty())
        .or_else(|| mensagem.get("modelID").map(texto).filter(|s| !s.is_empty()))?;
    let provedor = modelo_ref.and_then(|m| m.get("providerID")).map(texto).filter(|s| !s.is_empty())
        .or_else(|| mensagem.get("providerID").map(texto))
        .unwrap_or_default();
    let instante_ms = mensagem.get("time").and_then(|t| t.get("created")).and_then(|c| c.as_f64()).filter(|n| n.is_finite())
        .or(instante.filter(|n| n.is_finite()))?;
    let raciocinio = uso.map(|u| tokens_positivos(u.get("reasoning").unwrap_or(&Value::Null))).unwrap_or(0);
    let entrada = uso.map(|u| tokens_positivos(u.get("input").unwrap_or(&Value::Null))).unwrap_or(0);
    let cache_lido = cache.map(|c| tokens_positivos(c.get("read").unwrap_or(&Value::Null))).unwrap_or(0);
    let cache_escrito = cache.map(|c| tokens_positivos(c.get("write").unwrap_or(&Value::Null))).unwrap_or(0);
    let saida = uso.map(|u| tokens_positivos(u.get("output").unwrap_or(&Value::Null))).unwrap_or(0) + raciocinio;
    if entrada + cache_lido + cache_escrito + saida == 0 { return None; }
    let id = id.filter(|s| !s.is_empty()).map(|s| s.to_string())
        .or_else(|| mensagem.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string()));
    let custo = mensagem.get("cost").and_then(|c| c.as_f64()).filter(|c| c.is_finite());
    let gratis = (provedor == "opencode" || provedor == "opencode-go") && modelo.ends_with("-free");
    let custo_usd = match custo {
        Some(c) if c > 0.0 || (gratis && c == 0.0) => Some(c),
        _ => None,
    };
    let modelo_preco = if provedor == "opencode-go" && !modelo.contains('/') {
        Some(format!("opencode_go/{modelo}"))
    } else {
        None
    };
    Some(RegistroUso {
        modelo,
        modelo_preco,
        sessao: sessao.filter(|s| !s.is_empty()).map(|s| s.to_string())
            .or_else(|| mensagem.get("sessionID").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .unwrap_or_default(),
        instante_ms,
        entrada,
        cache_lido,
        cache_escrito,
        saida,
        raciocinio,
        custo_usd,
        chave: id.map(|id| format!("opencode:{id}")),
    })
}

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

/// Conteúdo exato de edição: string vazia não vira ausência.
pub fn conteudo_de_arquivo(entrada: &Value) -> (Option<String>, Option<String>) {
    let antigo = entrada.get("oldString").or_else(|| entrada.get("oldText")).and_then(|v| v.as_str()).map(|s| s.to_string());
    let novo = entrada.get("newString").or_else(|| entrada.get("content")).or_else(|| entrada.get("newText")).and_then(|v| v.as_str()).map(|s| s.to_string());
    (antigo, novo)
}

pub fn nome_de_arquivo(entrada: &Value, ferramenta: &str) -> String {
    for chave in ["filePath", "path", "file"] {
        if let Some(v) = entrada.get(chave).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
            return v.to_string();
        }
    }
    ferramenta.to_string()
}

/// Envelope `<path>…` do `read` nativo: devolve só o miolo e o sufixo depois da tag.
pub fn saida_de_leitura(saida: &str) -> String {
    let Some(resto) = saida.strip_prefix("<path>") else { return saida.to_string(); };
    let Some(nl) = resto.find('\n') else { return saida.to_string(); };
    let depois = &resto[nl + 1..];
    let (tipo, corpo) = if let Some(c) = depois.strip_prefix("<type>directory</type>\n") {
        ("directory", c)
    } else if let Some(c) = depois.strip_prefix("<type>file</type>\n") {
        ("file", c)
    } else if let Some(c) = depois.strip_prefix("<type>directory</type>\r\n") {
        ("directory", c)
    } else if let Some(c) = depois.strip_prefix("<type>file</type>\r\n") {
        ("file", c)
    } else {
        return saida.to_string();
    };
    let (abre, fecha) = if tipo == "directory" { ("<entries>\n", "\n</entries>") } else { ("<content>\n", "\n</content>") };
    let Some(miolo) = corpo.strip_prefix(abre).or_else(|| corpo.strip_prefix(abre.replace('\n', "\r\n").as_str())) else {
        return saida.to_string();
    };
    if let Some(pos) = miolo.find(fecha) {
        let mut texto = miolo[..pos].to_string();
        texto.push_str(&miolo[pos + fecha.len()..]);
        texto
    } else {
        saida.to_string()
    }
}

pub fn preview(texto: &str) -> String {
    let mut fim = texto.len().min(PREVIEW_BUSCA);
    while !texto.is_char_boundary(fim) { fim -= 1; }
    texto[..fim].to_string()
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
