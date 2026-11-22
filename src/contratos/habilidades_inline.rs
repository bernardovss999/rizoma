//! Token `$habilidade` no texto do compositor.
//! Espelha `packages/shared/src/inlineSkills.ts`.
//!
//! `$100` e `$1k` continuam preço. O nome tem de conter uma letra.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineSkillMatch<Skill> {
    pub start: usize,
    pub end: usize,
    pub skill: Skill,
    pub raw_text: String,
}

pub fn format_provider_skill_display_name(name: &str, display_name: Option<&str>) -> String {
    display_name.map(str::trim).filter(|text| !text.is_empty()).unwrap_or(name).to_owned()
}

pub fn match_inline_skills<'a, Skill: Clone>(
    text: &str,
    skills: &'a [Skill],
    name_of: impl Fn(&Skill) -> &str,
) -> Vec<InlineSkillMatch<Skill>> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut seen: Vec<(String, Option<usize>)> = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let boundary = index == 0 || is_js_space(chars[index - 1]);
        if boundary && is_currency(chars[index]) {
            if let Some((name_end, name)) = skill_name(&chars, index + 1) {
                let cached = seen.iter().find(|(cached, _)| cached == &name).map(|(_, skill)| *skill);
                let skill_index = if let Some(cached) = cached {
                    cached
                } else {
                    let resolved = skills.iter().position(|skill| name_of(skill) == name);
                    seen.push((name.clone(), resolved));
                    resolved
                };
                if let Some(skill_index) = skill_index {
                    let start = index;
                    found.push(InlineSkillMatch {
                        start,
                        end: name_end,
                        skill: skills[skill_index].clone(),
                        raw_text: format!("${name}"),
                    });
                }
                index = name_end;
                continue;
            }
        }
        index += 1;
    }
    found
}

fn skill_name(chars: &[char], start: usize) -> Option<(usize, String)> {
    if money_ahead(chars, start) {
        return None;
    }
    if start >= chars.len() || !is_name_start(chars[start]) {
        return None;
    }
    let mut end = start + 1;
    while end < chars.len() && is_name_char(chars[end]) {
        end += 1;
    }
    if end < chars.len() && !is_js_space(chars[end]) {
        return None;
    }
    let name: String = chars[start..end].iter().collect();
    if !name.chars().any(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }
    Some((end, name))
}

fn money_ahead(chars: &[char], start: usize) -> bool {
    if start >= chars.len() || !chars[start].is_ascii_digit() {
        return false;
    }
    let mut cursor = start + 1;
    while cursor < chars.len() && (chars[cursor].is_ascii_digit() || chars[cursor] == '_') {
        cursor += 1;
    }
    if cursor < chars.len() && matches!(chars[cursor], 'k' | 'K' | 'm' | 'M' | 'b' | 'B' | 't' | 'T') {
        cursor += 1;
    } else if cursor + 1 < chars.len() && matches!(chars[cursor], 'e' | 'E') && chars[cursor + 1].is_ascii_digit() {
        cursor += 2;
        while cursor < chars.len() && chars[cursor].is_ascii_digit() {
            cursor += 1;
        }
    }
    cursor == chars.len() || is_js_space(chars[cursor])
}

fn is_name_start(ch: char) -> bool {
    ch.is_ascii_alphanumeric()
}

fn is_name_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, ':' | '_' | '-')
}

fn is_currency(ch: char) -> bool {
    matches!(
        ch,
        '$' | '¢' | '£' | '¤' | '¥' | '֏' | '؋' | '฿' | '₡' | '₣' | '₤' | '₦' | '₩' | '₪' | '₫'
            | '€' | '₭' | '₮' | '₱' | '₲' | '₴' | '₵' | '₸' | '₹' | '₺' | '₼' | '₽' | '₾' | '₿'
    )
}

fn is_js_space(ch: char) -> bool {
    matches!(
        ch,
        '\t' | '\n' | '\u{000B}' | '\u{000C}' | '\r' | ' ' | '\u{00A0}' | '\u{FEFF}' | '\u{1680}'
            | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    ) || ('\u{2000}'..='\u{200A}').contains(&ch)
}
