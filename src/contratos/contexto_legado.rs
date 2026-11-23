//! Mensagens antigas com contexto embutido (T3 `packages/shared/src/composerContextLegacy.ts`).
//!
//! Converte na leitura, sem reescrever o histórico: blocos `<terminal_context>`,
//! `<element_context>` e `<preview_annotation>` anexados no fim, e `<review_comment ...>` em
//! qualquer lugar (com cerca de código de tamanho variável), viram registros de contexto e links
//! `t3-context`. O marcador `￼` recebe os terminais na ordem; o rótulo `@terminal:linhas` no texto
//! vira chip quando não está colado a uma palavra. A conversão é atômica: se algum registro não
//! passaria no contrato, a mensagem fica como está.

use serde_json::{json, Map, Value};

use crate::contratos::contexto::decode_composer_record;
use crate::contratos::mensagem_usuario::format_composer_context_reference;

const PLACEHOLDER: char = '\u{FFFC}';
const REVIEW_TOKEN: &str = "\u{E000}";

/// Resultado da conversão: texto com links e os registros, na ordem do T3.
#[derive(Clone, Debug, PartialEq)]
pub struct UpgradedLegacyContext {
    pub text: String,
    pub records: Vec<Value>,
}

struct Entry {
    header: String,
    body: String,
}

fn is_word_end(c: Option<char>) -> bool {
    !c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn has_legacy_markers(text: &str) -> bool {
    if text.contains(PLACEHOLDER) {
        return true;
    }
    for tag in ["<terminal_context", "<element_context", "<preview_annotation", "<review_comment"] {
        let mut from = 0;
        while let Some(p) = text[from..].find(tag) {
            let at = from + p + tag.len();
            if is_word_end(text[at..].chars().next()) {
                return true;
            }
            from = at;
        }
    }
    false
}

fn parse_entries(block: &str) -> Option<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    let commit = |current: &mut Option<(String, Vec<String>)>, entries: &mut Vec<Entry>| {
        if let Some((h, lines)) = current.take() {
            entries.push(Entry { header: h, body: lines.join("\n").trim_end().to_string() });
        }
    };
    for line in block.split('\n') {
        let header = line.strip_prefix("- ").and_then(|r| r.strip_suffix(':')).filter(|m| !m.is_empty() && !m.contains(['\r', '\u{2028}', '\u{2029}']));
        if let Some(h) = header {
            commit(&mut current, &mut entries);
            current = Some((h.to_string(), Vec::new()));
            continue;
        }
        if let (Some(c), true) = (current.as_mut(), line.starts_with("  ")) {
            c.1.push(line[2..].to_string());
        } else if !line.trim().is_empty() {
            return None;
        } else if let Some(c) = current.as_mut() {
            c.1.push(String::new());
        }
    }
    commit(&mut current, &mut entries);
    Some(entries)
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn slug(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join("-")
}

fn legacy_id(kind: &str, index: usize) -> String {
    format!("legacy_{kind}_{index}")
}

fn terminal_record(entry: &Entry, index: usize) -> Option<Value> {
    let h = &entry.header;
    // `^(.*?) (?:line (\d+)|lines (\d+)-(\d+))$`: o primeiro espaço que deixa um sufixo válido.
    let mut achado = None;
    for (i, _) in h.match_indices(' ') {
        let suf = &h[i + 1..];
        if let Some(n) = suf.strip_prefix("line ").filter(|n| digits(n)) {
            achado = Some((i, n.to_string(), n.to_string()));
            break;
        }
        if let Some((a, b)) = suf.strip_prefix("lines ").and_then(|r| r.split_once('-')).filter(|(a, b)| digits(a) && digits(b)) {
            achado = Some((i, a.to_string(), b.to_string()));
            break;
        }
    }
    let (i, a, b) = achado?;
    let label = h[..i].trim();
    if label.is_empty() {
        return None;
    }
    let text = entry
        .body
        .split('\n')
        .map(|l| {
            let d = l.bytes().take_while(u8::is_ascii_digit).count();
            if d > 0 && l[d..].starts_with(" |") {
                let r = &l[d + 2..];
                r.strip_prefix(' ').unwrap_or(r).to_string()
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(json!({
        "version": 1, "contextId": legacy_id("terminal", index), "kind": "terminal", "label": h,
        "terminalId": slug(&label.to_lowercase()), "terminalLabel": label,
        "lineStart": a.parse::<u64>().ok()?, "lineEnd": b.parse::<u64>().ok()?, "text": text
    }))
}

fn parse_source(location: &str) -> Value {
    // `^(.*?)(?::(\d+))?(?::(\d+))?$`, nome mínimo.
    for cut in 0..=location.len() {
        if !location.is_char_boundary(cut) {
            continue;
        }
        let (name, rest) = location.split_at(cut);
        let parts: Vec<&str> = if rest.is_empty() { vec![] } else { rest.split(':').skip(1).collect() };
        let ok = rest.is_empty() || (rest.starts_with(':') && parts.len() <= 2 && parts.iter().all(|p| digits(p)));
        if ok {
            if name.is_empty() {
                return Value::Null;
            }
            let num = |k: usize| parts.get(k).and_then(|p| p.parse::<u64>().ok()).map_or(Value::Null, |n| json!(n));
            return json!({"functionName": null, "fileName": name, "lineNumber": num(0), "columnNumber": num(1)});
        }
    }
    Value::Null
}

fn element_record(entry: &Entry, index: usize) -> Option<Value> {
    let inner = entry.header.strip_prefix('<')?;
    let end = inner.find('>')?;
    if end == 0 {
        return None;
    }
    let inner = &inner[..end];
    let mut fields: Map<String, Value> = Map::new();
    let mut html: Option<Vec<String>> = None;
    let mut styles: Option<Vec<String>> = None;
    let mut section: Option<&str> = None;
    for line in entry.body.split('\n') {
        if let Some(sec) = section {
            if line.starts_with("  ") || line.is_empty() {
                let v = line.get(2..).unwrap_or("").to_string();
                if sec == "html" { html.get_or_insert_with(Vec::new).push(v) } else { styles.get_or_insert_with(Vec::new).push(v) }
                continue;
            }
        }
        section = None;
        if let Some((k, v)) = line.split_once(": ") {
            if !k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase()) {
                fields.insert(k.to_string(), Value::String(v.to_string()));
                continue;
            }
        }
        if line == "html:" || line == "styles:" {
            let sec = &line[..line.len() - 1];
            section = Some(if sec == "html" { "html" } else { "styles" });
            if sec == "html" { html = Some(Vec::new()) } else { styles = Some(Vec::new()) }
        }
    }
    let f = |k: &str| fields.get(k).and_then(Value::as_str).map(str::to_string);
    Some(json!({
        "version": 1, "contextId": legacy_id("element", index), "kind": "element", "label": format!("<{inner}>"),
        "pageUrl": f("url").unwrap_or_default(), "pageTitle": null, "tagName": inner.to_lowercase(),
        "selector": f("selector"),
        "htmlPreview": html.unwrap_or_default().join("\n").trim_end(),
        "componentName": if inner.chars().any(|c| c.is_ascii_uppercase()) { json!(inner) } else { Value::Null },
        "source": f("source").filter(|s| !s.is_empty()).map_or(Value::Null, |s| parse_source(&s)),
        "styles": styles.unwrap_or_default().join("\n").trim_end(),
    }))
}

fn is_block_delimiter(line: &str) -> bool {
    let r = line.strip_prefix("</").or_else(|| line.strip_prefix('<'));
    r.is_some_and(|r| {
        ["terminal_context", "element_context", "preview_annotation", "review_comment"].iter().any(|t| r.starts_with(t) && is_word_end(r[t.len()..].chars().next()))
    })
}

fn find_all_blocks<'a>(body: &'a str, tag: &str) -> Vec<&'a str> {
    // `<tag>\n([\s\S]*?)\n</tag>` global.
    let open = format!("<{tag}>\n");
    let close = format!("\n</{tag}>");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = body[from..].find(&open) {
        let start = from + p + open.len();
        match body[start..].find(&close) {
            Some(q) => {
                out.push(&body[start..start + q]);
                from = start + q + close.len();
            }
            None => break,
        }
    }
    out
}

fn preview_record(body: &str, index: usize) -> Option<Value> {
    let lines: Vec<&str> = body.split('\n').collect();
    const PREFIXES: [&str; 5] = ["Preview annotation:", "Id: ", "Page: ", "Comment: ", "Targets: "];
    let is_field_start = |l: &str| {
        PREFIXES.iter().any(|p| l.starts_with(p)) || l == "Requested visual changes:" || is_block_delimiter(l) || l == "The attached screenshot is the annotated preview crop."
    };
    let read = |prefix: &str| -> String {
        let Some(start) = lines.iter().position(|l| l.starts_with(prefix)) else { return String::new() };
        let mut end = start + 1;
        while end < lines.len() && !is_field_start(lines[end]) {
            end += 1;
        }
        let mut parts = vec![&lines[start][prefix.len()..]];
        parts.extend_from_slice(&lines[start + 1..end]);
        parts.join("\n").trim().to_string()
    };
    let mut style_changes: Vec<String> = Vec::new();
    if let Some(h) = lines.iter().position(|l| *l == "Requested visual changes:") {
        for l in &lines[h + 1..] {
            let Some(x) = l.strip_prefix("- ") else { break };
            style_changes.push(x.to_string());
        }
    }
    let page = read("Page: ");
    let page_is_url = page.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("http://")) || page.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("https://"));
    let mut elements: Vec<Value> = Vec::new();
    for block in find_all_blocks(body, "element_context") {
        for entry in parse_entries(block)? {
            let mut record = element_record(&entry, elements.len() + 1)?;
            let o = record.as_object_mut().unwrap();
            for k in ["version", "contextId", "kind", "label"] {
                o.remove(k);
            }
            elements.push(record);
        }
    }
    let page_url = if page_is_url { page.clone() } else { elements.first().and_then(|e| e["pageUrl"].as_str()).unwrap_or("").to_string() };
    let mut out = json!({
        "version": 1, "contextId": legacy_id("preview-annotation", index), "kind": "preview-annotation",
        "label": if page.is_empty() { "Preview annotation".to_string() } else { page.clone() },
        "annotationId": read("Id: "), "pageUrl": page_url,
        "pageTitle": if page_is_url || page.is_empty() { Value::Null } else { json!(page) },
        "comment": read("Comment: "), "targetSummary": read("Targets: "), "styleChanges": style_changes,
    });
    if !elements.is_empty() {
        out["elements"] = Value::Array(elements);
    }
    Some(out)
}

fn unescape_attribute(v: &str) -> String {
    v.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

fn review_attributes(raw: &str) -> Map<String, Value> {
    // `([a-zA-Z][a-zA-Z0-9_-]*)="([^"]*)"` global.
    let mut out = Map::new();
    let b = raw.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_alphabetic() {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'-') {
                j += 1;
            }
            if raw[j..].starts_with("=\"") {
                if let Some(q) = raw[j + 2..].find('"') {
                    out.insert(raw[i..j].to_string(), Value::String(unescape_attribute(&raw[j + 2..j + 2 + q])));
                    i = j + 2 + q + 1;
                    continue;
                }
            }
            // Sem casamento aqui: a regex tenta de novo a partir do próximo caractere.
            i += 1;
            continue;
        }
        i += 1;
    }
    out
}

struct Fence {
    index: usize,
    lang: String,
    content: String,
}

/// `(`{3,})([^\s`]*)[^\n]*\n([\s\S]*?)\n\1` global, com o recuo de crases do motor de regex.
fn review_fences(body: &str) -> Vec<Fence> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < body.len() {
        if !body[i..].starts_with("```") {
            i += body[i..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        let run = body[i..].bytes().take_while(|b| *b == b'`').count();
        let mut matched = None;
        for k in (3..=run).rev() {
            let delim = &body[i..i + k];
            let after = &body[i + k..];
            let lang_len = after.char_indices().find(|(_, c)| c.is_whitespace() || *c == '`').map_or(after.len(), |(p, _)| p);
            let Some(nl) = after.find('\n') else { continue };
            let content_start = i + k + nl + 1;
            let close = format!("\n{delim}");
            if let Some(q) = body[content_start..].find(&close) {
                let lang = after[..lang_len.min(nl)].to_string();
                matched = Some((Fence { index: i, lang, content: body[content_start..content_start + q].to_string() }, content_start + q + close.len()));
                break;
            }
        }
        match matched {
            Some((f, end)) => {
                out.push(f);
                i = end;
            }
            None => i += 1,
        }
    }
    out
}

fn review_record(raw_attributes: &str, raw_body: &str, index: usize) -> Option<Value> {
    let a = review_attributes(raw_attributes);
    let g = |k: &str| a.get(k).and_then(Value::as_str).map(str::to_string);
    let file_path = g("filePath").map(|s| s.trim().to_string()).filter(|s| !s.is_empty())?;
    let section_id = g("sectionId").map(|s| s.trim().to_string()).filter(|s| !s.is_empty())?;
    let start = g("startIndex").filter(|s| digits(s))?;
    let end = g("endIndex").filter(|s| digits(s))?;
    let (start, end): (u64, u64) = (start.parse().ok()?, end.parse().ok()?);
    let fences = review_fences(raw_body);
    let fence = fences.last();
    let range_label = g("rangeLabel").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "line".into());
    let basename = file_path.rsplit(['/', '\\']).next().unwrap_or(&file_path).to_string();
    Some(json!({
        "version": 1, "contextId": legacy_id("review-comment", index), "kind": "review-comment",
        "label": format!("{basename} {range_label}"), "sectionId": section_id,
        "sectionTitle": g("sectionTitle").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Review".into()),
        "filePath": file_path, "startIndex": start.min(end), "endIndex": start.max(end), "rangeLabel": range_label,
        "text": raw_body[..fence.map_or(raw_body.len(), |f| f.index)].trim(),
        "diff": fence.map_or("", |f| f.content.as_str()),
        "fenceLanguage": fence.map(|f| f.lang.trim()).filter(|l| !l.is_empty()).unwrap_or("diff"),
    }))
}

fn at_line_start(text: &str, i: usize) -> bool {
    i == 0 || text.as_bytes()[i - 1] == b'\n'
}

/// O código-fonte de uma revisão pode ter tags de fechamento dentro da cerca de tamanho variável.
fn replace_review_blocks(text: &str, mut replace: impl FnMut(&str, &str, &str) -> String) -> String {
    let mut parts = String::new();
    let mut consumed = 0;
    let mut pos = 0;
    'fora: while pos < text.len() {
        // Próxima abertura: `<review_comment\b([^>]*)>` ou um bloco de contexto no começo da linha.
        let mut i = pos;
        let mut abertura: Option<(usize, usize, Option<String>)> = None; // (início, fim, atributos)
        while i < text.len() {
            let r = &text[i..];
            if let Some(after) = r.strip_prefix("<review_comment") {
                if is_word_end(after.chars().next()) {
                    if let Some(gt) = after.find('>') {
                        let attrs = after[..gt].to_string();
                        abertura = Some((i, i + "<review_comment".len() + gt + 1, Some(attrs)));
                        break;
                    }
                }
            }
            if at_line_start(text, i) {
                let mut casou = None;
                for tag in ["terminal_context", "element_context", "preview_annotation"] {
                    let open = format!("<{tag}>\n");
                    if r.starts_with(&open) {
                        let close = format!("\n</{tag}>");
                        if let Some(q) = r[open.len()..].find(&close) {
                            casou = Some(i + open.len() + q + close.len());
                            break;
                        }
                    }
                }
                if let Some(fim) = casou {
                    abertura = Some((i, fim, None));
                    break;
                }
            }
            i += r.chars().next().map_or(1, char::len_utf8);
        }
        let Some((ini, fim, attrs)) = abertura else { break };
        let Some(attrs) = attrs else {
            // Outros blocos de contexto são donos do conteúdo, mesmo com texto em forma de revisão.
            pos = fim;
            continue;
        };
        let body_start = fim;
        let mut fence_len = 0usize;
        let mut j = body_start;
        while j < text.len() {
            let r = &text[j..];
            if at_line_start(text, j) && r.starts_with("```") {
                let run = r.bytes().take_while(|b| *b == b'`').count();
                let line_end = r.find('\n').unwrap_or(r.len());
                let resto = &r[run..line_end];
                if fence_len == 0 {
                    fence_len = run;
                } else if run >= fence_len && resto.trim().is_empty() {
                    fence_len = 0;
                }
                j += line_end.max(1);
                continue;
            }
            if r.starts_with("</review_comment>") && fence_len == 0 {
                parts.push_str(&text[consumed..ini]);
                consumed = j + "</review_comment>".len();
                parts.push_str(&replace(&text[ini..consumed], &attrs, &text[body_start..j]));
                pos = consumed;
                continue 'fora;
            }
            if r.starts_with("</review_comment>") {
                j += "</review_comment>".len();
                continue;
            }
            j += r.chars().next().map_or(1, char::len_utf8);
        }
        break;
    }
    parts.push_str(&text[consumed..]);
    parts
}

/// `\n*<tag>\n(conteúdo sem "\n</tag>")\n</tag>\s*$`: (início do casamento, conteúdo).
fn trailing_block<'a>(text: &'a str, tag: &str) -> Option<(usize, &'a str)> {
    let open = format!("<{tag}>\n");
    let close = format!("\n</{tag}>");
    let mut from = 0;
    while let Some(p) = text[from..].find(&open) {
        let p = from + p;
        let start = p + open.len();
        if let Some(q) = text[start..].find(&close) {
            let after = start + q + close.len();
            if text[after..].chars().all(char::is_whitespace) {
                let nl = text[..p].bytes().rev().take_while(|b| *b == b'\n').count();
                return Some((p - nl, &text[start..start + q]));
            }
        }
        from = p + 1;
    }
    None
}

fn strip_trailing<'a>(text: &'a str, tag: &str) -> Option<(String, &'a str)> {
    let (idx, content) = trailing_block(text, tag)?;
    Some((text[..idx].trim_end_matches('\n').to_string(), content))
}

fn ref_of(record: &Value) -> String {
    format_composer_context_reference(record["kind"].as_str().unwrap_or(""), record["contextId"].as_str().unwrap_or(""), record["label"].as_str().unwrap_or(""))
}

fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x0610..=0x061A | 0x064B..=0x065F | 0x0900..=0x0903 | 0x093A..=0x094F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F)
}

fn lnm(c: char) -> bool {
    c.is_alphanumeric() || is_mark(c)
}

/// Converte uma mensagem antiga; sem marcadores, devolve como veio e sem registros.
pub fn upgrade_legacy_context_message(text: &str) -> UpgradedLegacyContext {
    let original = || UpgradedLegacyContext { text: text.to_string(), records: Vec::new() };
    if !has_legacy_markers(text) {
        return original();
    }
    // Um caractere de uso privado literal na mensagem nunca é confundido com o nosso marcador.
    let mut token = REVIEW_TOKEN.to_string();
    while text.contains(&token) {
        token = token.repeat(2);
    }
    let mut reviews: Vec<Value> = Vec::new();
    let mut rest = replace_review_blocks(text, |whole, attrs, body| match review_record(attrs, body, reviews.len() + 1) {
        Some(r) if decode_composer_record(&r).is_some() => {
            reviews.push(r);
            format!("{token}{}{token}", reviews.len() - 1)
        }
        _ => whole.to_string(),
    });

    // Tira os blocos anexados na ordem inversa do envio; revisões no fim só para expor blocos.
    let mut trailing_reviews: Vec<usize> = Vec::new();
    {
        let mut end = rest.len();
        let mut idx: Vec<usize> = Vec::new();
        let mut start = end;
        loop {
            let t = rest[..end].trim_end();
            let Some(sem_tok) = t.strip_suffix(token.as_str()) else { break };
            let d = sem_tok.bytes().rev().take_while(u8::is_ascii_digit).count();
            if d == 0 {
                break;
            }
            let num_ini = sem_tok.len() - d;
            let Some(antes) = sem_tok[..num_ini].strip_suffix(token.as_str()) else { break };
            idx.insert(0, sem_tok[num_ini..].parse().unwrap_or(0));
            end = antes.len();
            start = rest[..end].trim_end().len();
        }
        if !idx.is_empty() {
            let preceding = &rest[..start];
            if trailing_block(preceding, "preview_annotation").is_some() || trailing_block(preceding, "element_context").is_some() || trailing_block(preceding, "terminal_context").is_some() {
                trailing_reviews = idx;
                rest = preceding.to_string();
            }
        }
    }
    let mut terminal_entries: Vec<Entry> = Vec::new();
    let mut element_entries: Vec<Entry> = Vec::new();
    let mut preview_bodies: Vec<String> = Vec::new();
    loop {
        if let Some((t, content)) = strip_trailing(&rest, "preview_annotation") {
            preview_bodies.insert(0, content.to_string());
            rest = t;
            continue;
        }
        if let Some((t, content)) = strip_trailing(&rest, "element_context") {
            let entries = parse_entries(content);
            let Some(entries) = entries.filter(|e| !e.is_empty() && e.iter().all(|x| element_record(x, 1).is_some())) else { return original() };
            for (k, e) in entries.into_iter().enumerate() {
                element_entries.insert(k, e);
            }
            rest = t;
            continue;
        }
        if let Some((t, content)) = strip_trailing(&rest, "terminal_context") {
            let entries = parse_entries(content);
            let Some(entries) = entries.filter(|e| !e.is_empty() && e.iter().all(|x| terminal_record(x, 1).is_some())) else { return original() };
            for (k, e) in entries.into_iter().enumerate() {
                terminal_entries.insert(k, e);
            }
            rest = t;
            continue;
        }
        break;
    }
    let terminals: Vec<Value> = terminal_entries.iter().enumerate().filter_map(|(i, e)| terminal_record(e, i + 1)).collect();
    let elements: Vec<Value> = element_entries.iter().enumerate().filter_map(|(i, e)| element_record(e, i + 1)).collect();
    let mut previews: Vec<Value> = Vec::new();
    for (i, b) in preview_bodies.iter().enumerate() {
        match preview_record(b, i + 1) {
            Some(r) => previews.push(r),
            None => return original(),
        }
    }
    let appended_reviews: Vec<Value> = trailing_reviews.iter().filter_map(|i| reviews.get(*i).cloned()).collect();

    // Tokens de revisão no corpo viram links.
    let mut body = String::new();
    {
        let mut r = rest.as_str();
        while let Some(p) = r.find(token.as_str()) {
            let after = &r[p + token.len()..];
            let d = after.bytes().take_while(u8::is_ascii_digit).count();
            if d > 0 && after[d..].starts_with(token.as_str()) {
                let n: usize = after[..d].parse().unwrap_or(0);
                body.push_str(&r[..p]);
                body.push_str(&reviews.get(n).map(ref_of).unwrap_or_default());
                r = &after[d + token.len()..];
            } else {
                body.push_str(&r[..p + token.len()]);
                r = after;
            }
        }
        body.push_str(r);
    }
    let mut placeholder_index = 0;
    let mut com_terminais = String::new();
    for c in body.chars() {
        if c == PLACEHOLDER {
            if let Some(t) = terminals.get(placeholder_index) {
                com_terminais.push_str(&ref_of(t));
            }
            placeholder_index += 1;
        } else {
            com_terminais.push(c);
        }
    }
    let mut body = com_terminais;
    let mut placed: Vec<bool> = (0..terminals.len()).map(|i| i < placeholder_index).collect();
    for (k, record) in terminals.iter().enumerate() {
        if placed[k] {
            continue;
        }
        let slugged = slug(&record["terminalLabel"].as_str().unwrap_or("").trim().to_lowercase());
        let (a, b) = (record["lineStart"].as_u64().unwrap_or(0), record["lineEnd"].as_u64().unwrap_or(0));
        let range = if a == b { format!("{a}") } else { format!("{a}-{b}") };
        let label = format!("@{slugged}:{range}");
        let mut from = 0;
        let mut at = body.find(&label);
        while let Some(p) = at {
            let antes = body[..p].chars().next_back();
            let depois = &body[p + label.len()..];
            let colado_antes = antes.is_some_and(|c| lnm(c) || matches!(c, '_' | '@' | '.' | '-'));
            let colado_depois = {
                let mut it = depois.chars();
                match it.next() {
                    Some(c) if lnm(c) || c == '_' || c == '-' => true,
                    Some('.' | '@') => {
                        let resto = depois.trim_start_matches(['.', '@']);
                        resto.chars().next().is_some_and(|c| lnm(c) || c == '_' || c == '-')
                    }
                    _ => false,
                }
            };
            if !colado_antes && !colado_depois {
                break;
            }
            from = p + 1;
            while from < body.len() && !body.is_char_boundary(from) {
                from += 1;
            }
            at = body[from..].find(&label).map(|q| q + from);
        }
        let _ = from;
        if let Some(p) = at {
            body = format!("{}{}{}", &body[..p], ref_of(record), &body[p + label.len()..]);
            placed[k] = true;
        }
    }
    let body = body.trim_end().to_string();
    let appended: Vec<String> = terminals
        .iter()
        .enumerate()
        .filter(|(k, _)| !placed[*k])
        .map(|(_, r)| r)
        .chain(elements.iter())
        .chain(previews.iter())
        .chain(appended_reviews.iter())
        .map(ref_of)
        .collect();
    let upgraded = if appended.is_empty() {
        body
    } else if !body.is_empty() {
        format!("{body}\n\n{}", appended.join(" "))
    } else {
        appended.join(" ")
    };
    let records: Vec<Value> = terminals.into_iter().chain(elements).chain(previews).chain(reviews).collect();
    // Atômica: se algum registro cairia no fio, a mensagem fica como está.
    if records.len() > 200 || records.iter().any(|r| decode_composer_record(r).is_none()) {
        return original();
    }
    UpgradedLegacyContext { text: upgraded, records }
}
