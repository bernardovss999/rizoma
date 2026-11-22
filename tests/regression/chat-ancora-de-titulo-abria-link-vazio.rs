// Bug: link `[ir](#instalacao)` tratado como URL externa; agora casa com o slug do título.
use crate::t3::markdown_ancoras::{alvo, slug};

#[test]
fn slug_e_alvo_casam() {
    assert_eq!(slug("Instalação rápida!"), "instalação-rápida");
    assert_eq!(alvo("#Instalação-rápida").as_deref(), Some("instalação-rápida"));
    assert_eq!(alvo("https://x.dev/#a"), None);
    assert_eq!(alvo("#"), None);
}
