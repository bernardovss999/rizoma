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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathRange {
    pub start: usize,
    pub end: usize,
    pub source: String,
}

pub fn serialize_composer_file_link(path: &str) -> String {
    let base = basename(path);
    let label = escape_label(&base);
    let destino = encode_markdown_destination(path);
    if needs_dot_slash_prefix(path) { format!("[{label}](./{destino})") } else { format!("[{label}]({destino})") }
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

pub fn collect_composer_inline_tokens(text: &str, preserve: &[InlineToken]) -> Vec<InlineToken> {
    let units = utf16(text);
    let mut matches = collect_mentions(&units);
    collect_skills(&units, &mut matches);
    let text_len = units.len();
    for token in preserve {
        if token.end == text_len && slice_units(&units, token.start, token.end) == token.source && !matches.iter().any(|found| found.kind == token.kind && found.start == token.start && found.end == token.end) {
            matches.push(token.clone());
        }
    }
    let math = if matches.is_empty() { Vec::new() } else { composer_math_ranges(text, &matches) };
    matches.retain(|token| !math.iter().any(|formula| token.start < formula.end && token.end > formula.start));
    matches.sort_by_key(|token| token.start);
    matches
}

pub fn composer_math_ranges(text: &str, mentions: &[InlineToken]) -> Vec<MathRange> {
    let mut units = utf16(text);
    for mention in mentions {
        if mention.kind == "mention" && mention.source.starts_with('[') {
            for unit in units.iter_mut().take(mention.end).skip(mention.start) {
                *unit = 'x' as u16;
            }
        }
    }
    let masked = String::from_utf16(&units).unwrap_or_default();
    markdown_math_ranges(&masked).into_iter().map(|range| MathRange {
        source: slice_units(&utf16(text), range.start, range.end),
        ..range
    }).collect()
}

pub fn markdown_math_ranges(source: &str) -> Vec<MathRange> {
    let chars = char_index(source);
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if let Some(end) = delimited(&chars, index, '\\', '[', '\\', ']') {
            push_range(source, &chars, index, end, &mut ranges);
            index = end;
            continue;
        }
        if let Some(end) = delimited(&chars, index, '\\', '(', '\\', ')') {
            push_range(source, &chars, index, end, &mut ranges);
            index = end;
            continue;
        }
        if starts_with_char(&chars, index, '$') && starts_with_char(&chars, index + 1, '$') {
            if let Some(end) = find_double_dollar(&chars, index + 2) {
                push_range(source, &chars, index, end, &mut ranges);
                index = end;
                continue;
            }
        }
        if starts_with_char(&chars, index, '$') {
            if let Some(end) = find_single_dollar(&chars, index) {
                push_range(source, &chars, index, end, &mut ranges);
                index = end;
                continue;
            }
        }
        index += 1;
    }
    ranges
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

fn collect_skills(units: &[u16], matches: &mut Vec<InlineToken>) {
    let mut index = 0;
    while index < units.len() {
        if let Some(token) = skill_at(units, index) {
            let end = token.end;
            matches.push(token);
            index = end;
            continue;
        }
        index += 1;
    }
}

fn skill_at(units: &[u16], index: usize) -> Option<InlineToken> {
    let (token_at, cursor) = prefix_end(units, index)?;
    let (symbol, next) = utf16_char_at(units, cursor)?;
    if !is_currency(symbol) {
        return None;
    }
    let rest = slice_units(units, next, units.len());
    if currency_amount(&rest) {
        return None;
    }
    let body: String = rest.chars().take_while(|char| char.is_ascii_alphanumeric() || matches!(char, ':' | '_' | '-')).collect();
    if body.is_empty() || !body.chars().next().is_some_and(|char| char.is_ascii_alphanumeric()) || !body.chars().any(|char| char.is_ascii_alphabetic()) {
        return None;
    }
    let end = next + utf16_len(&body);
    if !is_utf16_whitespace(nth(units, end).unwrap_or(0)) {
        return None;
    }
    Some(InlineToken {
        kind: "skill",
        value: body,
        source: slice_units(units, token_at, end),
        start: token_at,
        end,
    })
}

fn currency_amount(rest: &str) -> bool {
    let mut chars = rest.chars();
    if !chars.next().is_some_and(|char| char.is_ascii_digit()) {
        return false;
    }
    let mut chars = rest.chars().skip(1).peekable();
    while chars.peek().is_some_and(|char| char.is_ascii_digit() || *char == '_') {
        chars.next();
    }
    if let Some(mark) = chars.peek().copied() {
        if matches!(mark, 'k' | 'K' | 'm' | 'M' | 'b' | 'B' | 't' | 'T') {
            chars.next();
        } else if matches!(mark, 'e' | 'E') {
            chars.next();
            if !chars.peek().is_some_and(|char| char.is_ascii_digit()) {
                return false;
            }
            while chars.peek().is_some_and(|char| char.is_ascii_digit()) {
                chars.next();
            }
        }
    }
    match chars.next() {
        None => true,
        Some(char) => is_js_whitespace(char),
    }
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

fn delimited(chars: &[(usize, char)], index: usize, slash: char, open: char, close_slash: char, close: char) -> Option<usize> {
    if chars.get(index)?.1 != slash || chars.get(index + 1)?.1 != open || odd_escape(chars, index) {
        return None;
    }
    let mut cursor = index + 2;
    while cursor + 1 < chars.len() {
        if chars[cursor].1 == close_slash && chars[cursor + 1].1 == close && !odd_escape(chars, cursor) {
            return Some(cursor + 2);
        }
        cursor += 1;
    }
    None
}

fn odd_escape(chars: &[(usize, char)], index: usize) -> bool {
    let mut count = 0;
    let mut cursor = index;
    while cursor > 0 && chars[cursor - 1].1 == '\\' {
        count += 1;
        cursor -= 1;
    }
    count % 2 == 1
}

fn find_double_dollar(chars: &[(usize, char)], from: usize) -> Option<usize> {
    let mut cursor = from;
    while cursor + 1 < chars.len() {
        if chars[cursor].1 == '$' && chars[cursor + 1].1 == '$' && !odd_escape(chars, cursor) {
            return Some(cursor + 2);
        }
        cursor += 1;
    }
    None
}

fn find_single_dollar(chars: &[(usize, char)], index: usize) -> Option<usize> {
    if chars.get(index + 1).is_some_and(|(_, char)| char.is_whitespace() || *char == '$') {
        return None;
    }
    let mut cursor = index + 1;
    while cursor < chars.len() && chars[cursor].1 != '\n' && chars[cursor].1 != '\r' {
        if chars[cursor].1 == '$' && !odd_escape(chars, cursor) && chars[cursor - 1].1 != ' ' {
            return Some(cursor + 1);
        }
        cursor += 1;
    }
    None
}

fn starts_with_char(chars: &[(usize, char)], index: usize, expected: char) -> bool {
    chars.get(index).is_some_and(|(_, char)| *char == expected)
}

fn push_range(source: &str, chars: &[(usize, char)], start: usize, end: usize, ranges: &mut Vec<MathRange>) {
    let from = chars[start].0;
    let to = chars.get(end).map(|(offset, _)| *offset).unwrap_or_else(|| utf16_len(source));
    ranges.push(MathRange { start: from, end: to, source: slice_units(&utf16(source), from, to) });
}

fn char_index(source: &str) -> Vec<(usize, char)> {
    let mut offset = 0;
    let mut out = Vec::new();
    for char in source.chars() {
        out.push((offset, char));
        offset += char.len_utf16();
    }
    out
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

fn is_currency(char: char) -> bool {
    matches!(char, '$' | '¢' | '£' | '¤' | '¥' | '֏' | '؋' | '฿' | '₡' | '₦' | '₩' | '₪' | '₫' | '€' | '₱' | '₲' | '₴' | '₵' | '₸' | '₹' | '₺' | '₼' | '₽' | '₾' | '₿' | '𑿝')
        || ('\u{20A0}'..='\u{20CF}').contains(&char)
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

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn slice_units(units: &[u16], start: usize, end: usize) -> String {
    String::from_utf16(&units[start.min(units.len())..end.min(units.len())]).unwrap_or_default()
}

fn nth(units: &[u16], index: usize) -> Option<u16> {
    units.get(index).copied()
}

fn utf16_char_at(units: &[u16], index: usize) -> Option<(char, usize)> {
    let unit = *units.get(index)?;
    if (0xD800..=0xDBFF).contains(&unit) {
        let low = *units.get(index + 1)?;
        let char = char::decode_utf16([unit, low]).next()?.ok()?;
        Some((char, index + 2))
    } else {
        Some((char::from_u32(u32::from(unit))?, index + 1))
    }
}

pub fn math_kind(class_name: Option<&str>) -> Option<&'static str> {
    let class_name = class_name.filter(|c| c.contains("language-math"))?;
    if class_name.contains("math-display") {
        Some("display")
    } else if class_name.contains("math-inline") {
        Some("inline")
    } else {
        None
    }
}
