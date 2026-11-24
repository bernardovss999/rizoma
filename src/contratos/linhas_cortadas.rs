//! Nota no fim da linha de diff que o servidor cortou.
//! Espelha `packages/shared/src/diffCutLines.ts`.

const SUFFIX: &str = "more characters]";

pub fn cut_line_note(omitted_characters: u64) -> String {
    format!(" …[{} more characters]", en_us(omitted_characters))
}

pub fn cut_line_note_start(line: &str) -> Option<usize> {
    if !line.ends_with(SUFFIX) {
        return None;
    }
    let chars: Vec<char> = line.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == ' ' && chars.get(index + 1) == Some(&'…') && chars.get(index + 2) == Some(&'[') {
            let mut cursor = index + 3;
            let digits_start = cursor;
            while cursor < chars.len() && (chars[cursor].is_ascii_digit() || chars[cursor] == ',') {
                cursor += 1;
            }
            if cursor > digits_start && chars[cursor..].iter().collect::<String>() == format!(" {SUFFIX}") {
                return Some(index + 1);
            }
        }
        index += 1;
    }
    None
}

fn en_us(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
pub fn has_cut_lines(patch: &str) -> bool {
    patch.lines().any(|line| cut_line_note_start(line).is_some())
        || patch.split('\n').any(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            cut_line_note_start(line).is_some()
        })
}
