//! A compactação de contexto não mostrava "antes → depois tokens".
use super::*;

#[test]
fn linha_de_compactacao_tem_antes_seta_e_depois() {
    let queda = compactou(50_000, 12_000).unwrap();
    let linha = linha_compactacao(&queda);
    assert!(linha.contains('→'), "{linha}");
    assert!(linha.contains("tokens"), "{linha}");
    assert!(compactou(10_000, 9_000).is_none());
    let mut atual = None;
    notar_ferramenta_compactacao(&mut atual, "compaction", "48000 → 9000 tokens");
    assert_eq!(atual.unwrap(), Compactacao { before: 48000, after: 9000 });
}
