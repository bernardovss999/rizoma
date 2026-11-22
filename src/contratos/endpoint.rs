//! Endereço anunciado do ambiente.
//! Espelha `packages/shared/src/advertisedEndpoint.ts`.
//! `ws` vira `http` e o caminho, a query e a âncora saem. Outro esquema falha.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdvertisedEndpoint {
    pub id: String,
    pub label: String,
    pub provider: String,
    pub http_base_url: String,
    pub ws_base_url: String,
    pub reachability: String,
    pub hosted_https: String,
    pub source: String,
    pub status: String,
    pub is_default: Option<bool>,
    pub description: Option<String>,
}

pub fn normalize_http_base_url(raw: &str) -> Result<String, String> {
    let (scheme, rest) = raw.split_once("://").ok_or_else(|| format!("Endpoint must use HTTP or HTTPS. Received {raw}"))?;
    let scheme = match scheme.to_ascii_lowercase().as_str() {
        "http" | "ws" => "http",
        "https" | "wss" => "https",
        other => return Err(format!("Endpoint must use HTTP or HTTPS. Received {other}:")),
    };
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let (authority, _) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, ""),
    };
    if authority.is_empty() || authority.ends_with('@') {
        return Err(format!("Endpoint must use HTTP or HTTPS. Received {scheme}:"));
    }
    Ok(format!("{scheme}://{}/", normalize_authority(authority)))
}

fn normalize_authority(authority: &str) -> String {
    let (user, hostport) = match authority.rfind('@') {
        Some(index) => (&authority[..=index], &authority[index + 1..]),
        None => ("", authority),
    };
    if hostport.starts_with('[') {
        return format!("{user}{hostport}");
    }
    match hostport.split_once(':') {
        Some((host, port)) => format!("{user}{}:{port}", host.to_ascii_lowercase()),
        None => format!("{user}{}", hostport.to_ascii_lowercase()),
    }
}

pub fn derive_ws_base_url(http_base_url: &str) -> Result<String, String> {
    let http = normalize_http_base_url(http_base_url)?;
    if let Some(rest) = http.strip_prefix("https://") {
        Ok(format!("wss://{rest}"))
    } else if let Some(rest) = http.strip_prefix("http://") {
        Ok(format!("ws://{rest}"))
    } else {
        Err(format!("Endpoint must use HTTP or HTTPS. Received {http}"))
    }
}

pub fn create_advertised_endpoint(
    id: &str,
    label: &str,
    provider: &str,
    http_base_url: &str,
    reachability: &str,
    hosted_https: Option<&str>,
    source: &str,
    status: Option<&str>,
    is_default: Option<bool>,
    description: Option<&str>,
) -> Result<AdvertisedEndpoint, String> {
    let http_base_url = normalize_http_base_url(http_base_url)?;
    let hosted = match hosted_https {
        Some(value) => {
            if http_base_url.starts_with("http://") {
                "mixed-content-blocked"
            } else if value == "mixed-content-blocked" {
                "unknown"
            } else {
                value
            }
        }
        None if http_base_url.starts_with("http://") => "mixed-content-blocked",
        None => "unknown",
    };
    Ok(AdvertisedEndpoint {
        id: id.to_owned(),
        label: label.to_owned(),
        provider: provider.to_owned(),
        http_base_url: http_base_url.clone(),
        ws_base_url: derive_ws_base_url(&http_base_url)?,
        reachability: reachability.to_owned(),
        hosted_https: hosted.to_owned(),
        source: source.to_owned(),
        status: status.unwrap_or("available").to_owned(),
        is_default,
        description: description.map(str::to_owned),
    })
}
