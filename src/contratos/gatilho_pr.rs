//! Gatilho `@login`, `#123` e `!123` do compositor em pull request (`pullRequestComposerTrigger.ts`).
//! Posições em caracteres (não em unidades UTF-16); iguais para texto do plano básico.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PullRequestTriggerKind {
    Mention,
    Reference,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestComposerTrigger {
    pub kind: PullRequestTriggerKind,
    pub sigil: char,
    pub query: String,
    pub range_start: usize,
    pub range_end: usize,
}

#[derive(Clone, Debug, Default)]
pub struct PullRequestCompletionSupport {
    pub mentions: bool,
    pub reference_sigils: Vec<char>,
}

fn is_mark(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x05BF | 0x05C1..=0x05C2
        | 0x05C4..=0x05C5 | 0x05C7 | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670
        | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7..=0x06E8 | 0x06EA..=0x06ED
        | 0x0900..=0x0903 | 0x093A..=0x093C | 0x093E..=0x094F | 0x0951..=0x0957
        | 0x0962..=0x0963 | 0x0981..=0x0983 | 0x09BC | 0x09BE..=0x09CD | 0x0E31
        | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF
        | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F)
}

fn is_letter(c: char) -> bool {
    c.is_alphabetic() && !is_mark(c)
}

fn name_start(c: char) -> bool {
    is_letter(c) || c.is_numeric() || c == '_'
}

fn name_rest(c: char) -> bool {
    name_start(c) || is_mark(c) || c == '.' || c == '-'
}

/// `@login`, `#123` ou `!123` na ponta do cursor, se o host completa esse sinal.
pub fn detect_pull_request_composer_trigger(
    text: &str,
    cursor: usize,
    support: &PullRequestCompletionSupport,
) -> Option<PullRequestComposerTrigger> {
    let chars: Vec<char> = text.chars().collect();
    let end = cursor.min(chars.len());
    if let Some(next) = chars.get(end) {
        if !next.is_whitespace() {
            return None;
        }
    }
    let mut start = end;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let token = &chars[start..end];
    let (&first, rest) = token.split_first()?;
    match first {
        '@' => {
            let valid = match rest.split_first() {
                None => true,
                Some((&h, tail)) => name_start(h) && tail.iter().all(|&c| name_rest(c)),
            };
            if !valid || !support.mentions {
                return None;
            }
            Some(PullRequestComposerTrigger {
                kind: PullRequestTriggerKind::Mention,
                sigil: '@',
                query: rest.iter().collect(),
                range_start: start,
                range_end: end,
            })
        }
        '#' | '!' => {
            if !rest.iter().all(|&c| is_letter(c) || c.is_numeric() || c == '_' || c == '-')
                || !support.reference_sigils.contains(&first)
            {
                return None;
            }
            Some(PullRequestComposerTrigger {
                kind: PullRequestTriggerKind::Reference,
                sigil: first,
                query: rest.iter().collect(),
                range_start: start,
                range_end: end,
            })
        }
        _ => None,
    }
}

pub fn replace_text_range(text: &str, start: usize, end: usize, replacement: &str) -> (String, usize) {
    let chars: Vec<char> = text.chars().collect();
    let safe_start = start.min(chars.len());
    let safe_end = end.min(chars.len()).max(safe_start);
    let mut out: String = chars[..safe_start].iter().collect();
    out.push_str(replacement);
    out.extend(chars[safe_end..].iter());
    (out, safe_start + replacement.chars().count())
}

/// Troca o gatilho por `token` e deixa o cursor depois do espaço que o segue.
pub fn insert_pull_request_completion(
    text: &str,
    trigger: &PullRequestComposerTrigger,
    token: &str,
) -> (String, usize) {
    let followed_by_space = text
        .chars()
        .nth(trigger.range_end)
        .is_some_and(|c| c == ' ' || c == '\t');
    if !followed_by_space {
        return replace_text_range(text, trigger.range_start, trigger.range_end, &format!("{token} "));
    }
    let (out, cursor) = replace_text_range(text, trigger.range_start, trigger.range_end, token);
    (out, cursor + 1)
}

/// Chave que o debounce atrasa: sinal e busca (até 100 caracteres), ou `None` sem gatilho.
pub fn pull_request_completion_key(trigger: Option<&PullRequestComposerTrigger>) -> Option<String> {
    trigger.map(|t| format!("{}{}", t.sigil, t.query.chars().take(100).collect::<String>()))
}

/// Busca a enviar ao host; sem chave deste sinal, pede a lista sem busca (`None`).
pub fn debounced_pull_request_completion_search(sigil: char, debounced_key: Option<&str>) -> Option<String> {
    let rest = debounced_key?.strip_prefix(sigil)?;
    if rest.is_empty() { None } else { Some(rest.to_string()) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestMentionUser {
    pub login: String,
    pub name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestReferenceCandidate {
    pub reference: String,
    pub number: i64,
    pub title: String,
}

pub fn narrow_pull_request_mentions(
    users: &[PullRequestMentionUser],
    typed: &str,
    limit: usize,
) -> Vec<PullRequestMentionUser> {
    let needle = typed.to_lowercase();
    users
        .iter()
        .filter(|u| {
            u.login.to_lowercase().contains(&needle)
                || u.name.as_ref().is_some_and(|n| n.to_lowercase().contains(&needle))
        })
        .take(limit)
        .cloned()
        .collect()
}

pub fn narrow_pull_request_references(
    candidates: &[PullRequestReferenceCandidate],
    sigil: char,
    query: &str,
    limit: usize,
) -> Vec<PullRequestReferenceCandidate> {
    let needle = query.to_lowercase();
    candidates
        .iter()
        .filter(|c| {
            c.reference.starts_with(sigil)
                && (c.number.to_string().starts_with(&needle) || c.title.to_lowercase().contains(&needle))
        })
        .take(limit)
        .cloned()
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestCompletion {
    pub kind: PullRequestTriggerKind,
    pub token: String,
}

/// Opções do host para o gatilho, já estreitadas ao que foi digitado.
pub fn pull_request_completions(
    trigger: Option<&PullRequestComposerTrigger>,
    authors: &[PullRequestMentionUser],
    references: &[PullRequestReferenceCandidate],
    limit: usize,
) -> Vec<PullRequestCompletion> {
    let Some(t) = trigger else { return Vec::new() };
    match t.kind {
        PullRequestTriggerKind::Mention => narrow_pull_request_mentions(authors, &t.query, limit)
            .into_iter()
            .map(|a| PullRequestCompletion { kind: PullRequestTriggerKind::Mention, token: format!("@{}", a.login) })
            .collect(),
        PullRequestTriggerKind::Reference => narrow_pull_request_references(references, t.sigil, &t.query, limit)
            .into_iter()
            .map(|c| PullRequestCompletion { kind: PullRequestTriggerKind::Reference, token: c.reference })
            .collect(),
    }
}
