//! Elemento escolhido na prévia e cor de sintaxe legível, do T3:
//! - `apps/web/src/lib/elementContext.ts` (normaliza o elemento escolhido, corta HTML e estilos em 4.000
//!   caracteres com "…", e vira anotação da prévia);
//! - `apps/web/src/lib/readableSyntaxTheme.ts` (escurece uma cor #rrggbb(aa) mantendo o matiz até ler 4,5:1 na
//!   superfície de código clara mais escura).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use serde_json::{Value, json};

pub const ELEMENT_CONTEXT_HTML_PREVIEW_LIMIT: usize = 4000;
pub const ELEMENT_CONTEXT_STYLES_LIMIT: usize = 4000;

/// Corte em unidades UTF-16, como `String.slice` do JS, terminando em "…".
fn truncate(value: &str, limit: usize) -> String {
    let unidades: Vec<u16> = value.encode_utf16().collect();
    if unidades.len() <= limit {
        return value.to_owned();
    }
    let mut corte = limit.saturating_sub(1);
    if corte > 0 && (0xD800..0xDC00).contains(&unidades[corte - 1]) {
        corte -= 1;
    }
    format!("{}…", String::from_utf16_lossy(&unidades[..corte]))
}

fn normalize_text(value: &str) -> String {
    value.replace("\r\n", "\n").trim_matches('\n').to_owned()
}

fn texto<'a>(v: &'a Value, chave: &str) -> Option<&'a str> {
    v.get(chave).and_then(Value::as_str)
}

fn nao_vazio(v: &Value, chave: &str) -> Value {
    texto(v, chave).map(str::trim).filter(|s| !s.is_empty()).map_or(Value::Null, |s| json!(s))
}

/// `normalizeElementContextSelection`: `None` sem URL ou sem tag. A origem é `source`, senão o topo da pilha.
pub fn normalize_element_context_selection(raw: &Value) -> Option<Value> {
    let page_url = texto(raw, "pageUrl").unwrap_or("").trim();
    let tag = texto(raw, "tagName").unwrap_or("").trim().to_lowercase();
    if page_url.is_empty() || tag.is_empty() {
        return None;
    }
    let quadro = raw.get("source").filter(|v| v.is_object()).or_else(|| raw.get("stack").and_then(|s| s.get(0)));
    let source = quadro.map_or(Value::Null, |q| {
        json!({
            "functionName": nao_vazio(q, "functionName"),
            "fileName": nao_vazio(q, "fileName"),
            "lineNumber": q.get("lineNumber").cloned().unwrap_or(Value::Null),
            "columnNumber": q.get("columnNumber").cloned().unwrap_or(Value::Null),
        })
    });
    Some(json!({
        "pageUrl": page_url,
        "pageTitle": texto(raw, "pageTitle").map(str::trim),
        "tagName": tag,
        "selector": nao_vazio(raw, "selector"),
        "htmlPreview": truncate(&normalize_text(texto(raw, "htmlPreview").unwrap_or("")), ELEMENT_CONTEXT_HTML_PREVIEW_LIMIT),
        "componentName": nao_vazio(raw, "componentName"),
        "source": source,
        "styles": truncate(&normalize_text(texto(raw, "styles").unwrap_or("")), ELEMENT_CONTEXT_STYLES_LIMIT),
    }))
}

/// `elementContextToPreviewAnnotation`: anotação de um elemento só, sem comentário, regiões nem captura.
pub fn element_context_to_preview_annotation(elemento: &Value, id: &str, escolhido_em: &str) -> Value {
    let mut el = elemento.clone();
    if let Some(o) = el.as_object_mut() {
        o.insert("stack".into(), json!([]));
        o.insert("pickedAt".into(), json!(escolhido_em));
    }
    json!({
        "id": id,
        "pageUrl": elemento.get("pageUrl").cloned().unwrap_or(Value::Null),
        "pageTitle": elemento.get("pageTitle").cloned().unwrap_or(Value::Null),
        "comment": "",
        "elements": [{ "id": id, "element": el, "rect": { "x": 0, "y": 0, "width": 0, "height": 0 } }],
        "regions": [],
        "strokes": [],
        "styleChanges": [],
        "screenshot": null,
        "createdAt": escolhido_em,
    })
}

pub const READABLE_LIGHT_THEME_NAME: &str = "t3-light";
const MIN_CONTRAST: f64 = 4.5;
const DARKEST_SURFACE_LUMINANCE: f64 = 0.69;
const FURTHER_COLORS: [&str; 3] = ["#1ca1c7", "#636363", "#1a85d4"];
const FURTHER_MIN_CONTRAST: f64 = 6.0;

fn canal(c: u8) -> f64 {
    let v = c as f64 / 255.0;
    if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn contraste(rgb: [u8; 3]) -> f64 {
    (DARKEST_SURFACE_LUMINANCE + 0.05) / (0.2126 * canal(rgb[0]) + 0.7152 * canal(rgb[1]) + 0.0722 * canal(rgb[2]) + 0.05)
}

/// `readableOnLightCode`: valores que não são `#rrggbb(aa)` voltam iguais; cor que já lê também.
pub fn readable_on_light_code(cor: &str, min: f64) -> String {
    let hex = cor.strip_prefix('#').unwrap_or("");
    if !(hex.len() == 6 || hex.len() == 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return cor.to_owned();
    }
    let mut rgb = [0u8; 3];
    for (i, c) in rgb.iter_mut().enumerate() {
        *c = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap_or(0);
    }
    if contraste(rgb) >= min {
        return cor.to_owned();
    }
    while contraste(rgb) < min {
        rgb = rgb.map(|c| (c as f64 * 0.96).floor() as u8);
    }
    format!("#{:02x}{:02x}{:02x}{}", rgb[0], rgb[1], rgb[2], &hex[6..])
}

pub fn readable_on_light_code_default(cor: &str) -> String {
    readable_on_light_code(cor, MIN_CONTRAST)
}

/// `readableSyntaxColor`: as cores mais escuras de pares que só diferem em claridade vão mais longe (6:1).
pub fn readable_syntax_color(cor: &str) -> String {
    let min = if FURTHER_COLORS.contains(&cor.to_lowercase().as_str()) { FURTHER_MIN_CONTRAST } else { MIN_CONTRAST };
    readable_on_light_code(cor, min)
}
