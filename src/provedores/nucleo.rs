//! Pedaços puros de `packages/provider-core`: nome curto do modelo, falha do provedor,
//! texto de stream e título de subagente.

pub const TAMANHO_MAXIMO_MENSAGEM_FALHA: usize = 4_096;
const TAMANHO_MAXIMO_CODIGO_FALHA: usize = 128;
const MENSAGEM_PADRAO: &str = "O turno do provedor falhou.";
const MENSAGEM_413: &str = "O pedido desta conversa é grande demais para o provedor (HTTP 413), então tentar de novo falha do mesmo jeito. Comece uma sessão nova com /clear, ou continue numa conversa nova.";
const MENSAGEM_ORCAMENTO: &str = "O pedido deixa pouco contexto para passar a conversa a outro provedor. Encurte o pedido ou use um modelo com mais contexto; o pedido atual não foi cortado.";
const MENSAGEM_FUNDO: &str = "O provedor de destino ainda tem trabalho em segundo plano. Espere terminar ou pare antes de tentar de novo a passagem.";

const PREFIXOS_FAMILIA: &[&str] = &["Claude ", "GPT-", "GPT ", "Gemini ", "Muse ", "Grok "];
const PALAVRAS_VARIANTE: &[&str] = &[
    "pro", "flash", "mini", "max", "lite", "nano", "ultra", "plus", "fast", "turbo", "preview",
    "latest", "thinking", "reasoning", "build", "code", "image", "vision", "audio", "live",
    "custom", "tools", "exp", "experimental", "chat", "tts", "stt", "non", "transcribe",
];

/// Nome curto do modelo, como `modelShortName` do T3. `None` quando o nome já é o curto.
pub fn nome_curto_do_modelo(nome: &str, familias_nativas: &[&str]) -> Option<String> {
    let sem_prefixo = tira_prefixo_de_fornecedor(nome);
    let curto = sem_familia(&sem_prefixo, familias_nativas)
        .or_else(|| if nomeia_modelo(&sem_prefixo) { Some(sem_prefixo) } else { None })
        .unwrap_or_else(|| nome.to_string());
    if curto == nome { None } else { Some(curto) }
}

fn tira_prefixo_de_fornecedor(nome: &str) -> String {
    let chars: Vec<char> = nome.chars().collect();
    if chars.first().is_some_and(|c| c.is_ascii_uppercase()) {
        if let Some(pos) = nome.find(": ") {
            let prefixo = &nome[..pos];
            if prefixo.chars().count() <= 25 && nome[pos + 2..].chars().next().is_some_and(|c| !c.is_whitespace()) {
                return nome[pos + 2..].to_string();
            }
        }
    }
    nome.to_string()
}

fn sem_familia(nome: &str, familias_nativas: &[&str]) -> Option<String> {
    let prefixo = PREFIXOS_FAMILIA.iter().find(|p| nome.starts_with(*p))?;
    let resto = nome[prefixo.len()..].trim();
    let manter = if familias_nativas.contains(prefixo) {
        !palavras_nao_versao(resto).is_empty()
    } else {
        nomeia_modelo(resto)
    };
    if !manter { return None; }
    let texto = if resto.contains(char::is_whitespace) { resto.to_string() } else { resto.replace('-', " ") };
    Some(texto)
}

fn palavras_nao_versao(texto: &str) -> Vec<String> {
    let mut limpo = String::new();
    let mut dentro = false;
    for c in texto.chars() {
        if c == '(' { dentro = true; continue; }
        if c == ')' { dentro = false; limpo.push(' '); continue; }
        if !dentro { limpo.push(c); }
    }
    limpo.split(|c: char| c.is_whitespace() || c == '-')
        .filter(|w| !w.is_empty() && !parece_versao(w))
        .map(|w| w.to_string())
        .collect()
}

fn parece_versao(palavra: &str) -> bool {
    let p = palavra.strip_prefix(['v', 'V']).unwrap_or(palavra);
    let mut viu_digito = false;
    let mut parte = String::new();
    let mut partes = Vec::new();
    for c in p.chars() {
        if c == '.' {
            if parte.is_empty() { return false; }
            partes.push(std::mem::take(&mut parte));
        } else {
            parte.push(c);
        }
    }
    if !parte.is_empty() { partes.push(parte); }
    if partes.is_empty() { return false; }
    for (i, parte) in partes.iter().enumerate() {
        let mut chars = parte.chars();
        let mut tem = false;
        for c in chars.by_ref() {
            if c.is_ascii_digit() { tem = true; viu_digito = true; continue; }
            if i == partes.len() - 1 && c.is_ascii_alphabetic() && chars.next().is_none() && tem {
                return viu_digito;
            }
            return false;
        }
        if !tem { return false; }
    }
    viu_digito
}

fn nomeia_modelo(texto: &str) -> bool {
    palavras_nao_versao(texto).iter().any(|w| !PALAVRAS_VARIANTE.iter().any(|v| v.eq_ignore_ascii_case(w)))
}

#[derive(Clone, Debug, PartialEq)]
pub struct FalhaProvedor {
    pub classe: String,
    pub mensagem: String,
    pub codigo: Option<String>,
    pub repetivel: Option<bool>,
}

/// Mensagem segura para a timeline, como `makeProviderFailure`.
pub fn falha_do_provedor(mensagem: Option<&str>, codigo: Option<&str>, classe: &str, repetivel: Option<bool>) -> FalhaProvedor {
    let grande = mensagem.is_some_and(pedido_grande_demais);
    let bruta = if grande {
        MENSAGEM_413.to_string()
    } else {
        mensagem.map(|m| m.to_string()).unwrap_or_else(|| MENSAGEM_PADRAO.to_string())
    };
    let mensagem = limita_texto(&bruta, TAMANHO_MAXIMO_MENSAGEM_FALHA);
    let codigo = codigo.map(|c| limita_texto(c, TAMANHO_MAXIMO_CODIGO_FALHA)).filter(|c| !c.is_empty());
    FalhaProvedor {
        classe: classe.to_string(),
        mensagem: if mensagem.is_empty() { MENSAGEM_PADRAO.into() } else { mensagem },
        codigo,
        repetivel: if grande { Some(false) } else { repetivel },
    }
}

/// Causa com `_tag` do T3. Texto arbitrário do provedor não aparece.
pub fn mensagem_conhecida(causa: &serde_json::Value) -> Option<String> {
    let mut atual = causa;
    for _ in 0..16 {
        let tag = atual.get("_tag").and_then(|t| t.as_str())?;
        match tag {
            "ContextHandoffBudgetError" => return Some(MENSAGEM_ORCAMENTO.into()),
            "ContextHandoffBackgroundWorkError" => return Some(MENSAGEM_FUNDO.into()),
            "AcpRequestError" if atual.get("code").and_then(|c| c.as_i64()) == Some(-32000) => {
                return Some("O provedor precisa que você entre na conta. Entre pelos ajustes do provedor ou pelo CLI dele e tente o turno de novo.".into());
            }
            "ProviderAdapterTurnStartError" | "ProviderAdapterEventStreamError"
            | "ProviderAdapterOpenSessionError" | "ProviderAdapterResumeThreadError" => {
                atual = atual.get("cause").unwrap_or(&serde_json::Value::Null);
                continue;
            }
            _ => return None,
        }
    }
    None
}

fn pedido_grande_demais(mensagem: &str) -> bool {
    let t = mensagem.trim_start();
    let depois = t
        .strip_prefix("API Error").or_else(|| t.strip_prefix("Error"))
        .or_else(|| t.strip_prefix("HTTP")).or_else(|| t.strip_prefix("status"))
        .map(|r| r.trim_start_matches([':', ' ']))
        .unwrap_or(t);
    let depois = depois.trim_start();
    if depois.starts_with("413") {
        let resto = &depois[3..];
        if resto.is_empty() || !resto.chars().next().unwrap().is_ascii_alphanumeric() {
            return true;
        }
    }
    let lower_words = ["Request Entity Too Large", "Payload Too Large", "Content Too Large"];
    lower_words.iter().any(|p| mensagem.contains(p))
}

fn limita_texto(valor: &str, maximo: usize) -> String {
    let limpo = redige_texto_de_falha(valor);
    let unidades: Vec<u16> = limpo.encode_utf16().collect();
    if unidades.len() <= maximo { return limpo; }
    let mut fim = maximo.saturating_sub(1);
    if fim > 0 && (0xD800..=0xDBFF).contains(&unidades[fim - 1]) {
        fim -= 1;
    }
    let mut texto = String::from_utf16_lossy(&unidades[..fim]);
    texto.push('…');
    texto
}

fn redige_texto_de_falha(valor: &str) -> String {
    let mut sem_controle = String::new();
    for c in valor.chars() {
        let cp = c as u32;
        sem_controle.push(if cp <= 0x08 || (0x0b..=0x0c).contains(&cp) || (0x0e..=0x1f).contains(&cp) || cp == 0x7f { ' ' } else { c });
    }
    let mut texto = redige_urls(&sem_controle);
    texto = redige_esquema_auth(&texto);
    texto = redige_segredos_json(&texto);
    texto = redige_pares_segredo(&texto);
    texto = redige_chaves_sk(&texto);
    texto.trim().to_string()
}

fn redige_urls(texto: &str) -> String {
    let mut saida = String::new();
    let bytes = texto.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let resto = &texto[i..];
        let achou = resto.find("https://").or_else(|| resto.find("http://"));
        let Some(rel) = achou else { saida.push_str(resto); break; };
        let absoluto = i + rel;
        if absoluto > 0 && texto[..absoluto].chars().last().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            saida.push_str(&texto[i..absoluto + 1]);
            i = absoluto + 1;
            continue;
        }
        saida.push_str(&texto[i..absoluto]);
        let inicio = absoluto;
        let mut fim = inicio;
        for (n, c) in texto[inicio..].char_indices() {
            if c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'') { break; }
            fim = inicio + n + c.len_utf8();
        }
        let mut url = &texto[inicio..fim];
        let mut cauda = String::new();
        while url.ends_with([')', ',', '.', ';', '!', '?']) {
            cauda.insert(0, url.chars().last().unwrap());
            url = &url[..url.len() - 1];
        }
        saida.push_str(&url_sem_segredo(url));
        saida.push_str(&cauda);
        i = fim;
    }
    saida
}

fn url_sem_segredo(url: &str) -> String {
    let (esquema, resto) = if let Some(r) = url.strip_prefix("https://") {
        ("https", r)
    } else if let Some(r) = url.strip_prefix("http://") {
        ("http", r)
    } else {
        return "[REDACTED_URL]".into();
    };
    let sem_user = resto.split_once('@').map(|(_, h)| h).unwrap_or(resto);
    let host_caminho = sem_user.split(['?', '#']).next().unwrap_or(sem_user);
    if host_caminho.is_empty() { return "[REDACTED_URL]".into(); }
    let mut limpo = format!("{esquema}://{host_caminho}");
    if !limpo.ends_with('/') && url.trim_end_matches(['.', ',', ';']).ends_with('/') {
        limpo.push('/');
    }
    limpo
}

fn redige_esquema_auth(texto: &str) -> String {
    let mut saida = String::new();
    let lower = texto.to_ascii_lowercase();
    let mut i = 0;
    let chars: Vec<(usize, char)> = texto.char_indices().collect();
    while i < chars.len() {
        let (byte, _) = chars[i];
        let resto = &lower[byte..];
        let esquema = if resto.starts_with("bearer") { "bearer" } else if resto.starts_with("basic") { "basic" } else { "" };
        let borda = byte == 0 || !texto[..byte].chars().last().unwrap().is_ascii_alphanumeric();
        if !esquema.is_empty() && borda {
            let depois = byte + esquema.len();
            if texto[depois..].starts_with(|c: char| c.is_whitespace()) {
                let token_ini = depois + texto[depois..].chars().next().unwrap().len_utf8();
                let mut token_fim = token_ini;
                for c in texto[token_ini..].chars() {
                    if c.is_whitespace() || matches!(c, ',' | ';') { break; }
                    token_fim += c.len_utf8();
                }
                if token_fim > token_ini {
                    let original = &texto[byte..byte + esquema.len()];
                    saida.push_str(original);
                    saida.push(' ');
                    saida.push_str("[REDACTED]");
                    i = chars.iter().position(|(b, _)| *b >= token_fim).unwrap_or(chars.len());
                    continue;
                }
            }
        }
        saida.push(chars[i].1);
        i += 1;
    }
    saida
}

fn palavra_de_credencial(chave: &str) -> bool {
    let n = chave.to_ascii_lowercase().replace('-', "_");
    const TRECHOS: &[&str] = &["access_token", "accesstoken", "api_key", "apikey", "authorization", "credential", "password", "secret", "token"];
    TRECHOS.iter().any(|t| n.ends_with(t) || n.contains(&format!("{t}_")) && false || n.ends_with(t))
        || ["access_token", "accesstoken", "api_key", "apikey", "authorization", "credential", "password", "secret", "token"]
            .iter().any(|t| n == *t || n.ends_with(&format!("_{t}")) || n.ends_with(t))
}

fn redige_segredos_json(texto: &str) -> String {
    let mut saida = String::new();
    let chars: Vec<char> = texto.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '"' || chars[i] == '\'' {
            let aspa = chars[i];
            if let Some(fim) = chars[i + 1..].iter().position(|c| *c == aspa) {
                let chave: String = chars[i + 1..i + 1 + fim].iter().collect();
                let depois = i + 1 + fim + 1;
                let mut j = depois;
                while j < chars.len() && chars[j].is_whitespace() { j += 1; }
                if j < chars.len() && chars[j] == ':' {
                    j += 1;
                    while j < chars.len() && chars[j].is_whitespace() { j += 1; }
                    if j < chars.len() && (chars[j] == '"' || chars[j] == '\'') && palavra_de_credencial(&chave) {
                        let fecha = chars[j];
                        saida.extend(chars[i..=j].iter());
                        saida.push_str("[REDACTED]");
                        let mut k = j + 1;
                        while k < chars.len() && chars[k] != fecha { k += 1; }
                        if k < chars.len() { saida.push(fecha); i = k + 1; continue; }
                    }
                }
            }
        }
        saida.push(chars[i]);
        i += 1;
    }
    saida
}

fn redige_pares_segredo(texto: &str) -> String {
    let mut saida = String::new();
    let chars: Vec<char> = texto.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let borda = i == 0 || (!chars[i - 1].is_ascii_alphanumeric() && chars[i - 1] != '-' && chars[i - 1] != '_');
        if borda {
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '-' || chars[j] == '_') {
                j += 1;
            }
            if j > i {
                let chave: String = chars[i..j].iter().collect();
                let mut k = j;
                while k < chars.len() && chars[k].is_whitespace() {
                    k += 1;
                }
                if k < chars.len() && (chars[k] == ':' || chars[k] == '=') && palavra_de_credencial(&chave) {
                    let sep = chars[k];
                    let espaco_antes = k > j;
                    k += 1;
                    let espaco_depois = k < chars.len() && chars[k].is_whitespace();
                    while k < chars.len() && chars[k].is_whitespace() {
                        k += 1;
                    }
                    saida.push_str(&chave);
                    if espaco_antes {
                        saida.push(' ');
                    }
                    saida.push(sep);
                    if espaco_depois {
                        saida.push(' ');
                    }
                    saida.push_str("[REDACTED]");
                    let mut f = k;
                    if f < chars.len() && (chars[f] == '"' || chars[f] == '\'') {
                        let q = chars[f];
                        f += 1;
                        while f < chars.len() && chars[f] != q {
                            f += 1;
                        }
                        if f < chars.len() {
                            f += 1;
                        }
                    } else {
                        while f < chars.len() && !chars[f].is_whitespace() && chars[f] != ',' && chars[f] != ';' {
                            f += 1;
                        }
                    }
                    i = f;
                    continue;
                }
            }
        }
        saida.push(chars[i]);
        i += 1;
    }
    saida
}

fn redige_chaves_sk(texto: &str) -> String {
    let mut saida = String::new();
    let chars: Vec<char> = texto.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i..].starts_with(&['s', 'k', '-']) && (i == 0 || !chars[i - 1].is_ascii_alphanumeric()) {
            let mut j = i + 3;
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_' || chars[j] == '-') { j += 1; }
            if j - (i + 3) >= 16 {
                saida.push_str("[REDACTED]");
                i = j;
                continue;
            }
        }
        saida.push(chars[i]);
        i += 1;
    }
    saida
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextoColetado {
    pub texto: String,
    pub truncado: bool,
    pub bytes: usize,
    pub utf8_invalido: bool,
}

/// Junta pedaços de bytes como `collectUint8StreamText`, sem matar o processo ao truncar.
pub fn coletar_texto(pedacos: &[Vec<u8>], max_bytes: Option<usize>, marca: Option<&str>) -> TextoColetado {
    let maximo = max_bytes.unwrap_or(usize::MAX);
    let mut guardados = Vec::new();
    let mut bytes = 0usize;
    let mut truncado = false;
    for pedaco in pedacos {
        if truncado { break; }
        if maximo <= bytes { truncado = true; break; }
        let resta = maximo - bytes;
        if pedaco.len() > resta {
            guardados.extend_from_slice(&pedaco[..resta]);
            bytes += resta;
            truncado = true;
        } else {
            guardados.extend_from_slice(pedaco);
            bytes += pedaco.len();
        }
    }
    let (texto, invalido) = decodifica_utf8(&guardados);
    let marca = marca.unwrap_or("");
    TextoColetado {
        texto: if truncado && !marca.is_empty() { format!("{texto}{marca}") } else { texto },
        truncado,
        bytes,
        utf8_invalido: invalido,
    }
}

fn decodifica_utf8(bytes: &[u8]) -> (String, bool) {
    match std::str::from_utf8(bytes) {
        Ok(t) => (t.to_string(), false),
        Err(_) => (String::from_utf8_lossy(bytes).into_owned(), true),
    }
}

/// Título da thread filha, como `subagentThreadTitle`.
pub fn titulo_de_subagente(titulo_pai: &str, titulo: Option<&str>, pedido: &str, ordem: u32) -> String {
    let detalhe = titulo.map(str::trim).filter(|t| !t.is_empty())
        .or_else(|| { let t = pedido.trim(); if t.is_empty() { None } else { Some(t) } });
    let Some(detalhe) = detalhe else {
        return format!("{titulo_pai} subagente {ordem}");
    };
    let unidades: Vec<u16> = detalhe.encode_utf16().collect();
    if unidades.len() <= 72 { return detalhe.to_string(); }
    let mut fim = 69usize;
    if fim > 0 && (0xD800..=0xDBFF).contains(&unidades[fim - 1]) && unidades.get(fim).is_some_and(|c| (0xDC00..=0xDFFF).contains(c)) {
        fim -= 1;
    }
    format!("{}...", String::from_utf16_lossy(&unidades[..fim]))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_curto_como_no_t3() {
        let casos = [
            ("Claude Opus 5.5", &["Claude "][..], Some("Opus 5.5")),
            ("GPT-6.1-Sol", &["GPT-"][..], Some("6.1 Sol")),
            ("GPT 6.0 Astra", &["GPT-", "GPT "][..], Some("6.0 Astra")),
            ("Grok 4 Pro", &[][..], None),
            ("Claude Opus 5.5", &[][..], Some("Opus 5.5")),
            ("NVIDIA: Nemotron 3 Super", &[][..], Some("Nemotron 3 Super")),
            ("GPT-5.5", &["GPT-"][..], None),
            ("Gemini 3.1 Pro", &["Gemini "][..], Some("3.1 Pro")),
        ];
        for (nome, familias, esperado) in casos {
            assert_eq!(nome_curto_do_modelo(nome, familias).as_deref(), esperado, "{nome}");
        }
    }

    #[test]
    fn redige_credenciais_e_urls() {
        let falha = falha_do_provedor(
            Some("request failed: Authorization: Bearer bearer-secret https://user:pass@example.test/path?access_token=url-secret#fragment {\"token\":\"json-secret\"} api_key=key-secret sk-abcdefghijklmnop"),
            Some("provider_rejected"),
            "provider_error",
            None,
        );
        assert_eq!(falha.classe, "provider_error");
        assert_eq!(falha.codigo.as_deref(), Some("provider_rejected"));
        assert!(falha.mensagem.contains("[REDACTED]"));
        assert!(falha.mensagem.contains("https://example.test/path"), "{}", falha.mensagem);
        for segredo in ["bearer-secret", "user:pass", "url-secret", "json-secret", "key-secret", "sk-abcdefghijklmnop"] {
            assert!(!falha.mensagem.contains(segredo), "{segredo} em {}", falha.mensagem);
        }
    }

    #[test]
    fn redige_chaves_que_terminam_em_palavra_de_credencial() {
        let falha = falha_do_provedor(
            Some("oauth refresh failed: client_secret=client-value refresh_token=refresh-value {\"client_secret\":\"json-value\"} clientSecret: camel-value X-Auth-Token: header-value max_tokens=4096"),
            Some("{\"refresh_token\":\"code value\"}"),
            "unknown",
            None,
        );
        assert_eq!(falha.codigo.as_deref(), Some("{\"refresh_token\":\"[REDACTED]\"}"));
        assert_eq!(
            falha.mensagem,
            "oauth refresh failed: client_secret=[REDACTED] refresh_token=[REDACTED] {\"client_secret\":\"[REDACTED]\"} clientSecret: [REDACTED] X-Auth-Token: [REDACTED] max_tokens=4096"
        );
    }

    #[test]
    fn pedido_413_nao_repete() {
        for mensagem in [
            "413 <html>\n<head><title>413 Request Entity Too Large</title></head>",
            "unexpected status 413 Payload Too Large: request body exceeds the limit",
            "API Error: 413 {\"type\":\"error\"}",
        ] {
            let falha = falha_do_provedor(Some(mensagem), None, "provider_error", Some(true));
            assert_eq!(falha.repetivel, Some(false));
            assert_eq!(falha.mensagem, MENSAGEM_413);
        }
        for mensagem in [
            "Request too large for gpt-4o on tokens per min (TPM): Limit 30000, Requested 41300.",
            "Rate limited after 413 requests.",
            "Tool result content too large to return.",
        ] {
            let falha = falha_do_provedor(Some(mensagem), None, "unknown", Some(true));
            assert_eq!(falha.mensagem, mensagem);
            assert_eq!(falha.repetivel, Some(true));
        }
    }

    #[test]
    fn nao_parte_surrogate_no_corte() {
        let mut mensagem = "a".repeat(TAMANHO_MAXIMO_MENSAGEM_FALHA - 2);
        mensagem.push('🚀');
        mensagem.push_str("tail");
        let falha = falha_do_provedor(Some(&mensagem), None, "unknown", None);
        let unidades: Vec<u16> = falha.mensagem.encode_utf16().collect();
        assert_eq!(unidades.len(), TAMANHO_MAXIMO_MENSAGEM_FALHA - 1);
        assert!(falha.mensagem.ends_with('…'));
    }

    #[test]
    fn causa_conhecida_nao_mostra_texto_arbitrario() {
        assert_eq!(
            mensagem_conhecida(&serde_json::json!({"_tag": "ContextHandoffBudgetError"})).as_deref(),
            Some(MENSAGEM_ORCAMENTO)
        );
        assert!(mensagem_conhecida(&serde_json::json!("stderr secreto do provedor")).is_none());
    }

    #[test]
    fn coleta_trunca_por_byte_e_marca_uma_vez() {
        let r = coletar_texto(&[b"abcdef".to_vec(), b"ghij".to_vec()], Some(5), Some("[truncated]"));
        assert_eq!(r, TextoColetado { texto: "abcde[truncated]".into(), truncado: true, bytes: 5, utf8_invalido: false });
    }

    #[test]
    fn utf8_invalido_nao_se_confunde_com_caractere_de_substituicao() {
        let invalido = coletar_texto(&[vec![0x66, 0x80, 0x6f]], None, None);
        assert!(invalido.utf8_invalido);
        assert_eq!(invalido.texto, "f\u{FFFD}o");
        let literal = coletar_texto(&["before\u{FFFD}after".as_bytes().to_vec()], None, None);
        assert!(!literal.utf8_invalido);
        assert_eq!(literal.texto, "before\u{FFFD}after");
    }

    #[test]
    fn titulo_de_subagente_nao_parte_emoji() {
        let longo = format!("{}😀 and more work.", "a".repeat(68));
        assert_eq!(titulo_de_subagente("Pai", None, &longo, 1), format!("{}...", "a".repeat(68)));
        let emoji = format!("{}😀 and more work.", "a".repeat(67));
        assert_eq!(titulo_de_subagente("Pai", None, &emoji, 1), format!("{}😀...", "a".repeat(67)));
        assert_eq!(titulo_de_subagente("Pai", None, "  ", 2), "Pai subagente 2");
    }
}
