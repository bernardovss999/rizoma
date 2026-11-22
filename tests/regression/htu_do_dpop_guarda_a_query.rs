// O htu do DPoP perde query e fragmento, como no RFC 9449.
use crate::contratos::dpop_url::{dpop_public_jwk_ok, normalize_dpop_htu};

#[test]
fn tira_query_e_fragmento() {
    assert_eq!(
        normalize_dpop_htu("https://example.com/v1/environments/env/connect?foo=bar#frag").as_deref(),
        Some("https://example.com/v1/environments/env/connect")
    );
    assert_eq!(normalize_dpop_htu("https://Example.com").as_deref(), Some("https://example.com/"));
    assert_eq!(normalize_dpop_htu("não é url"), None);
    assert!(dpop_public_jwk_ok("EC", "P-256", "x", "y"));
    assert!(!dpop_public_jwk_ok("RSA", "P-256", "x", "y"));
    assert!(!dpop_public_jwk_ok("EC", "P-256", "", "y"));
}
