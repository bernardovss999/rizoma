//! URL de clone entre SSH e HTTPS.
//! Espelha `packages/shared/src/cloneUrl.ts` e o teste de pasta do `path.ts`.
//! Porta própria não se reescreve. Azure e Bitbucket trocam de host. Caminho inseguro não vira pasta.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloneProtocol {
    Ssh,
    Https,
}

struct Parsed {
    protocol: CloneProtocol,
    host: String,
    path: String,
    custom_port: bool,
    scp: bool,
}

pub fn is_windows_drive_path(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(letter) = chars.next() else { return false };
    if !letter.is_ascii_alphabetic() || chars.next() != Some(':') {
        return false;
    }
    matches!(chars.next(), None | Some('/' | '\\'))
}

fn split_host_port(hostport: &str) -> Option<(String, bool)> {
    if hostport.is_empty() {
        return None;
    }
    if let Some(inside) = hostport.strip_prefix('[') {
        let end = inside.find(']')?;
        if inside[..end].chars().any(|ch| ch.is_whitespace() || ch == '@' || ch == '/') {
            return None;
        }
        let host = format!("[{}]", &inside[..end]);
        let after = &inside[end + 1..];
        if after.is_empty() {
            return Some((host, false));
        }
        let port = after.strip_prefix(':')?;
        if port.is_empty() || !port.chars().all(|ch| ch.is_ascii_digit()) {
            return None;
        }
        return Some((host, true));
    }
    if hostport.chars().any(|ch| ch.is_whitespace() || ch == '@' || ch == '/') {
        return None;
    }
    if let Some((host, port)) = hostport.split_once(':') {
        if host.is_empty() || port.is_empty() || !port.chars().all(|ch| ch.is_ascii_digit()) {
            return None;
        }
        return Some((host.to_owned(), true));
    }
    Some((hostport.to_owned(), false))
}

fn parse_uri(url: &str) -> Option<Parsed> {
    let (protocol, rest) = if let Some(rest) = url.strip_prefix("ssh://") {
        (CloneProtocol::Ssh, rest)
    } else if let Some(rest) = url.strip_prefix("https://") {
        (CloneProtocol::Https, rest)
    } else if let Some(rest) = url.strip_prefix("http://") {
        (CloneProtocol::Https, rest)
    } else {
        return None;
    };
    let slash = rest.find('/')?;
    let authority = &rest[..slash];
    let path = &rest[slash + 1..];
    if path.is_empty() {
        return None;
    }
    let hostport = match authority.rfind('@') {
        Some(index) => &authority[index + 1..],
        None => authority,
    };
    let (host, custom_port) = split_host_port(hostport)?;
    Some(Parsed { protocol, host, path: path.to_owned(), custom_port, scp: false })
}

fn parse_scp(url: &str) -> Option<Parsed> {
    if url.contains("://") {
        return None;
    }
    let rest = match url.find('@') {
        Some(index) => {
            let user = &url[..index];
            if user.is_empty() || user.contains('/') || user.chars().any(|ch| ch.is_whitespace()) {
                return None;
            }
            &url[index + 1..]
        }
        None => url,
    };
    let (host, path) = if let Some(inside) = rest.strip_prefix('[') {
        let end = inside.find(']')?;
        let after = inside[end + 1..].strip_prefix(':')?;
        if after.is_empty() || after.starts_with('/') {
            return None;
        }
        (format!("[{}]", &inside[..end]), after.to_owned())
    } else {
        let colon = rest.find(':')?;
        let host = &rest[..colon];
        let path = &rest[colon + 1..];
        if host.is_empty()
            || path.is_empty()
            || path.starts_with('/')
            || host.chars().any(|ch| ch.is_whitespace() || matches!(ch, '/' | '[' | ']'))
        {
            return None;
        }
        (host.to_owned(), path.to_owned())
    };
    Some(Parsed { protocol: CloneProtocol::Ssh, host, path, custom_port: false, scp: true })
}

fn parse_clone_url(url: &str) -> Option<Parsed> {
    let url = url.trim();
    parse_uri(url).or_else(|| parse_scp(url))
}

pub fn clone_url_protocol(url: &str) -> Option<CloneProtocol> {
    parse_clone_url(url).map(|parsed| parsed.protocol)
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(*byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode_uri_component(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn bitbucket_host(host: &str, protocol: CloneProtocol) -> String {
    let lower = host.to_ascii_lowercase();
    let bitbucket = lower == "bitbucket.org" || lower == "ssh.bitbucket.org" || lower == "altssh.bitbucket.org";
    if !bitbucket {
        return host.to_owned();
    }
    match protocol {
        CloneProtocol::Ssh => "ssh.bitbucket.org".to_owned(),
        CloneProtocol::Https => "bitbucket.org".to_owned(),
    }
}

pub fn clone_url_for_protocol(url: &str, protocol: CloneProtocol) -> Option<String> {
    let trimmed = url.trim();
    let parsed = parse_clone_url(trimmed)?;
    if parsed.protocol == protocol {
        return Some(trimmed.to_owned());
    }
    if parsed.custom_port {
        return None;
    }
    if parsed.protocol == CloneProtocol::Ssh && parsed.host.eq_ignore_ascii_case("ssh.dev.azure.com") {
        let parts: Vec<&str> = parsed.path.split('/').collect();
        if parts.len() != 4 || parts[0] != "v3" || parts.iter().any(|part| part.is_empty() || part.contains('?') || part.contains('#')) {
            return None;
        }
        return Some(format!("https://dev.azure.com/{}/{}/_git/{}", parts[1], parts[2], parts[3]));
    }
    if parsed.protocol == CloneProtocol::Https && parsed.host.eq_ignore_ascii_case("dev.azure.com") {
        let marker = "/_git/";
        let (left, repo) = parsed.path.split_once(marker)?;
        let (org, project) = left.split_once('/')?;
        if org.is_empty() || project.is_empty() || repo.is_empty() || [org, project, repo].iter().any(|part| part.contains('?') || part.contains('#')) {
            return None;
        }
        return Some(format!("git@ssh.dev.azure.com:v3/{org}/{project}/{repo}"));
    }
    let host = bitbucket_host(&parsed.host, protocol);
    if protocol == CloneProtocol::Ssh {
        return Some(format!("git@{host}:{}", decode_uri_component(&parsed.path)?));
    }
    let path = if parsed.scp {
        parsed.path.split('/').map(encode_uri_component).collect::<Vec<_>>().join("/")
    } else {
        parsed.path
    };
    Some(format!("https://{host}/{path}"))
}

fn unsafe_segment(segment: &str) -> bool {
    segment == "."
        || segment == ".."
        || segment.ends_with(' ')
        || segment.ends_with('.')
        || segment.chars().any(|ch| matches!(ch, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || ch.is_control())
}

fn device_prefix(lower: &str) -> Option<&str> {
    for prefix in ["conin$", "conout$", "con", "prn", "aux", "nul"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            return Some(rest);
        }
    }
    for prefix in ["com", "lpt"] {
        let Some(rest) = lower.strip_prefix(prefix) else { continue };
        let mut chars = rest.chars();
        if matches!(chars.next(), Some('0'..='9' | '¹' | '²' | '³')) {
            return Some(chars.as_str());
        }
    }
    None
}

fn windows_device_name(segment: &str) -> bool {
    let lower = segment.to_lowercase();
    let Some(rest) = device_prefix(&lower) else { return false };
    let trimmed = rest.trim_start_matches(' ');
    rest.chars().all(|ch| ch == ' ') || trimmed.starts_with('.')
}

pub fn clone_url_repository_path(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if is_windows_drive_path(trimmed) {
        return None;
    }
    let parsed = parse_clone_url(trimmed)?;
    let path = parsed.path.split(['?', '#']).next().unwrap_or("");
    let path = if parsed.scp { path.to_owned() } else { decode_uri_component(path)? };
    let mut segments: Vec<String> = std::iter::once(parsed.host).chain(path.split('/').filter(|part| !part.is_empty()).map(str::to_owned)).collect();
    if let Some(last) = segments.last_mut() {
        if let Some(stripped) = last.strip_suffix(".git") {
            *last = stripped.to_owned();
        }
    }
    if segments.len() < 2 || segments.iter().any(|segment| segment.is_empty() || unsafe_segment(segment) || windows_device_name(segment)) {
        return None;
    }
    Some(segments.join("/"))
}
