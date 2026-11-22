// A linha de meta mostra o uso; o hover traz cache e raciocínio, que antes não apareciam.
use crate::sessions::TokenDetails;
use crate::t3::polimento::meta;

#[test]
fn hover_lista_cache_e_raciocinio() {
    let texto = meta::detalhe(&TokenDetails {
        uncached: Some(800),
        cache_read: Some(12_400),
        cache_write: Some(40),
        reasoning: Some(300),
    });
    assert!(texto.contains("cache lido: 12,4 mil"), "{texto}");
    assert!(texto.contains("cache escrito: 40"), "{texto}");
    assert!(texto.contains("raciocínio: 300"), "{texto}");
    assert!(texto.contains("entrada sem cache: 800"), "{texto}");
    assert!(meta::detalhe(&TokenDetails::default()).is_empty());
}
