//! `htu` do DPoP sem query nem fragmento (RFC 9449).
//! Espelha `normalizeDpopHtu` de `packages/shared/src/dpopCommon.ts`.

pub fn dpop_public_jwk_ok(kty: &str, crv: &str, x: &str, y: &str) -> bool {
    kty == "EC" && crv == "P-256" && !x.is_empty() && !y.is_empty()
}

pub fn normalize_dpop_htu(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if scheme.is_empty() || !scheme.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.')) {
        return None;
    }
    if rest.is_empty() || rest.starts_with('/') {
        return None;
    }
    let cut = rest.find(['?', '#']).unwrap_or(rest.len());
    let mut without = rest[..cut].to_owned();
    let host_end = without.find('/').unwrap_or(without.len());
    if host_end == 0 || without[..host_end].chars().any(char::is_whitespace) {
        return None;
    }
    let (host, path) = without.split_at(host_end);
    let host = host.to_ascii_lowercase();
    if path.is_empty() {
        without = format!("{host}/");
    } else {
        without = format!("{host}{path}");
    }
    Some(format!("{}://{}", scheme.to_ascii_lowercase(), without))
}
