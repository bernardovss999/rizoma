//! Âncoras `#titulo` do markdown: o slug de cada título (como o `github-slugger` do t3code).

/// Slug de um título: minúsculas, sem pontuação, espaços viram `-` (acentos ficam, como no GitHub).
pub fn slug(titulo: &str) -> String {
    let mut out = String::new();
    for c in titulo.trim().chars() {
        if c.is_alphanumeric() || c == '_' || c == '-' {
            out.extend(c.to_lowercase());
        } else if c.is_whitespace() {
            out.push('-');
        }
    }
    out
}

/// Slug de um destino de link `#...`; `None` quando o link não é uma âncora interna.
pub fn alvo(url: &str) -> Option<String> {
    let resto = url.strip_prefix('#')?;
    (!resto.is_empty()).then(|| slug(&resto.replace("%20", " ")))
}
