//! Título e corpo exibido de um plano em Markdown (`proposedPlanText.ts`).

fn heading_text(line: &str) -> Option<&str> {
    let trimmed = line.trim_start_matches(' ');
    let spaces = line.len() - trimmed.len();
    if spaces > 3 {
        return None;
    }
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some(rest.trim())
}

pub fn proposed_plan_title(plan: &str) -> Option<String> {
    for line in plan.split('\n') {
        if let Some(text) = heading_text(line.trim_end_matches('\r')) {
            if !text.is_empty() {
                return Some(text.to_owned());
            }
        }
    }
    None
}

pub fn strip_displayed_plan_markdown(plan: &str) -> String {
    let end = plan.trim_end();
    let lines: Vec<&str> = end.split('\n').map(|line| line.trim_end_matches('\r')).collect();
    let mut start = if lines.first().is_some_and(|line| heading_text(line).is_some()) { 1 } else { 0 };
    while lines.get(start).is_some_and(|line| line.trim().is_empty()) {
        start += 1;
    }
    if lines.get(start).and_then(|line| heading_text(line)).is_some_and(|text| text.eq_ignore_ascii_case("summary")) {
        start += 1;
        while lines.get(start).is_some_and(|line| line.trim().is_empty()) {
            start += 1;
        }
    }
    lines[start..].join("\n")
}
