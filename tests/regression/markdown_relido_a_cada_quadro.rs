// Travamento em conversa longa: a timeline relia (parse) o markdown de cada resposta a cada quadro da janela.
use crate::t3::markdown::{parse, parse_cached, parse_misses};

#[test]
fn markdown_da_resposta_e_lido_uma_vez_e_reaproveitado() {
    let texto = "# Título\n\n- um\n- dois\n\n```rust\nfn main() {}\n```\n".repeat(50);
    let antes = parse_misses();
    let primeiro = parse_cached(&texto);
    for _ in 0..200 {
        let de_novo = parse_cached(&texto);
        assert!(std::sync::Arc::ptr_eq(&primeiro, &de_novo), "o mesmo texto não pode ser relido");
    }
    assert_eq!(parse_misses() - antes, 1, "200 quadros, uma leitura");
    assert_eq!(*primeiro, parse(&texto), "o cache devolve o mesmo resultado");
    // No streaming o texto cresce: a versão nova é lida, sem confundir com a antiga.
    let mais = format!("{texto}mais uma linha");
    assert_eq!(*parse_cached(&mais), parse(&mais));
    assert_eq!(parse_misses() - antes, 2);
}
