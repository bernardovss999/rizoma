//! Idiomas e listas do cliente do T3:
//! - `packages/client-runtime/src/locales.ts` (nome nativo do idioma e escolha do catálogo);
//! - `packages/client-runtime/src/listFormat.ts` (lista "A, B e C" no idioma).

pub const SYSTEM_LANGUAGE: &str = "system";

const NOMES_NATIVOS: &[(&str, &str)] = &[
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("fr", "Français"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("pt-BR", "Português (Brasil)"),
    ("ru", "Русский"),
    ("sv", "Svenska"),
    ("zh", "中文（简体）"),
];

/// Mostrado no próprio idioma, para o usuário achar o seu de qualquer interface.
pub fn native_language_name(locale: &str) -> String {
    NOMES_NATIVOS.iter().find(|(k, _)| *k == locale).map(|(_, v)| v.to_string()).unwrap_or_else(|| locale.to_string())
}

fn chines_tradicional(normalizado: &str) -> bool {
    // /^zh[-_](hant|tw|hk|mo)\b/
    let Some(resto) = normalizado.strip_prefix("zh-").or_else(|| normalizado.strip_prefix("zh_")) else {
        return false;
    };
    ["hant", "tw", "hk", "mo"].iter().any(|p| {
        resto.starts_with(p) && resto[p.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_')
    })
}

fn casa_suportado<'a>(tag: &str, suportados: &'a [&'a str]) -> Option<&'a str> {
    let normalizado = tag.trim().to_lowercase();
    let idioma = normalizado.split(['-', '_']).next().unwrap_or("");
    let exato = suportados.iter().copied().find(|l| l.to_lowercase() == normalizado);
    if exato.is_some() || chines_tradicional(&normalizado) {
        return exato;
    }
    suportados.iter().copied().find(|l| l.to_lowercase() == idioma)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscolhaDeIdioma {
    pub catalog_locale: String,
    pub formatting_locale: String,
}

/// Mantém a tag do sistema para formatos regionais, carregando um catálogo suportado.
pub fn resolve_locale_selection(idioma: &str, do_sistema: &[&str], suportados: &[&str], reserva: &str) -> EscolhaDeIdioma {
    if suportados.contains(&idioma) {
        return EscolhaDeIdioma { catalog_locale: idioma.into(), formatting_locale: idioma.into() };
    }
    for tag in do_sistema {
        if let Some(m) = casa_suportado(tag, suportados) {
            return EscolhaDeIdioma { catalog_locale: m.into(), formatting_locale: tag.trim().replace('_', "-") };
        }
    }
    EscolhaDeIdioma { catalog_locale: reserva.into(), formatting_locale: reserva.into() }
}

/// Ajuste salvo para o idioma ativo; "system" e valores desconhecidos seguem o sistema.
pub fn resolve_locale(idioma: &str, do_sistema: &[&str], suportados: &[&str], reserva: &str) -> String {
    resolve_locale_selection(idioma, do_sistema, suportados, reserva).catalog_locale
}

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
