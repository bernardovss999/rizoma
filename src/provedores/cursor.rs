//! Tradução do Cursor (`provider-cursor`): seleção de modelo e falha de transporte.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parametro {
    pub id: String,
    pub valor: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelecaoModelo {
    pub id: String,
    pub parametros: Vec<Parametro>,
}

fn opcao_para_parametro(id: &str) -> &str {
    match id {
        "contextWindow" => "context",
        "fastMode" => "fast",
        _ => id,
    }
}

/// Janela em tokens a partir de `200k` / `1m`, como `cursorContextWindowTokens`.
pub fn janela_de_contexto(valor: &str) -> Option<u64> {
    let t = valor.trim();
    let mut digitos = String::new();
    let mut sufixo = None;
    for c in t.chars() {
        if c.is_ascii_digit() && sufixo.is_none() {
            digitos.push(c);
        } else if sufixo.is_none() && digitos.is_empty() {
            return None;
        } else {
            sufixo = Some(c.to_ascii_lowercase());
            break;
        }
    }
    let n: u64 = digitos.parse().ok()?;
    let fator = match sufixo {
        Some('k') => 1_000,
        Some('m') => 1_000_000,
        _ => return None,
    };
    let tokens = n.checked_mul(fator)?;
    (tokens > 0).then_some(tokens)
}

/// Preenche parâmetros do catálogo e deixa Fast desligado até ser escolhido.
/// `modelo` é o slug. `opcoes` são pares (id, valor) já escolhidos.
/// `padroes` são (id, valor atual do catálogo).
pub fn selecao_de_modelo(modelo: &str, opcoes: &[(&str, &str)], padroes: &[(&str, &str)]) -> SelecaoModelo {
    let mut juntos: Vec<Parametro> = opcoes.iter().map(|(id, valor)| Parametro { id: (*id).to_string(), valor: (*valor).to_string() }).collect();
    for (id, valor) in padroes {
        if juntos.iter().any(|p| p.id == *id) { continue; }
        let valor = if *id == "fastMode" { "false" } else { *valor };
        juntos.push(Parametro { id: (*id).to_string(), valor: valor.to_string() });
    }
    let mut parametros: Vec<Parametro> = juntos.into_iter().map(|p| Parametro {
        id: opcao_para_parametro(&p.id).to_string(),
        valor: if p.id == "fastMode" { bool_para_texto(&p.valor) } else { p.valor },
    }).collect();
    parametros.sort_by(|a, b| a.id.cmp(&b.id));
    SelecaoModelo {
        id: if modelo == "auto" { "default".into() } else { modelo.into() },
        parametros,
    }
}

fn bool_para_texto(valor: &str) -> String {
    match valor {
        "true" | "false" => valor.to_string(),
        _ => valor.to_string(),
    }
}

/// Quando a opção veio como booleano do T3 (`fastMode: true`).
pub fn selecao_com_booleanos(modelo: &str, opcoes: &[(&str, Value)], padroes: &[(&str, &str)]) -> SelecaoModelo {
    let textos: Vec<(String, String)> = opcoes.iter().map(|(id, v)| {
        let texto = match v {
            Value::Bool(b) => b.to_string(),
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        ((*id).to_string(), texto)
    }).collect();
    let refs: Vec<(&str, &str)> = textos.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    selecao_de_modelo(modelo, &refs, padroes)
}

const LINHA_MAXIMA: usize = 4096;

/// Classifica um despejo do CLI do Cursor que é só falha de transporte.
#[derive(Debug, Default)]
pub struct FalhaDeTransporte {
    desqualificada: bool,
    falha: Option<String>,
    linha: String,
}

impl FalhaDeTransporte {
    pub fn empurra(&mut self, texto: &str) {
        let partes: Vec<&str> = texto.split('\n').collect();
        for (indice, parte) in partes.iter().enumerate() {
            if self.desqualificada { return; }
            if indice > 0 {
                self.consome(&self.linha.clone());
                self.linha.clear();
            }
            if self.linha.len() + parte.len() > LINHA_MAXIMA {
                self.desqualificada = true;
                self.falha = None;
                self.linha.clear();
                return;
            }
            self.linha.push_str(parte);
        }
    }

    pub fn falha(&self) -> Option<String> {
        let mut estado_falha = self.falha.clone();
        let mut desqualificada = self.desqualificada;
        consome_linha(&mut desqualificada, &mut estado_falha, &self.linha);
        if desqualificada { None } else { estado_falha }
    }

    fn consome(&mut self, linha: &str) {
        consome_linha(&mut self.desqualificada, &mut self.falha, linha);
    }
}

fn consome_linha(desqualificada: &mut bool, falha: &mut Option<String>, linha: &str) {
    if *desqualificada { return; }
    let texto = linha.trim_end();
    if diagnostico_de_transporte(texto) {
        *falha = Some(texto.to_string());
        return;
    }
    let stack = falha.is_some() && linha.starts_with(char::is_whitespace) && texto.trim_start().starts_with("at ");
    if !texto.trim().is_empty() && !stack {
        *desqualificada = true;
        *falha = None;
    }
}

fn diagnostico_de_transporte(texto: &str) -> bool {
    if texto == "Something went wrong communicating with the server. Please try again." {
        return true;
    }
    let Some(resto) = texto.strip_prefix("Error: ") else { return false; };
    if let Some(msg) = resto.strip_prefix("RetriableError: ") {
        return !msg.starts_with("[internal]");
    }
    if let Some(msg) = resto.strip_prefix("ConnectError: [") {
        return msg.starts_with("unavailable]") || msg.starts_with("aborted]") || msg.starts_with("deadline_exceeded]");
    }
    false
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn selecao_preenche_catalogo_e_deixa_fast_desligado() {
        let padroes = [("effort", "high"), ("fastMode", "true")];
        let s = selecao_de_modelo("grok-4.5", &[], &padroes);
        assert_eq!(s.id, "grok-4.5");
        assert_eq!(s.parametros, vec![
            Parametro { id: "effort".into(), valor: "high".into() },
            Parametro { id: "fast".into(), valor: "false".into() },
        ]);
    }

    #[test]
    fn selecao_mantem_opcoes_explicitas() {
        let s = selecao_com_booleanos(
            "grok-4.5",
            &[("effort", serde_json::json!("low")), ("fastMode", serde_json::json!(true))],
            &[("effort", "high"), ("fastMode", "false")],
        );
        assert_eq!(s.parametros, vec![
            Parametro { id: "effort".into(), valor: "low".into() },
            Parametro { id: "fast".into(), valor: "true".into() },
        ]);
    }

    #[test]
    fn modelo_fora_do_catalogo_nao_manda_parametro() {
        let s = selecao_de_modelo("auto", &[], &[]);
        assert_eq!(s, SelecaoModelo { id: "default".into(), parametros: vec![] });
    }

    #[test]
    fn janela_em_tokens() {
        assert_eq!(janela_de_contexto("200k"), Some(200_000));
        assert_eq!(janela_de_contexto("1m"), Some(1_000_000));
        assert_eq!(janela_de_contexto("grande"), None);
    }

    fn falha_de(pedacos: &[&str]) -> Option<String> {
        let mut r = FalhaDeTransporte::default();
        for p in pedacos { r.empurra(p); }
        r.falha()
    }

    #[test]
    fn reconhece_diagnostico_terminal() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        assert_eq!(falha_de(&[diag]).as_deref(), Some(diag));
        let letras: Vec<String> = diag.chars().map(|c| c.to_string()).collect();
        let refs: Vec<&str> = letras.iter().map(|s| s.as_str()).collect();
        assert_eq!(falha_de(&refs).as_deref(), Some(diag));
        assert_eq!(falha_de(&["Error: ConnectError: [unavailable] transport closed"]).as_deref(), Some("Error: ConnectError: [unavailable] transport closed"));
    }

    #[test]
    fn reconhece_falha_com_stack() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        assert_eq!(falha_de(&["\n", diag, "\n    at send (cli.js:1:2)\n\n"]).as_deref(), Some(diag));
    }

    #[test]
    fn prosa_e_erro_interno_nao_sao_transporte() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        assert!(falha_de(&[&format!("The error was {diag}")]).is_none());
        assert!(falha_de(&["Error: ConnectError: [unauthenticated] sign in"]).is_none());
        assert!(falha_de(&["Error: RetriableError: [internal] Failed to run step, exceeded max retries"]).is_none());
    }

    #[test]
    fn linha_longa_desqualifica() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        let longo = "x".repeat(100_000);
        assert!(falha_de(&["```\n", &longo, "\n", diag]).is_none());
        assert!(falha_de(&[&longo, "\n", diag]).is_none());
    }

    #[test]
    fn saida_nova_apaga_a_falha_anterior() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        let mut r = FalhaDeTransporte::default();
        r.empurra(diag);
        assert_eq!(r.falha().as_deref(), Some(diag));
        r.empurra("\nRecovered successfully.");
        assert!(r.falha().is_none());
    }
}
