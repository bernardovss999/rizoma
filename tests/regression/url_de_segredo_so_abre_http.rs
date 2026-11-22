// Cartão de segredo só abre página http(s) com host; javascript e URL sem host ficam de fora.
use crate::contratos::segredo::secret_request_page_host;

#[test]
fn url_de_segredo_so_abre_http() {
    assert_eq!(
        secret_request_page_host("https://accounts.google.com/o/oauth2/auth?x=1").as_deref(),
        Some("accounts.google.com")
    );
    assert!(secret_request_page_host("javascript:alert(1)").is_none());
    assert!(secret_request_page_host("https://?state=x").is_none());
    assert!(secret_request_page_host("not a url").is_none());
}
