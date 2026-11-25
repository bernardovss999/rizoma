//! JSON com comentário e vírgula sobrando, e o recorte do primeiro objeto.
//! Espelha `extractJsonObject` e o texto de `fromLenientJson` em
//! `packages/shared/src/schemaJson.ts`.

use serde_json::Value;

pub fn lenient_json(input: &str) -> Result<Value, String> {
    let stripped = strip_trailing_commas(&strip_comments(input));
    serde_json::from_str(&stripped).map_err(|error| error.to_string())
}

fn strip_comments(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '"' {
            out.push('"');
            index += 1;
            while index < chars.len() {
                let ch = chars[index];
                out.push(ch);
                index += 1;
                if ch == '\\' && index < chars.len() {
                    out.push(chars[index]);
                    index += 1;
                    continue;
                }
                if ch == '"' {
                    break;
                }
            }
            continue;
        }
        if chars[index] == '/' && chars.get(index + 1) == Some(&'/') {
            out.push(' ');
            index += 2;
            while index < chars.len() && chars[index] != '\n' && chars[index] != '\r' {
                index += 1;
            }
            continue;
        }
        if chars[index] == '/' && chars.get(index + 1) == Some(&'*') {
            out.push(' ');
            index += 2;
            while index + 1 < chars.len() && !(chars[index] == '*' && chars[index + 1] == '/') {
                index += 1;
            }
            if index + 1 < chars.len() {
                index += 2;
            }
            continue;
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

fn strip_trailing_commas(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '"' {
            out.push('"');
            index += 1;
            while index < chars.len() {
                let ch = chars[index];
                out.push(ch);
                index += 1;
                if ch == '\\' && index < chars.len() {
                    out.push(chars[index]);
                    index += 1;
                    continue;
                }
                if ch == '"' {
                    break;
                }
            }
            continue;
        }
        if chars[index] == ',' {
            let mut look = index + 1;
            while look < chars.len() && chars[look].is_whitespace() {
                look += 1;
            }
            if matches!(chars.get(look), Some('}' | ']')) {
                index += 1;
                continue;
            }
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

#[cfg(test)]
pub fn extract_json_object(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return trimmed.to_owned();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let Some(start) = chars.iter().position(|ch| *ch == '{') else {
        return trimmed.to_owned();
    };
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaping = false;
    for index in start..chars.len() {
        let ch = chars[index];
        if in_string {
            if escaping {
                escaping = false;
            } else if ch == '\\' {
                escaping = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        if ch == '"' {
            in_string = true;
            continue;
        }
        if ch == '{' {
            depth += 1;
            continue;
        }
        if ch == '}' {
            depth -= 1;
            if depth == 0 {
                return chars[start..=index].iter().collect();
            }
        }
    }
    chars[start..].iter().collect()
}
