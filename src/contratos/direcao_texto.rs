//! Direção do texto (T3 `packages/shared/src/textDirection.ts`): `ltr`/`rtl` pela maioria das frases.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextDirection {
    Ltr,
    Rtl,
}

fn is_rtl_letter(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

// `\p{L}` aproximado por `is_alphabetic` sem dígitos.
fn is_letter(c: char) -> bool {
    c.is_alphabetic() && !c.is_numeric()
}

fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

pub fn has_right_to_left_letter(text: &str) -> bool {
    text.chars().any(is_rtl_letter)
}

fn majority(units: impl Iterator<Item = Option<TextDirection>>, tie: impl FnOnce() -> Option<TextDirection>) -> Option<TextDirection> {
    let (mut rtl, mut ltr) = (0usize, 0usize);
    let mut first = None;
    for d in units.flatten() {
        first.get_or_insert(d);
        if d == TextDirection::Rtl {
            rtl += 1;
        } else {
            ltr += 1;
        }
    }
    if rtl == ltr {
        return tie().or(first);
    }
    Some(if rtl > ltr { TextDirection::Rtl } else { TextDirection::Ltr })
}

fn word_direction(word: &str) -> Option<TextDirection> {
    let letter = word.chars().find(|c| is_letter(*c))?;
    Some(if is_rtl_letter(letter) { TextDirection::Rtl } else { TextDirection::Ltr })
}

fn majority_of_words(text: &str, tie: impl FnOnce() -> Option<TextDirection>) -> Option<TextDirection> {
    majority(text.split(is_js_space).map(word_direction), tie)
}

fn ends_with_abbreviation(before: &[char]) -> bool {
    if before.len() < 4 {
        return false;
    }
    let start = before.len() - 4;
    let tail: String = before[start..].iter().collect::<String>().to_ascii_lowercase();
    if tail != "e.g." && tail != "i.e." {
        return false;
    }
    start == 0 || !(before[start - 1].is_ascii_alphanumeric() || before[start - 1] == '_')
}

fn split_sentences(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if !is_js_space(c) {
            current.push(c);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && is_js_space(chars[j]) {
            j += 1;
        }
        let terminator = i > 0 && matches!(chars[i - 1], '.' | '!' | '?' | '\u{061F}') && !ends_with_abbreviation(&chars[..i]);
        if terminator {
            parts.push(std::mem::take(&mut current));
        } else {
            let mut k = i;
            while k < j {
                if chars[k] == '\n' {
                    parts.push(std::mem::take(&mut current));
                    while k < j && chars[k] == '\n' {
                        k += 1;
                    }
                } else {
                    current.push(chars[k]);
                    k += 1;
                }
            }
        }
        i = j;
    }
    parts.push(current);
    parts
}

pub fn text_direction(text: &str) -> Option<TextDirection> {
    if !has_right_to_left_letter(text) {
        return text.chars().any(is_letter).then_some(TextDirection::Ltr);
    }
    let sentences = split_sentences(text);
    majority(sentences.iter().map(|s| majority_of_words(s, || None)), || majority_of_words(text, || None))
}

fn find_run(chars: &[char], from: usize, needle: &[char]) -> Option<usize> {
    let last = chars.len().checked_sub(needle.len())?;
    (from..=last).find(|&p| chars[p..p + needle.len()] == *needle)
}

pub fn markdown_prose_direction(markdown: &str) -> Option<TextDirection> {
    let chars: Vec<char> = markdown.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' || c == '~' {
            let mut n = 0;
            while i + n < chars.len() && chars[i + n] == c {
                n += 1;
            }
            if n >= 3 {
                let end = find_run(&chars, i + n, &chars[i..i + n]).map(|p| p + n).unwrap_or(chars.len());
                out.push(' ');
                i = end;
                continue;
            }
            if c == '`' {
                let delim = &chars[i..i + n];
                let close = (i + n..chars.len()).find(|&p| {
                    p + n <= chars.len() && chars[p..p + n] == *delim && chars[p - 1] != '`' && chars.get(p + n) != Some(&'`')
                });
                if let Some(p) = close {
                    out.push(' ');
                    i = p + n;
                    continue;
                }
            }
        } else if c == 'h' {
            let rest: String = chars[i..].iter().take(8).collect();
            let prefix = if rest.starts_with("https://") {
                8
            } else if rest.starts_with("http://") {
                7
            } else {
                0
            };
            if prefix > 0 {
                let mut j = i + prefix;
                while j < chars.len() && !is_js_space(chars[j]) {
                    j += 1;
                }
                if j > i + prefix {
                    out.push(' ');
                    i = j;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    text_direction(&out)
}
