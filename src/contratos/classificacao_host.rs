//! Host público, privado, loopback e Tailscale (`hostClassification.ts`).

pub fn normalize_hostname(host: &str) -> String {
    let lower = host.to_lowercase();
    let lower = lower.strip_prefix('[').unwrap_or(&lower);
    let lower = lower.strip_suffix(']').unwrap_or(lower);
    lower.trim_end_matches('.').to_string()
}

fn parse_ipv4(host: &str) -> Option<[u8; 4]> {
    let normalized = normalize_hostname(host);
    let parts: Vec<&str> = normalized.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut out = [0u8; 4];
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() {
            out[index] = 0;
            continue;
        }
        if part.len() > 1 && part.starts_with('0') {
            // `Number("08")` ainda é 8. O texto longo demais não cabe em u8.
        }
        let value: u16 = part.parse().ok()?;
        if value > 255 {
            return None;
        }
        out[index] = value as u8;
    }
    Some(out)
}

fn parse_ipv4_mapped(host: &str) -> Option<[u8; 4]> {
    let normalized = normalize_hostname(host);
    let suffix = normalized.strip_prefix("::ffff:")?;
    if let Some(dotted) = parse_ipv4(suffix) {
        return Some(dotted);
    }
    let hextets: Vec<&str> = suffix.split(':').collect();
    if hextets.len() != 2 || hextets.iter().any(|part| !hex_hextet(part)) {
        return None;
    }
    let high = u16::from_str_radix(hextets[0], 16).ok()?;
    let low = u16::from_str_radix(hextets[1], 16).ok()?;
    Some([(high >> 8) as u8, (high & 0xff) as u8, (low >> 8) as u8, (low & 0xff) as u8])
}

fn hex_hextet(part: &str) -> bool {
    !part.is_empty() && part.len() <= 4 && part.chars().all(|c| c.is_ascii_hexdigit())
}

fn parse_ipv6(host: &str) -> Option<[u16; 8]> {
    let normalized = normalize_hostname(host);
    if !normalized.contains(':') {
        return None;
    }
    let halves: Vec<&str> = normalized.split("::").collect();
    if halves.len() > 2 {
        return None;
    }
    let head: Vec<&str> = if halves[0].is_empty() { Vec::new() } else { halves[0].split(':').collect() };
    let tail: Vec<&str> = if halves.len() == 2 && !halves[1].is_empty() {
        halves[1].split(':').collect()
    } else {
        Vec::new()
    };
    if head.iter().chain(tail.iter()).any(|part| !hex_hextet(part)) {
        return None;
    }
    let missing = 8isize - head.len() as isize - tail.len() as isize;
    if (halves.len() == 1 && missing != 0) || (halves.len() == 2 && missing < 1) {
        return None;
    }
    let mut out = [0u16; 8];
    let mut index = 0;
    for part in &head {
        out[index] = u16::from_str_radix(part, 16).ok()?;
        index += 1;
    }
    index += missing as usize;
    for part in &tail {
        out[index] = u16::from_str_radix(part, 16).ok()?;
        index += 1;
    }
    Some(out)
}

fn ipv6_prefix(address: &[u16; 8], prefix: &[u16; 8], prefix_length: u32) -> bool {
    let full = (prefix_length / 16) as usize;
    if address[..full].iter().zip(prefix[..full].iter()).any(|(a, p)| a != p) {
        return false;
    }
    let remaining = prefix_length % 16;
    if remaining == 0 {
        return true;
    }
    let mask = (0xffffu16 << (16 - remaining)) & 0xffff;
    (address[full] & mask) == (prefix[full] & mask)
}

fn private_ipv4(parts: [u8; 4]) -> bool {
    parts[0] == 0
        || parts[0] == 10
        || parts[0] == 127
        || (parts[0] == 100 && (64..=127).contains(&parts[1]))
        || (parts[0] == 172 && (16..=31).contains(&parts[1]))
        || (parts[0] == 192 && parts[1] == 168)
        || (parts[0] == 169 && parts[1] == 254)
        || (parts[0] == 198 && (18..=19).contains(&parts[1]))
}

fn special_ipv4(parts: [u8; 4]) -> bool {
    private_ipv4(parts)
        || parts[0] >= 224
        || (parts[0] == 192 && parts[1] == 0 && parts[2] == 0)
        || (parts[0] == 192 && parts[1] == 0 && parts[2] == 2)
        || (parts[0] == 192 && parts[1] == 88 && parts[2] == 99)
        || (parts[0] == 198 && parts[1] == 51 && parts[2] == 100)
        || (parts[0] == 203 && parts[1] == 0 && parts[2] == 113)
}

pub fn is_local_loopback_host(host: &str) -> bool {
    let normalized = normalize_hostname(host);
    normalized == "localhost" || normalized == "::1" || parse_ipv4(&normalized).is_some_and(|p| p[0] == 127)
}

pub fn is_tailnet_host(host: &str) -> bool {
    let normalized = normalize_hostname(host);
    if normalized.ends_with(".ts.net") {
        return true;
    }
    parse_ipv6(&normalized).is_some_and(|ipv6| ipv6_prefix(&ipv6, &[0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 0], 48))
}

pub fn is_shared_address_space_host(host: &str) -> bool {
    parse_ipv4(host).is_some_and(|parts| parts[0] == 100 && (64..=127).contains(&parts[1]))
}

pub fn is_private_network_host(host: &str) -> bool {
    let normalized = normalize_hostname(host);
    if normalized == "::"
        || is_local_loopback_host(&normalized)
        || normalized.ends_with(".localhost")
        || normalized.ends_with(".local")
        || normalized == "home.arpa"
        || normalized.ends_with(".home.arpa")
        || (!normalized.contains('.') && !normalized.contains(':'))
    {
        return true;
    }
    if normalized.ends_with(".ts.net") {
        return true;
    }
    if let Some(parts) = parse_ipv4(&normalized).or_else(|| parse_ipv4_mapped(&normalized)) {
        return private_ipv4(parts);
    }
    let first = normalized.split(':').next().unwrap_or("");
    if !normalized.contains(':') || !hex_hextet(first) {
        return false;
    }
    let first = u16::from_str_radix(first, 16).unwrap_or(0);
    (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
}

const PRIVATE_FAVICON_TLDS: &[&str] = &[
    ".alt", ".corp", ".example", ".home", ".internal", ".intranet", ".invalid", ".lan", ".localdomain", ".onion",
    ".private", ".test",
];
const INTERNAL_LABELS: &[&str] = &["corp", "internal", "intranet"];

pub fn is_public_favicon_host(host: &str) -> bool {
    if host.ends_with("..") {
        return false;
    }
    let normalized = normalize_hostname(host);
    if is_private_network_host(&normalized) {
        return false;
    }
    if PRIVATE_FAVICON_TLDS.iter().any(|suffix| normalized == &suffix[1..] || normalized.ends_with(suffix)) {
        return false;
    }
    if normalized.split('.').any(|label| INTERNAL_LABELS.contains(&label)) {
        return false;
    }
    if let Some(ipv4) = parse_ipv4(&normalized).or_else(|| parse_ipv4_mapped(&normalized)) {
        return !special_ipv4(ipv4);
    }
    if !normalized.contains(':') {
        return true;
    }
    let Some(ipv6) = parse_ipv6(&normalized) else {
        return false;
    };
    if ipv6_prefix(&ipv6, &[0x0064, 0xff9b, 0, 0, 0, 0, 0, 0], 96) {
        let embedded = [(ipv6[6] >> 8) as u8, (ipv6[6] & 0xff) as u8, (ipv6[7] >> 8) as u8, (ipv6[7] & 0xff) as u8];
        return !special_ipv4(embedded);
    }
    let first = ipv6[0];
    if (first & 0xe000) != 0x2000 {
        return false;
    }
    if ipv6_prefix(&ipv6, &[0x2001, 0, 0, 0, 0, 0, 0, 0], 23) {
        let public_assignment = (ipv6[1] == 1 && ipv6[2..7].iter().all(|part| *part == 0) && [1, 2, 3].contains(&ipv6[7]))
            || ipv6_prefix(&ipv6, &[0x2001, 3, 0, 0, 0, 0, 0, 0], 32)
            || ipv6_prefix(&ipv6, &[0x2001, 4, 0x0112, 0, 0, 0, 0, 0], 48)
            || ipv6_prefix(&ipv6, &[0x2001, 0x20, 0, 0, 0, 0, 0, 0], 28)
            || ipv6_prefix(&ipv6, &[0x2001, 0x30, 0, 0, 0, 0, 0, 0], 28);
        return public_assignment;
    }
    if ipv6_prefix(&ipv6, &[0x2001, 0x0db8, 0, 0, 0, 0, 0, 0], 32) {
        return false;
    }
    if ipv6_prefix(&ipv6, &[0x2002, 0, 0, 0, 0, 0, 0, 0], 16) {
        return false;
    }
    if first == 0x3fff && (ipv6[1] & 0xf000) == 0 {
        return false;
    }
    true
}

pub fn is_wildcard_host(host: Option<&str>) -> bool {
    matches!(host, Some("0.0.0.0" | "::" | "[::]"))
}
