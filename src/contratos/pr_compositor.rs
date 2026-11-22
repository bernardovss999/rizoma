//! Busca de pull request no compositor, com os já ligados na frente (`composerPullRequestMatches.ts`).

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerPullRequest {
    pub project_id: String,
    pub host: String,
    pub repository: String,
    pub number: i64,
    pub url: String,
    pub title: String,
    pub head_branch: String,
    pub base_branch: String,
    pub state: String,
    pub is_draft: bool,
    pub updated_at: String,
}

#[derive(Clone, Debug)]
pub struct PullRequestLink {
    pub host: String,
    pub repository: String,
    pub number: i64,
    pub url: String,
    pub source: String,
    pub linked_at: String,
    pub title: Option<String>,
    pub head_branch: Option<String>,
    pub base_branch: Option<String>,
    pub state: Option<String>,
    pub is_draft: Option<bool>,
    pub snapshot_updated_at: Option<String>,
    pub has_snapshot: bool,
}

pub fn composer_pull_requests_from_links(links: &[PullRequestLink], project_id: &str) -> Vec<ComposerPullRequest> {
    links.iter().filter(|link| link.source != "stack-dismissed" && link.has_snapshot).map(|link| ComposerPullRequest {
        project_id: project_id.to_owned(),
        host: link.host.clone(),
        repository: link.repository.clone(),
        number: link.number,
        url: link.url.clone(),
        title: link.title.clone().unwrap_or_default(),
        head_branch: link.head_branch.clone().unwrap_or_default(),
        base_branch: link.base_branch.clone().unwrap_or_default(),
        state: link.state.clone().unwrap_or_default(),
        is_draft: link.is_draft.unwrap_or(false),
        updated_at: link.snapshot_updated_at.clone().unwrap_or_else(|| link.linked_at.clone()),
    }).collect()
}

fn key_of(entry: &ComposerPullRequest) -> String {
    format!("{}/{}#{}", entry.host.trim().to_lowercase(), entry.repository.trim().to_lowercase(), entry.number)
}

fn updated_ms(value: &str) -> i64 {
    parse_instant_ms(value).unwrap_or(0)
}

fn parse_instant_ms(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    if bytes.len() < 10 { return None; }
    let year: i32 = value.get(0..4)?.parse().ok()?;
    let month: u32 = value.get(5..7)?.parse().ok()?;
    let day: u32 = value.get(8..10)?.parse().ok()?;
    if value.len() == 10 {
        return Some(civil_ms(year, month, day, 0, 0, 0, 0));
    }
    if bytes.get(10) != Some(&b'T') { return None; }
    let hour: u32 = value.get(11..13)?.parse().ok()?;
    let minute: u32 = value.get(14..16)?.parse().ok()?;
    let second: u32 = value.get(17..19)?.parse().ok()?;
    let mut index = 19;
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        while bytes.get(index).is_some_and(|c| c.is_ascii_digit()) { index += 1; }
    }
    let rest = &value[index..];
    let offset_minutes: i32 = if rest.is_empty() || rest == "Z" {
        0
    } else if let Some(sign) = rest.strip_prefix('+').or_else(|| rest.strip_prefix('-')) {
        let negative = rest.starts_with('-');
        let hours: i32 = sign.get(0..2)?.parse().ok()?;
        let minutes: i32 = if sign.len() >= 5 { sign.get(3..5)?.parse().ok()? } else { 0 };
        let total = hours * 60 + minutes;
        if negative { -total } else { total }
    } else {
        return None;
    };
    Some(civil_ms(year, month, day, hour, minute, second, 0) - offset_minutes as i64 * 60_000)
}

fn civil_ms(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32, _millis: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy as u64;
    let days = era * 146097 + doe as i64 - 719468;
    days * 86_400_000 + hour as i64 * 3_600_000 + minute as i64 * 60_000 + second as i64 * 1000
}

pub fn filter_composer_pull_request_matches(entries: &[ComposerPullRequest], linked: &[ComposerPullRequest], project_id: &str, repository: &str, query: &str, limit: usize) -> Vec<ComposerPullRequest> {
    let repository = repository.trim().to_lowercase();
    let linked: Vec<&ComposerPullRequest> = linked.iter().filter(|entry| entry.number.to_string().contains(query)).collect();
    let linked_keys: Vec<String> = linked.iter().map(|entry| key_of(entry)).collect();
    let matching: Vec<&ComposerPullRequest> = entries.iter().filter(|entry| {
        entry.project_id == project_id && entry.repository.trim().to_lowercase() == repository && entry.number.to_string().contains(query)
    }).collect();
    let mut unique: Vec<&ComposerPullRequest> = Vec::new();
    for entry in matching.into_iter().chain(linked.iter().copied()) {
        let key = key_of(entry);
        if unique.iter().all(|kept| key_of(kept) != key) {
            unique.push(entry);
        }
    }
    unique.sort_by(|left, right| {
        let exact = (right.number.to_string() == query) as u8;
        let exact_left = (left.number.to_string() == query) as u8;
        let linked_right = linked_keys.iter().any(|key| key == &key_of(right)) as u8;
        let linked_left = linked_keys.iter().any(|key| key == &key_of(left)) as u8;
        exact.cmp(&exact_left).then(linked_right.cmp(&linked_left)).then(updated_ms(&right.updated_at).cmp(&updated_ms(&left.updated_at)))
    });
    unique.into_iter().take(limit).cloned().collect()
}

pub fn with_linked_composer_pull_requests_first(matches: &[ComposerPullRequest], linked: &[ComposerPullRequest], query: &str, limit: usize) -> Vec<ComposerPullRequest> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_owned).collect();
    let mut front = Vec::new();
    for entry in linked {
        if let Some(found) = matches.iter().find(|candidate| key_of(candidate) == key_of(entry)) {
            front.push(found.clone());
            continue;
        }
        let text = format!("#{} {} {} {}", entry.number, entry.title, entry.repository, entry.head_branch).to_lowercase();
        if words.iter().all(|word| text.contains(word)) {
            front.push(entry.clone());
        }
    }
    let front_keys: Vec<String> = front.iter().map(key_of).collect();
    front.extend(matches.iter().filter(|entry| front_keys.iter().all(|key| key != &key_of(entry))).cloned());
    front.truncate(limit);
    front
}
