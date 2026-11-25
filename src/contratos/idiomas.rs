//! Idiomas e listas do cliente do T3:
//! - `packages/client-runtime/src/locales.ts` (nome nativo do idioma e escolha do catálogo);
//! - `packages/client-runtime/src/listFormat.ts` (lista "A, B e C" no idioma).

/// "A, B e C" (Intl.ListFormat de conjunção) no idioma pedido.
pub fn format_conjunction_list(itens: &[&str], locale: &str) -> String {
    let idioma = locale.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    let (par, final_) = match idioma.as_str() {
        "pt" => (" e ", " e "),
        "es" => (" y ", " y "),
        "fr" => (" et ", " et "),
        "de" => (" und ", " und "),
        "sv" => (" och ", " och "),
        _ => (" and ", ", and "),
    };
    match itens.len() {
        0 => String::new(),
        1 => itens[0].to_string(),
        2 => format!("{}{}{}", itens[0], par, itens[1]),
        n => format!("{}{}{}", itens[..n - 1].join(", "), final_, itens[n - 1]),
    }
}
