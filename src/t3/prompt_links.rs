//! Links de prompt: um link abre o Rizoma com um rascunho pronto, sem enviar nada.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Origem: `docs/user/prompt-links.md` (parâmetros `prompt`, `repo`, `provider`, `model` e `pr`; o prompt tem no
//! máximo 8.000 caracteres e é obrigatório, menos nos links de pull request). O formato do Rizoma é
//! `rizoma://novo?prompt=...`; os links `https://app.t3.codes/new?...` também são aceitos.

/// O maior prompt aceito num link, em caracteres.
pub const MAX_PROMPT: usize = 8000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PromptLink {
    pub prompt: String,
    /// `dono/nome`.
    pub repo: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    /// `dono/nome/123`.
    pub pr: Option<String>,
}

fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~')
}

/// Codifica para URL (o `encodeURIComponent`): tudo que não é letra, número ou `-_.~` vira `%XX` em UTF-8.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        if is_unreserved(byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Decodifica `%XX` (UTF-8) e `+` como espaço. Sequência inválida devolve `None`.
pub fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = text.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

fn strip_github(raw: &str) -> &str {
    ["https://github.com/", "http://github.com/", "github.com/"].iter().find_map(|p| raw.strip_prefix(p)).unwrap_or(raw)
}

/// `dono/nome` a partir de `dono/nome` ou de uma URL do GitHub.
fn normalize_repo(raw: &str) -> Option<String> {
    let raw = raw.trim().trim_end_matches('/');
    let raw = raw.strip_suffix(".git").unwrap_or(raw);
    let mut parts = strip_github(raw).split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let valid = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (valid(owner) && valid(name) && parts.next().is_none()).then(|| format!("{owner}/{name}"))
}

/// `dono/nome/123` a partir dessa forma ou de `https://github.com/dono/nome/pull/123`.
fn normalize_pr(raw: &str) -> Option<String> {
    let raw = raw.trim().trim_end_matches('/');
    let parts: Vec<&str> = strip_github(raw).split('/').collect();
    let (owner, name, number) = match parts.as_slice() {
        [owner, name, "pull", number] | [owner, name, number] => (*owner, *name, *number),
        _ => return None,
    };
    let repo = normalize_repo(&format!("{owner}/{name}"))?;
    let number: u64 = number.parse().ok().filter(|n| *n > 0)?;
    Some(format!("{repo}/{number}"))
}

fn is_slug(text: &str) -> bool {
    !text.is_empty() && text.len() <= 80 && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/'))
}

/// Lê um link de prompt. `None` se não for um link nosso, se faltar o prompt (fora os de PR) ou se passar de
/// 8.000 caracteres. Parâmetros inválidos (`repo`, `provider`, `pr`) são ignorados, e não derrubam o link.
pub fn parse(link: &str) -> Option<PromptLink> {
    let link = link.trim();
    let rest = ["rizoma://novo", "https://app.t3.codes/new", "https://t3.codes/new"]
        .iter()
        .find_map(|prefix| link.strip_prefix(prefix))?;
    let query = match rest.strip_prefix('?') {
        Some(query) => query,
        None if rest.is_empty() => "",
        None => return None,
    };
    let query = query.split('#').next().unwrap_or("");
    let mut out = PromptLink::default();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = decode(value)?;
        match key {
            "prompt" => out.prompt = value,
            "repo" => out.repo = normalize_repo(&value),
            "provider" => out.provider = Some(value.trim().to_lowercase()).filter(|p| is_slug(p)),
            "model" => out.model = Some(value.trim().to_owned()).filter(|m| is_slug(m)),
            "pr" => out.pr = normalize_pr(&value),
            _ => {}
        }
    }
    if out.prompt.chars().count() > MAX_PROMPT || (out.prompt.trim().is_empty() && out.pr.is_none()) {
        return None;
    }
    Some(out)
}

/// O link para o rascunho. `None` se o prompt estiver vazio ou for longo demais.
pub fn build(link: &PromptLink) -> Option<String> {
    if link.prompt.trim().is_empty() || link.prompt.chars().count() > MAX_PROMPT {
        return None;
    }
    let mut out = format!("rizoma://novo?prompt={}", encode(&link.prompt));
    for (key, value) in [("repo", &link.repo), ("provider", &link.provider), ("model", &link.model), ("pr", &link.pr)] {
        if let Some(value) = value {
            out.push_str(&format!("&{key}={}", encode(value)));
        }
    }
    Some(out)
}

/// O texto que vai para o compositor: o prompt e, num link de pull request, a referência ao PR antes dele.
pub fn composer_text(link: &PromptLink) -> String {
    match &link.pr {
        Some(pr) => {
            let (repo, number) = pr.rsplit_once('/').unwrap_or((pr, ""));
            let head = format!("Pull request: https://github.com/{repo}/pull/{number}");
            if link.prompt.trim().is_empty() { head } else { format!("{head}\n\n{}", link.prompt) }
        }
        None => link.prompt.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_e_volta_com_acento_e_quebra_de_linha() {
        let link = PromptLink { prompt: "Corrija o botão\nde envio & teste 100%".into(), repo: Some("sett/site".into()), provider: Some("codex".into()), model: Some("gpt-5.5".into()), pr: None };
        let url = build(&link).unwrap();
        assert!(url.starts_with("rizoma://novo?prompt=Corrija%20o%20bot%C3%A3o%0Ade"));
        assert_eq!(parse(&url), Some(link));
    }

    #[test]
    fn aceita_os_links_do_t3_e_o_mais_como_espaco() {
        let link = parse("https://app.t3.codes/new?prompt=Rate+my%20swearing").unwrap();
        assert_eq!(link.prompt, "Rate my swearing");
        let pr = parse("https://app.t3.codes/new?pr=owner/name/123&prompt=Fix%20the%20failing%20check").unwrap();
        assert_eq!(pr.pr.as_deref(), Some("owner/name/123"));
        assert_eq!(composer_text(&pr), "Pull request: https://github.com/owner/name/pull/123\n\nFix the failing check");
    }

    #[test]
    fn exige_prompt_menos_no_link_de_pr_e_respeita_o_limite() {
        assert_eq!(parse("rizoma://novo"), None);
        assert_eq!(parse("rizoma://novo?repo=a/b"), None);
        assert!(parse("rizoma://novo?pr=https%3A%2F%2Fgithub.com%2Fa%2Fb%2Fpull%2F7").is_some());
        let longo = format!("rizoma://novo?prompt={}", "a".repeat(MAX_PROMPT + 1));
        assert_eq!(parse(&longo), None);
        assert!(parse(&format!("rizoma://novo?prompt={}", "a".repeat(MAX_PROMPT))).is_some());
        assert_eq!(build(&PromptLink { prompt: "x".repeat(MAX_PROMPT + 1), ..Default::default() }), None);
    }

    #[test]
    fn repo_e_provedor_invalidos_sao_ignorados_e_texto_comum_nao_e_link() {
        let link = parse("rizoma://novo?prompt=oi&repo=nao%20e%20repo&provider=Co%20dex&model=x").unwrap();
        assert_eq!((link.repo, link.provider), (None, None));
        assert_eq!(link.model.as_deref(), Some("x"));
        let url = parse("rizoma://novo?prompt=oi&repo=https%3A%2F%2Fgithub.com%2Fsett%2Fsite.git").unwrap();
        assert_eq!(url.repo.as_deref(), Some("sett/site"));
        assert_eq!(parse("corrija o bug"), None);
        assert_eq!(parse("rizoma://novoutro?prompt=oi"), None);
        assert_eq!(parse("rizoma://novo?prompt=%ZZ"), None);
    }
}
