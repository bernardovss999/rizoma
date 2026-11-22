//! Pergunta de compactação ao retomar uma sessão do Claude.
//! Espelha `packages/shared/src/claudeCompaction.ts`.

pub const COMPACT_ANSWER: &str = "Compact and continue";
pub const NEVER_ANSWER: &str = "Don't ask again";
pub const SUGGESTION_MIN_TOKENS: u64 = 200_000;

pub fn format_claude_resume_compaction_question(age_minutes: u64, estimated_tokens: u64) -> String {
    let age = if age_minutes >= 60 {
        format!("{}h {}m", age_minutes / 60, age_minutes % 60)
    } else {
        format!("{age_minutes}m")
    };
    format!(
        "This session is {age} old and uses {} tokens. Compact it before continuing?",
        en_us(estimated_tokens)
    )
}

pub fn is_claude_resume_compaction_question(question: &str) -> bool {
    compaction_age(question).is_some()
}

pub fn claude_resume_compaction_age(
    question_text_by_id: &[(&str, &str)],
    answers: &[(&str, &[&str])],
) -> Option<String> {
    for (id, chosen) in answers {
        let text = question_text_by_id
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, text)| *text)
            .unwrap_or(id);
        if let Some(age) = compaction_age(text) {
            if chosen.iter().any(|answer| *answer == COMPACT_ANSWER) {
                return Some(age);
            }
        }
    }
    None
}

fn compaction_age(question: &str) -> Option<String> {
    let rest = question.strip_prefix("This session is ")?;
    let (age, tail) = rest.split_once(" old and uses ")?;
    if !age_label(age) {
        return None;
    }
    let tokens = tail.strip_suffix(" tokens. Compact it before continuing?")?;
    if !token_group(tokens) {
        return None;
    }
    Some(age.to_owned())
}

fn age_label(age: &str) -> bool {
    if let Some(minutes) = age.strip_suffix('m') {
        if let Some((hours, minutes)) = minutes.split_once("h ") {
            return digits(hours) && digits(minutes);
        }
        return digits(minutes);
    }
    false
}

fn token_group(tokens: &str) -> bool {
    let mut parts = tokens.split(',');
    let Some(first) = parts.next() else { return false };
    if first.is_empty() || first.len() > 3 || !digits(first) {
        return false;
    }
    parts.all(|part| part.len() == 3 && digits(part))
}

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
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
