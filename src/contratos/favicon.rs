//! Favicon da página e do Google, sem pedir host privado (`favicon.ts`).

use crate::contratos::classificacao_host::is_public_favicon_host;

struct Page {
    protocol: String,
    hostname: String,
    origin: String,
    href: String,
}

fn parse_page(raw: &str) -> Option<Page> {
    let (protocol, rest) = if let Some(rest) = raw.strip_prefix("https://") {
        ("https:", rest)
    } else if let Some(rest) = raw.strip_prefix("http://") {
        ("http:", rest)
    } else if raw.starts_with("data:") {
        return Some(Page {
            protocol: "data:".to_owned(),
            hostname: String::new(),
            origin: String::new(),
            href: raw.to_owned(),
        });
    } else {
        return None;
    };
    if rest.is_empty() || rest.contains(' ') {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return None;
    }
    let hostport = authority.rsplit('@').next().unwrap_or(authority);
    let (hostname, port) = if let Some(inside) = hostport.strip_prefix('[') {
        let (host, after) = inside.split_once(']')?;
        let port = after.strip_prefix(':').and_then(|value| value.parse::<u16>().ok());
        (host.to_lowercase(), port)
    } else if let Some((host, port)) = hostport.rsplit_once(':') {
        if port.chars().all(|c| c.is_ascii_digit()) {
            (host.to_lowercase(), port.parse::<u16>().ok())
        } else {
            (hostport.to_lowercase(), None)
        }
    } else {
        (hostport.to_lowercase(), None)
    };
    if hostname.is_empty() {
        return None;
    }
    let default_port = if protocol == "https:" { Some(443) } else { Some(80) };
    let origin = if port.is_some() && port != default_port {
        format!("{protocol}//{hostname}:{}", port.unwrap_or(0))
    } else if hostport.starts_with('[') {
        format!("{protocol}//[{hostname}]")
    } else {
        format!("{protocol}//{hostname}")
    };
    Some(Page { protocol: protocol.to_owned(), hostname, origin, href: raw.to_owned() })
}

fn favicon_for_page(raw: Option<&str>) -> Option<String> {
    let raw = raw.filter(|value| !value.is_empty() && value.len() <= 4096)?;
    let page = parse_page(raw)?;
    if page.protocol != "http:" && page.protocol != "https:" {
        return None;
    }
    Some(format!("{}/favicon.ico", page.origin))
}

fn themed(raw: Option<&str>, appearance: &str) -> Option<String> {
    let raw = raw.filter(|value| !value.is_empty() && value.len() <= 4096)?;
    let page = parse_page(raw)?;
    if page.protocol != "http:" && page.protocol != "https:" {
        return None;
    }
    if page.hostname == "github.com" {
        return Some(if appearance == "dark" {
            "https://github.githubassets.com/favicons/favicon-dark.svg".to_owned()
        } else {
            "https://github.githubassets.com/favicons/favicon.svg".to_owned()
        });
    }
    None
}

fn explicit(raw: Option<&str>) -> Option<String> {
    let raw = raw.filter(|value| !value.is_empty() && value.len() <= 4096)?;
    let page = parse_page(raw)?;
    if page.protocol == "http:" || page.protocol == "https:" || page.protocol == "data:" {
        Some(page.href)
    } else {
        None
    }
}

pub struct ActivityIcon<'a> {
    pub page_url: &'a str,
    pub favicon_url: Option<&'a str>,
    pub favicon_url_dark: Option<&'a str>,
}

pub fn tool_activity_favicon_url(icon: ActivityIcon<'_>, appearance: &str) -> Option<String> {
    if appearance == "dark" {
        explicit(icon.favicon_url_dark)
            .or_else(|| themed(Some(icon.page_url), "dark"))
            .or_else(|| explicit(icon.favicon_url))
            .or_else(|| favicon_for_page(Some(icon.page_url)))
    } else {
        explicit(icon.favicon_url)
            .or_else(|| themed(Some(icon.page_url), "light"))
            .or_else(|| favicon_for_page(Some(icon.page_url)))
    }
}

fn encode_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn favicon_url_for_origin(raw: Option<&str>, size: u32) -> Option<String> {
    let raw = raw.filter(|value| !value.is_empty())?;
    let page = parse_page(raw)?;
    if page.hostname.is_empty() || (page.protocol != "http:" && page.protocol != "https:") {
        return None;
    }
    if !is_public_favicon_host(&page.hostname) {
        return None;
    }
    Some(format!(
        "https://www.google.com/s2/favicons?domain={}&sz={size}",
        encode_component(&page.hostname)
    ))
}
