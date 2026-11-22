//! Apaga o frontmatter inicial sem deslocar o restante do markdown.
//! Espelha `packages/shared/src/markdownFrontmatter.ts`.

pub fn mask_markdown_frontmatter(markdown: &str) -> String {
    let Some(end) = frontmatter_end(markdown) else {
        return markdown.to_owned();
    };
    let chars: Vec<char> = markdown.chars().collect();
    let mut out = String::new();
    for (index, ch) in chars.iter().enumerate() {
        if index < end && *ch != '\r' && *ch != '\n' {
            out.push(' ');
        } else {
            out.push(*ch);
        }
    }
    out
}

fn frontmatter_end(markdown: &str) -> Option<usize> {
    let chars: Vec<char> = markdown.chars().collect();
    let mut index = usize::from(chars.first() == Some(&'\u{FEFF}'));
    if chars.get(index..index + 3) != Some(&['-', '-', '-']) {
        return None;
    }
    index += 3;
    while matches!(chars.get(index), Some(' ' | '\t')) {
        index += 1;
    }
    index += newline_len(chars.get(index..)?)?;
    let mut cursor = index;
    loop {
        if let Some(end) = closing_fence(&chars, cursor) {
            return Some(end);
        }
        while cursor < chars.len() && chars[cursor] != '\n' && chars[cursor] != '\r' {
            cursor += 1;
        }
        if cursor >= chars.len() {
            return None;
        }
        cursor += newline_len(chars.get(cursor..)?)?;
    }
}

fn closing_fence(chars: &[char], index: usize) -> Option<usize> {
    if !fence_at(chars, index) {
        return None;
    }
    let mut end = index + 3;
    while matches!(chars.get(end), Some(' ' | '\t')) {
        end += 1;
    }
    if end == chars.len() || chars.get(end..).is_some_and(|rest| newline_len(rest).is_some()) {
        Some(end)
    } else {
        None
    }
}

fn fence_at(chars: &[char], index: usize) -> bool {
    matches!(chars.get(index..index + 3), Some(['-', '-', '-'] | ['.', '.', '.']))
}

fn newline_len(chars: &[char]) -> Option<usize> {
    match chars {
        ['\r', '\n', ..] => Some(2),
        ['\n', ..] | ['\r', ..] => Some(1),
        _ => None,
    }
}
