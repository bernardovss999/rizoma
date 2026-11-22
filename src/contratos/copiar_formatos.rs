//! Os formatos que vão para a área de transferência ao copiar: o texto puro é sempre o valor copiado (um formato
//! extra não o substitui), e o fragmento de contexto do compositor viaja dentro do HTML num atributo
//! `data-t3-context-fragment`, embrulhando o HTML rico de quem chamou ou um `<pre>` com o texto escapado. Colar lê o
//! fragmento de volta, aceitando aspas simples ou duplas.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useCopyToClipboard.ts`
//! (`writeTextToClipboard`) e `packages/shared/src/composerContextClipboard.ts`. O fragmento sozinho também está em
//! `area_transferencia.rs` da g-contratos; na junção, este arquivo fica com `formatos` e pode usar o dela.

pub const MIME_CONTEXTO: &str = "web application/x-t3-context-fragment+json";
const MAX_FRAGMENTO: usize = 16_000_000;
const FOLGA_HTML: usize = 4096;

/// `encodeURIComponent`.
pub fn codificar_uri(texto: &str) -> String {
    let mut out = String::with_capacity(texto.len());
    for b in texto.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `decodeURIComponent`; `None` com escape quebrado ou UTF-8 inválido.
pub fn decodificar_uri(texto: &str) -> Option<String> {
    let bytes = texto.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `encodeComposerContextClipboardHtml`.
pub fn html_com_fragmento(texto: &str, fragmento: &str, html: Option<&str>) -> String {
    let attr = codificar_uri(fragmento);
    match html {
        Some(html) => format!("<div data-t3-context-fragment=\"{attr}\">{html}</div>"),
        None => {
            let escapado = texto.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            format!("<pre data-t3-context-fragment=\"{attr}\">{escapado}</pre>")
        }
    }
}

/// `decodeComposerContextClipboardHtml` até o texto JSON do fragmento (a validação do JSON é de quem cola).
pub fn fragmento_do_html(html: Option<&str>) -> Option<String> {
    let html = html.filter(|h| !h.is_empty() && h.len() <= MAX_FRAGMENTO * 9 + FOLGA_HTML)?;
    let marca = "data-t3-context-fragment=";
    let mut resto = html;
    while let Some(i) = resto.find(marca) {
        let depois = &resto[i + marca.len()..];
        let aspa = depois.chars().next()?;
        if aspa == '"' || aspa == '\'' {
            let corpo = &depois[1..];
            if let Some(fim) = corpo.find(aspa).filter(|f| *f > 0) {
                let bruto = decodificar_uri(&corpo[..fim])?;
                return (bruto.len() <= MAX_FRAGMENTO).then_some(bruto);
            }
        }
        resto = depois;
    }
    None
}

/// `writeTextToClipboard` sem o navegador: os pares (formato, dado) na ordem de escrita, texto puro primeiro.
/// Valor vazio não copia nada.
pub fn formatos(valor: &str, extras: &[(&str, &str)]) -> Option<Vec<(String, String)>> {
    if valor.is_empty() {
        return None;
    }
    let mut out = vec![("text/plain".to_owned(), valor.to_owned())];
    let extras: Vec<(&str, &str)> = extras.iter().copied().filter(|(t, _)| *t != "text/plain").collect();
    let fragmento = extras.iter().find(|(t, _)| *t == MIME_CONTEXTO).map(|(_, d)| *d).filter(|d| !d.is_empty());
    let html_rico = extras.iter().find(|(t, _)| *t == "text/html").map(|(_, d)| *d);
    for (tipo, dado) in &extras {
        if *tipo == "text/html" && fragmento.is_some() {
            continue;
        }
        out.push(((*tipo).to_owned(), (*dado).to_owned()));
    }
    if let Some(f) = fragmento {
        out.push(("text/html".to_owned(), html_com_fragmento(valor, f, html_rico)));
    }
    Some(out)
}
