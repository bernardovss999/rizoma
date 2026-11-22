//! Links de prompt (`packages/shared/src/promptLinks.ts`): `?prompt=&repo=&pr=&provider=&model=`.
//! O mapeamento de URL hospedada (`app.t3.codes`) fica fora: não há app em nuvem.

pub const PROMPT_LINK_MAX_PROMPT_LENGTH: usize = 8_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptLinkRepository {
    pub owner: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptLinkPullRequest {
    pub owner: String,
    pub name: String,
    pub number: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedPrompt {
    pub text: String,
    pub hidden_characters: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewThreadLink {
    New {
        prompt: LinkedPrompt,
        repository: Option<PromptLinkRepository>,
        provider: Option<String>,
        model: Option<String>,
    },
    PullRequest { pull_request: PromptLinkPullRequest, prompt: Option<LinkedPrompt> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptLinkError {
    PromptTooLong,
    PromptOnlyHidden,
    UnreadablePullRequest,
    MissingPrompt,
    UnreadableRepository,
}

pub fn prompt_link_error_message(error: PromptLinkError) -> String {
    match error {
        PromptLinkError::PromptTooLong => "Este prompt tem mais de 8.000 caracteres, então o Rizoma não o abriu.".into(),
        PromptLinkError::PromptOnlyHidden => "Este prompt só tinha caracteres ocultos e pode ser malicioso. O Rizoma não o abriu.".into(),
        PromptLinkError::UnreadablePullRequest => "Este link cita um pull request que o Rizoma não consegue ler.".into(),
        PromptLinkError::MissingPrompt => "Este link não tem prompt.".into(),
        PromptLinkError::UnreadableRepository => "Este link cita um repositório que o Rizoma não consegue ler.".into(),
    }
}

fn is_hidden(c: char) -> bool {
    matches!(c as u32,
        0x00..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F | 0x7F..=0x9F | 0xAD | 0x34F | 0x61C | 0x115F | 0x1160
        | 0x17B4 | 0x17B5 | 0x180B..=0x180F | 0x200B | 0x200C | 0x200E | 0x200F | 0x202A..=0x202E
        | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0D | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFFB
        | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0000..=0xE0FFF)
}

fn is_emoji_part(c: Option<char>) -> bool {
    matches!(c.map(|c| c as u32), Some(0x1F000..=0x1FAFF | 0x2190..=0x2BFF | 0xFE0F))
}

pub fn sanitize_linked_prompt(raw: &str) -> LinkedPrompt {
    let mut hidden = 0usize;
    let mut normalized = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                normalized.push('\n');
            }
            '\u{2028}' | '\u{2029}' => normalized.push('\n'),
            c if is_hidden(c) => hidden += 1,
            c => normalized.push(c),
        }
    }
    let visible: Vec<char> = normalized.chars().collect();
    let mut text = String::new();
    for (i, &c) in visible.iter().enumerate() {
        if c == '\u{200D}' {
            let prev = i.checked_sub(1).map(|p| visible[p]);
            if !(is_emoji_part(prev) && is_emoji_part(visible.get(i + 1).copied())) {
                hidden += 1;
                continue;
            }
        }
        text.push(c);
    }
    LinkedPrompt { text: text.trim().to_string(), hidden_characters: hidden }
}

fn repository_of(owner: &str, name: &str) -> Option<PromptLinkRepository> {
    let trimmed = if name.len() >= 4 && name.is_char_boundary(name.len() - 4) && name[name.len() - 4..].eq_ignore_ascii_case(".git") {
        &name[..name.len() - 4]
    } else {
        name
    };
    let owner_ok = !owner.is_empty()
        && owner.len() <= 39
        && owner.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let name_ok = !trimmed.is_empty()
        && trimmed.len() <= 100
        && trimmed.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && !trimmed.chars().all(|c| c == '.');
    (owner_ok && name_ok).then(|| PromptLinkRepository { owner: owner.into(), name: trimmed.into() })
}

fn strip_github(value: &str) -> Option<&str> {
    for prefix in ["https://www.github.com/", "http://www.github.com/", "https://github.com/", "http://github.com/"] {
        if value.len() >= prefix.len() && value.is_char_boundary(prefix.len()) && value[..prefix.len()].eq_ignore_ascii_case(prefix) {
            return Some(&value[prefix.len()..]);
        }
    }
    None
}

pub fn parse_prompt_link_repository(value: &str) -> Option<PromptLinkRepository> {
    let trimmed = value.trim();
    let parts: Vec<&str> = if let Some(rest) = strip_github(trimmed) {
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        if rest.contains(['?', '#']) {
            return None;
        }
        rest.split('/').collect()
    } else {
        if trimmed.chars().any(char::is_whitespace) {
            return None;
        }
        trimmed.split('/').collect()
    };
    match parts.as_slice() {
        [owner, name] => repository_of(owner, name),
        _ => None,
    }
}

fn parse_pull_request(value: &str) -> Option<PromptLinkPullRequest> {
    let trimmed = value.trim();
    let normalized;
    let (owner, name, number) = if let Some(rest) = strip_github(trimmed) {
        let rest = rest.split(['?', '#']).next().unwrap_or("");
        let parts: Vec<&str> = rest.split('/').collect();
        match parts.as_slice() {
            [owner, name, "pull", number, ..] => (*owner, *name, *number),
            _ => return None,
        }
    } else {
        if trimmed.chars().any(char::is_whitespace) || trimmed.matches('#').count() > 1 {
            return None;
        }
        normalized = trimmed.replacen('#', "/", 1);
        let parts: Vec<&str> = normalized.split('/').collect();
        match parts.as_slice() {
            [owner, name, number] => (*owner, *name, *number),
            _ => return None,
        }
    };
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let number: u64 = number.parse().ok()?;
    let repository = repository_of(owner, name)?;
    (number > 0 && number <= 9_007_199_254_740_991)
        .then(|| PromptLinkPullRequest { owner: repository.owner, name: repository.name, number })
}

pub fn prompt_link_pull_request_url(pr: &PromptLinkPullRequest) -> String {
    format!("https://github.com/{}/{}/pull/{}", pr.owner, pr.name, pr.number)
}

fn percent_decode_form(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() && bytes[i + 1].is_ascii_hexdigit() && bytes[i + 2].is_ascii_hexdigit() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("00");
                out.push(u8::from_str_radix(hex, 16).unwrap_or(b'%'));
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn form_encode(value: &str) -> String {
    let mut out = String::new();
    for &b in value.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(b as char),
            b' ' => out.push('+'),
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn params_of(search: &str) -> Vec<(String, String)> {
    let query = search.strip_prefix('?').unwrap_or(search);
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((k, v)) => (percent_decode_form(k), percent_decode_form(v)),
            None => (percent_decode_form(pair), String::new()),
        })
        .collect()
}

fn get<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn read_prompt(params: &[(String, String)]) -> Result<Option<LinkedPrompt>, PromptLinkError> {
    let Some(raw) = get(params, "prompt") else { return Ok(None) };
    if raw.encode_utf16().count() > PROMPT_LINK_MAX_PROMPT_LENGTH {
        return Err(PromptLinkError::PromptTooLong);
    }
    let prompt = sanitize_linked_prompt(raw);
    if prompt.text.is_empty() && prompt.hidden_characters > 0 {
        return Err(PromptLinkError::PromptOnlyHidden);
    }
    Ok((!prompt.text.is_empty()).then_some(prompt))
}

fn optional_param(params: &[(String, String)], key: &str) -> Option<String> {
    get(params, key).map(str::trim).filter(|v| !v.is_empty()).map(String::from)
}

pub fn parse_new_thread_link(search: &str) -> Result<NewThreadLink, PromptLinkError> {
    let params = params_of(search);
    let prompt = read_prompt(&params)?;
    if let Some(pr) = get(&params, "pr") {
        let pull_request = parse_pull_request(pr).ok_or(PromptLinkError::UnreadablePullRequest)?;
        return Ok(NewThreadLink::PullRequest { pull_request, prompt });
    }
    let prompt = prompt.ok_or(PromptLinkError::MissingPrompt)?;
    let repository = match get(&params, "repo") {
        None => None,
        Some(repo) => Some(parse_prompt_link_repository(repo).ok_or(PromptLinkError::UnreadableRepository)?),
    };
    Ok(NewThreadLink::New {
        prompt,
        repository,
        provider: optional_param(&params, "provider").map(|p| p.to_lowercase()),
        model: optional_param(&params, "model"),
    })
}

pub fn parse_thread_link_prompt(search: &str) -> Result<Option<LinkedPrompt>, PromptLinkError> {
    read_prompt(&params_of(search))
}

pub fn without_prompt_link_params(search: &str) -> String {
    let rest: Vec<String> = params_of(search)
        .into_iter()
        .filter(|(k, _)| !["prompt", "repo", "pr", "provider", "model"].contains(&k.as_str()))
        .map(|(k, v)| format!("{}={}", form_encode(&k), form_encode(&v)))
        .collect();
    if rest.is_empty() { String::new() } else { format!("?{}", rest.join("&")) }
}

pub fn build_new_thread_link(prompt: &str, repository: Option<&PromptLinkRepository>, provider: Option<&str>, model: Option<&str>) -> String {
    let mut query = format!("prompt={}", form_encode(prompt));
    if let Some(repo) = repository {
        query.push_str(&format!("&repo={}", form_encode(&format!("{}/{}", repo.owner, repo.name))));
    }
    if let Some(provider) = provider.filter(|p| !p.is_empty()) {
        query.push_str(&format!("&provider={}", form_encode(provider)));
        if let Some(model) = model.filter(|m| !m.is_empty()) {
            query.push_str(&format!("&model={}", form_encode(model)));
        }
    }
    format!("?{query}")
}

pub fn prompt_link_deep_link(app_path: &str, scheme: &str) -> String {
    let (path, search) = match app_path.find('?') {
        Some(i) => (&app_path[..i], &app_path[i..]),
        None => (app_path, ""),
    };
    let host = if path == "/new" { "new".to_string() } else { format!("threads{path}") };
    format!("{scheme}://{host}{search}")
}

/// Mapeia `t3code://new?...` e `t3code-dev://threads/<env>/<thread>` para o caminho interno.
pub fn prompt_link_app_path(value: &str) -> Option<String> {
    let (scheme, rest) = value.split_once("://")?;
    let scheme_ok = scheme == "t3code"
        || scheme.strip_prefix("t3code-").is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase()));
    if !scheme_ok {
        return None;
    }
    let (before, search) = match rest.find('?') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let (host, path) = match before.find('/') {
        Some(i) => (&before[..i], &before[i..]),
        None => (before, ""),
    };
    if host == "new" && (path.is_empty() || path == "/") {
        return Some(format!("/new{search}"));
    }
    if host == "threads" {
        let parts: Vec<&str> = path.strip_prefix('/')?.trim_end_matches('/').split('/').collect();
        if let [env, thread] = parts.as_slice() {
            if !env.is_empty() && !thread.is_empty() {
                return Some(format!("/{env}/{thread}{search}"));
            }
        }
    }
    None
}
