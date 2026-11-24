//! Saída gravada de uma célula de notebook (`extendedDocumentPreview.ts`, `NotebookPreview.tsx`; T3 #40998): toda saída
//! gravada aparece, inclusive a que só tem `text/html` (o caso do T3 com 17 saídas HTML, em que a de baixo ficava em
//! branco). O Rizoma mostra texto: `text/plain` quando existe; senão o HTML vira texto; imagem vira um marcador.

use serde_json::Value;

/// `notebookText`: texto ou lista de linhas.
fn junta(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
        _ => String::new(),
    }
}

/// O texto visível de um trecho de HTML: sem tags, `<script>`/`<style>` de fora, quebras em `br`, `p`, `div`, `tr` e
/// `li`, células separadas por tabulação e as entidades comuns decodificadas.
pub fn html_em_texto(html: &str) -> String {
    let mut out = String::new();
    let mut resto = html;
    while let Some(i) = resto.find('<') {
        out.push_str(&resto[..i]);
        let Some(f) = resto[i..].find('>') else {
            resto = "";
            break;
        };
        let tag = resto[i + 1..i + f].trim().to_ascii_lowercase();
        resto = &resto[i + f + 1..];
        let nome: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if !tag.starts_with('/') && (nome == "script" || nome == "style") {
            let fim = format!("</{nome}");
            resto = resto.to_ascii_lowercase().find(&fim).map_or("", |j| &resto[j..]);
            continue;
        }
        match nome.as_str() {
            "br" | "p" | "div" | "tr" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "table" => {
                if !out.ends_with('\n') && !out.is_empty() {
                    out.push('\n');
                }
            }
            "td" | "th" if !tag.starts_with('/') && !out.ends_with('\n') && !out.is_empty() => out.push('\t'),
            _ => {}
        }
    }
    out.push_str(resto);
    let texto = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    texto.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n")
}

/// O texto do `data` de uma saída `display_data`/`execute_result`.
pub fn dados(data: &Value) -> String {
    let plano = junta(data.get("text/plain"));
    if !plano.trim().is_empty() {
        return plano;
    }
    let html = junta(data.get("text/html"));
    if !html.trim().is_empty() {
        return format!("{}\n", html_em_texto(&html));
    }
    if ["image/png", "image/jpeg", "image/gif", "image/webp", "image/svg+xml"].iter().any(|m| data.get(*m).is_some()) {
        return "[imagem]\n".to_owned();
    }
    String::new()
}
