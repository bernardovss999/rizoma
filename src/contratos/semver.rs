//! Comparação e faixa de semver do T3.
//! Espelha `packages/shared/src/semver.ts`.
//!
//! O teste que reexecuta o fonte com `Function()` fica no runtime JavaScript.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedSemver {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub prerelease: Vec<String>,
}

pub fn normalize_semver_version(version: &str) -> String {
    let without_build = version.trim().split('+').next().unwrap_or("");
    let mut parts = without_build.split('-');
    let main = parts.next().unwrap_or("");
    let prerelease = parts.collect::<Vec<_>>().join("-");
    let mut segments: Vec<&str> = main.split('.').map(str::trim).filter(|segment| !segment.is_empty()).collect();
    while !segments.is_empty() && segments.len() < 3 {
        segments.push("0");
    }
    if prerelease.is_empty() {
        segments.join(".")
    } else {
        format!("{}-{prerelease}", segments.join("."))
    }
}

pub fn parse_semver(value: &str) -> Option<ParsedSemver> {
    let normalized = normalize_semver_version(value);
    let normalized = normalized.strip_prefix('v').unwrap_or(&normalized);
    let mut parts = normalized.split('-');
    let main = parts.next().unwrap_or("");
    let prerelease = parts.collect::<Vec<_>>().join("-");
    let segments: Vec<&str> = main.split('.').collect();
    if segments.len() != 3 {
        return None;
    }
    Some(ParsedSemver {
        major: numeric(segments[0])?,
        minor: numeric(segments[1])?,
        patch: numeric(segments[2])?,
        prerelease: prerelease_segments(&prerelease),
    })
}

pub fn compare_semver_versions(left: &str, right: &str) -> i32 {
    let (Some(left_parsed), Some(right_parsed)) = (parse_semver(left), parse_semver(right)) else {
        return order(left.cmp(right));
    };
    if left_parsed.major != right_parsed.major {
        return sign(left_parsed.major, right_parsed.major);
    }
    if left_parsed.minor != right_parsed.minor {
        return sign(left_parsed.minor, right_parsed.minor);
    }
    if left_parsed.patch != right_parsed.patch {
        return sign(left_parsed.patch, right_parsed.patch);
    }
    if left_parsed.prerelease.is_empty() && right_parsed.prerelease.is_empty() {
        return 0;
    }
    if left_parsed.prerelease.is_empty() {
        return 1;
    }
    if right_parsed.prerelease.is_empty() {
        return -1;
    }
    let length = left_parsed.prerelease.len().max(right_parsed.prerelease.len());
    for index in 0..length {
        match (left_parsed.prerelease.get(index), right_parsed.prerelease.get(index)) {
            (None, Some(_)) => return -1,
            (Some(_), None) => return 1,
            (Some(left_id), Some(right_id)) => {
                let comparison = compare_identifier(left_id, right_id);
                if comparison != 0 {
                    return comparison;
                }
            }
            (None, None) => {}
        }
    }
    0
}

pub fn satisfies_semver_range(raw_version: &str, range: &str) -> bool {
    let normalized = raw_version.trim().trim_start_matches('v');
    let Some(version) = version_triple(normalized) else {
        return false;
    };
    range.split("||").any(|group| {
        let compact = tighten_operator_space(group.trim());
        let comparators: Vec<&str> = compact.split_whitespace().filter(|part| !part.is_empty()).collect();
        if comparators.is_empty() {
            return false;
        }
        comparators.iter().all(|comparator| comparator_matches(version, comparator.trim()))
    })
}

#[derive(Clone, Copy)]
struct Triple {
    major: u64,
    minor: u64,
    patch: u64,
}

fn version_triple(version: &str) -> Option<Triple> {
    let rest = version.split('-').next().unwrap_or(version);
    let mut parts = rest.split('.');
    let major = numeric(parts.next()?)?;
    let minor = match parts.next() {
        Some(part) => numeric(part)?,
        None => 0,
    };
    let patch = match parts.next() {
        Some(part) => numeric(part)?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some(Triple { major, minor, patch })
}

fn comparator_matches(version: Triple, comparator: &str) -> bool {
    let comparator = comparator.trim();
    let Some((operator, number)) = split_operator(comparator) else {
        return false;
    };
    let number = number.trim().trim_start_matches('v');
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.') {
        return false;
    }
    let mut specified_minor = false;
    let mut specified_patch = false;
    let mut parts = number.split('.');
    let Some(major) = parts.next().and_then(numeric) else {
        return false;
    };
    let minor = match parts.next() {
        Some(part) => {
            specified_minor = true;
            let Some(value) = numeric(part) else { return false };
            value
        }
        None => 0,
    };
    let patch = match parts.next() {
        Some(part) => {
            specified_patch = true;
            let Some(value) = numeric(part) else { return false };
            value
        }
        None => 0,
    };
    if parts.next().is_some() {
        return false;
    }
    let compared = if version.major != major {
        sign(version.major, major)
    } else if version.minor != minor {
        sign(version.minor, minor)
    } else {
        sign(version.patch, patch)
    };
    match operator {
        "^" => {
            if compared < 0 {
                return false;
            }
            if major > 0 || !specified_minor {
                return version.major == major;
            }
            if minor > 0 || !specified_patch {
                return version.major == 0 && version.minor == minor;
            }
            version.major == 0 && version.minor == 0 && version.patch == patch
        }
        ">=" => compared >= 0,
        ">" => compared > 0,
        "<=" => compared <= 0,
        "<" => compared < 0,
        "=" => compared == 0,
        _ => false,
    }
}

fn tighten_operator_space(group: &str) -> String {
    let chars: Vec<char> = group.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        let operator = operator_at(&chars, index);
        if let Some(length) = operator {
            let mut look = index + length;
            let spaces = look;
            while look < chars.len() && chars[look].is_whitespace() {
                look += 1;
            }
            let version_ahead = chars.get(look) == Some(&'v') || chars.get(look).is_some_and(|ch| ch.is_ascii_digit());
            out.extend(chars[index..index + length].iter());
            index += length;
            if version_ahead {
                index = look;
            } else if spaces != look {
                out.extend(chars[spaces..look].iter());
                index = look;
            }
            continue;
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

fn operator_at(chars: &[char], index: usize) -> Option<usize> {
    if chars.get(index..index + 2) == Some(&['>', '=']) || chars.get(index..index + 2) == Some(&['<', '=']) {
        return Some(2);
    }
    matches!(chars.get(index), Some('^' | '>' | '<' | '=')).then_some(1)
}

fn prerelease_segments(prerelease: &str) -> Vec<String> {
    if prerelease.is_empty() {
        return Vec::new();
    }
    prerelease.split('.').map(str::trim).filter(|segment| !segment.is_empty()).map(str::to_owned).collect()
}

fn numeric(segment: &str) -> Option<u64> {
    if segment.is_empty() || !segment.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    segment.parse().ok()
}

fn split_operator(comparator: &str) -> Option<(&str, &str)> {
    for candidate in [">=", "<=", "^", ">", "<", "="] {
        if let Some(rest) = comparator.strip_prefix(candidate) {
            return Some((candidate, rest));
        }
    }
    Some(("=", comparator))
}

fn compare_identifier(left: &str, right: &str) -> i32 {
    match (numeric_bigint(left), numeric_bigint(right)) {
        (Some(left), Some(right)) => match left.len().cmp(&right.len()) {
            std::cmp::Ordering::Equal => order(left.cmp(&right)),
            other => order(other),
        },
        (Some(_), None) => -1,
        (None, Some(_)) => 1,
        (None, None) => order(left.cmp(right)),
    }
}

fn order(order: std::cmp::Ordering) -> i32 {
    match order {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

fn numeric_bigint(value: &str) -> Option<Vec<u8>> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let trimmed = value.trim_start_matches('0');
    Some(if trimmed.is_empty() { vec![b'0'] } else { trimmed.as_bytes().to_vec() })
}

fn sign(left: u64, right: u64) -> i32 {
    order(left.cmp(&right))
}
