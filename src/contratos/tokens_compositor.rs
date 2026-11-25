//! Tokens inline do compositor (`composerInlineTokens.ts`) e o recorte de fórmula
//! que esses tokens precisam (`markdownMath.ts`: `$`, `$$`, `\(` e `\[`).
//! Os deslocamentos seguem a unidade UTF-16 do JavaScript.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineToken {
    pub kind: &'static str,
    pub value: String,
    pub source: String,
    pub start: usize,
    pub end: usize,
}

/// T3 #41270 (`needsDotSlashPrefix`): destino relativo que o leitor de links recusa (`icon@2x.png`) ganha `./`.
fn needs_dot_slash_prefix(path: &str) -> bool {
    !path.is_empty() && crate::t3::markdown_conversa::chip_de_link(&encode_markdown_destination(path)).is_none() && !uri_or_rooted(path)
}

/// `^(?:[a-z][a-z\d+.-]*:|[\\/])` (sem diferenciar maiúsculas).
fn uri_or_rooted(path: &str) -> bool {
    if path.starts_with(['/', '\\']) {
        return true;
    }
    let mut chars = path.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    for c in chars {
        if c == ':' {
            return true;
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')) {
            return false;
        }
    }
    false
}

/// `composerFileLinkPath`: tira só o `./` que `serialize_composer_file_link` pôs, não o que o autor escreveu.
pub fn composer_file_link_path(encoded: &str, decoded: &str) -> String {
    let Some(resto) = encoded.strip_prefix("./") else { return decoded.to_string() };
    let nu = decoded.strip_prefix("./").unwrap_or(decoded);
    if needs_dot_slash_prefix(nu) && encode_markdown_destination(nu) == resto { nu.to_string() } else { decoded.to_string() }
}

/// `decodeURIComponent` que devolve `None` onde o JavaScript lançaria erro.
pub fn decodificar_percentual(value: &str) -> Option<String> {
    decode_uri_component(value)
}

/// `composerFileLinksToPlainText` (T3 #40924): cada link `[nome](caminho)` de arquivo vira só o nome,
/// como o chip do compositor, para prévias de uma linha (fila, título da conversa).
pub fn composer_file_links_to_plain_text(text: &str) -> String {
    let units = utf16(&format!("{text} "));
    let mut result = String::new();
    let mut cursor = 0;
    for token in collect_mentions(&units) {
        if !token.source.starts_with('[') {
            continue;
        }
        result.push_str(&slice_units(&units, cursor, token.start));
        result.push_str(&basename(&token.value));
        cursor = token.end;
    }
    result.push_str(&slice_units(&units, cursor, units.len() - 1));
    result
}

fn collect_mentions(units: &[u16]) -> Vec<InlineToken> {
    let mut matches = Vec::new();
    let mut index = 0;
    while index < units.len() {
        if let Some(token) = file_link_at(units, index) {
            matches.push(token.clone());
            index = token.end;
            continue;
        }
        if let Some(token) = mention_at(units, index) {
            matches.push(token.clone());
            index = token.end;
            continue;
        }
        index += 1;
    }
    matches
}

fn file_link_at(units: &[u16], index: usize) -> Option<InlineToken> {
    let (token_at, cursor) = prefix_end(units, index)?;
    if nth(units, cursor) != Some('[' as u16) {
        return None;
    }
    let mut cursor = cursor + 1;
    let label_start = cursor;
    let mut label_units = 0;
    while label_units <= 512 && cursor < units.len() {
        if units[cursor] == '\\' as u16 && cursor + 1 < units.len() {
            cursor += 2;
            label_units += 1;
            continue;
        }
        if units[cursor] == ']' as u16 || units[cursor] == '\\' as u16 {
            break;
        }
        cursor += 1;
        label_units += 1;
    }
    if label_units > 512 || nth(units, cursor) != Some(']' as u16) || nth(units, cursor + 1) != Some('(' as u16) {
        return None;
    }
    let label_raw = slice_units(units, label_start, cursor);
    let label = unescape(&label_raw);
    cursor += 2;
    let path_start = cursor;
    while cursor < units.len() && units[cursor] != ')' as u16 && !is_utf16_whitespace(units[cursor]) {
        cursor += 1;
    }
    if nth(units, cursor) != Some(')' as u16) || !is_utf16_whitespace(nth(units, cursor + 1).unwrap_or(0)) {
        return None;
    }
    let encoded = slice_units(units, path_start, cursor);
    let decoded = decode_uri_component(&encoded).unwrap_or_else(|| encoded.clone());
    let path = composer_file_link_path(&encoded, &decoded);
    let base = basename(&path);
    let external = has_scheme(&path) && !is_windows_drive(&path);
    if path.is_empty() || external || label != base {
        return None;
    }
    let end = cursor + 1;
    Some(InlineToken {
        kind: "mention",
        value: path,
        source: slice_units(units, token_at, end),
        start: token_at,
        end,
    })
}

fn mention_at(units: &[u16], index: usize) -> Option<InlineToken> {
    let (token_at, cursor) = prefix_end(units, index)?;
    if nth(units, cursor) != Some('@' as u16) {
        return None;
    }
    let mut cursor = cursor + 1;
    let (value, end) = if nth(units, cursor) == Some('"' as u16) {
        cursor += 1;
        let start = cursor;
        while cursor < units.len() {
            if units[cursor] == '\\' as u16 && cursor + 1 < units.len() {
                cursor += 2;
                continue;
            }
            if units[cursor] == '"' as u16 {
                break;
            }
            cursor += 1;
        }
        if nth(units, cursor) != Some('"' as u16) {
            return None;
        }
        let raw = slice_units(units, start, cursor);
        (unescape(&raw), cursor + 1)
    } else {
        let start = cursor;
        while cursor < units.len() && !is_utf16_whitespace(units[cursor]) && units[cursor] != '@' as u16 && units[cursor] != '"' as u16 {
            cursor += 1;
        }
        if cursor == start {
            return None;
        }
        (slice_units(units, start, cursor), cursor)
    };
    if !is_utf16_whitespace(nth(units, end).unwrap_or(0)) || value.is_empty() {
        return None;
    }
    let quoted = slice_units(units, token_at, end).contains('"');
    if !quoted && (scoped_package(&value) || decorator_call(&value)) {
        return None;
    }
    Some(InlineToken {
        kind: "mention",
        value,
        source: slice_units(units, token_at, end),
        start: token_at,
        end,
    })
}

fn prefix_end(units: &[u16], index: usize) -> Option<(usize, usize)> {
    if index == 0 {
        return Some((0, 0));
    }
    if is_utf16_whitespace(units[index]) {
        return Some((index + 1, index + 1));
    }
    None
}

fn scoped_package(value: &str) -> bool {
    let mut parts = value.split('/');
    let Some(scope) = parts.next() else { return false };
    let Some(name) = parts.next() else { return false };
    package_piece(scope) && package_piece(name) && parts.all(|part| !part.is_empty() && !part.contains(['@', '"', ' ']))
}

fn package_piece(value: &str) -> bool {
    let mut chars = value.chars();
    chars.next().is_some_and(|char| char.is_ascii_lowercase() || char.is_ascii_digit())
        && chars.all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || matches!(char, '.' | '_' | '-'))
}

fn decorator_call(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else { return false };
    if !(first == '$' || first == '_' || first.is_alphabetic()) {
        return false;
    }
    for char in chars {
        if char == '(' {
            return true;
        }
        if !(char == '.' || char == '$' || char == '\u{200c}' || char == '\u{200d}' || char.is_alphanumeric() || ('\u{0300}'..='\u{036f}').contains(&char)) {
            return false;
        }
    }
    false
}

fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(char) = chars.next() {
        if char == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(char);
        }
    }
    out
}

fn basename(path: &str) -> String {
    path.rfind(['/', '\\']).map(|index| path[index + 1..].to_owned()).unwrap_or_else(|| path.to_owned())
}

fn encode_markdown_destination(path: &str) -> String {
    let mut out = String::new();
    for char in path.chars() {
        if is_encode_uri_safe(char) {
            out.push(char);
        } else {
            percent(&mut out, char);
        }
    }
    out.replace('(', "%28").replace(')', "%29").replace('#', "%23").replace('?', "%3F").replace('\\', "%5C")
}

fn is_encode_uri_safe(char: char) -> bool {
    char.is_ascii_alphanumeric() || matches!(char, ';' | ',' | '/' | '?' | ':' | '@' | '&' | '=' | '+' | '$' | '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')' | '#')
}

fn percent(out: &mut String, char: char) {
    let mut buf = [0; 4];
    for byte in char.encode_utf8(&mut buf).as_bytes() {
        out.push_str(&format!("%{byte:02X}"));
    }
}

fn decode_uri_component(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

fn has_scheme(path: &str) -> bool {
    let mut chars = path.chars();
    if !chars.next().is_some_and(|char| char.is_ascii_alphabetic()) {
        return false;
    }
    for char in chars {
        if char == ':' {
            return true;
        }
        if !(char.is_ascii_alphanumeric() || matches!(char, '+' | '.' | '-')) {
            return false;
        }
    }
    false
}

fn is_windows_drive(path: &str) -> bool {
    let mut chars = path.chars();
    chars.next().is_some_and(|char| char.is_ascii_alphabetic())
        && chars.next() == Some(':')
        && matches!(chars.next(), Some('\\' | '/'))
}

fn is_js_whitespace(char: char) -> bool {
    matches!(char, ' ' | '\t' | '\n' | '\r' | '\u{000c}' | '\u{000b}' | '\u{00a0}' | '\u{1680}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
        || ('\u{2000}'..='\u{200a}').contains(&char)
}

fn is_utf16_whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(is_js_whitespace)
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn slice_units(units: &[u16], start: usize, end: usize) -> String {
    String::from_utf16(&units[start.min(units.len())..end.min(units.len())]).unwrap_or_default()
}

fn nth(units: &[u16], index: usize) -> Option<u16> {
    units.get(index).copied()
}

#[cfg(test)]
pub fn serialize_composer_file_link(path: &str) -> String {
    let base = basename(path);
    let label = escape_label(&base);
    let destino = encode_markdown_destination(path);
    if needs_dot_slash_prefix(path) { format!("[{label}](./{destino})") } else { format!("[{label}]({destino})") }
}

#[cfg(test)]
fn escape_label(label: &str) -> String {
    let mut out = String::new();
    for char in label.chars() {
        if matches!(char, '\\' | '[' | ']' | '*' | '_') {
            out.push('\\');
        }
        out.push(char);
    }
    out
}
