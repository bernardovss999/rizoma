// Bloco de código por recuo de 4 espaços, sem transformar item de lista recuado em código.
use crate::t3::markdown::{parse, Block};

#[test]
fn recuo_de_quatro_espacos_entre_paragrafos_vira_codigo() {
    let blocos = parse("para\n\n    indented code\n\nnext");
    assert!(blocos.iter().any(|b| matches!(b, Block::CodeBlock { lang, code, .. } if lang.is_empty() && code == "indented code")));
    assert!(blocos.iter().any(|b| matches!(b, Block::Paragraph(t) if crate::t3::markdown::to_plain(t) == "next")));
}

#[test]
fn recuo_no_meio_do_paragrafo_nao_interrompe() {
    let blocos = parse("para\n    continua");
    assert!(blocos.iter().all(|b| !matches!(b, Block::CodeBlock { .. })));
}

#[test]
fn codigo_abaixo_do_marcador_de_lista_permanece_codigo_e_o_item_recuado_nao() {
    let abaixo = parse("-\n      const value = 1;");
    assert!(
        formato_tem_codigo(&abaixo, "const value = 1;"),
        "{abaixo:?}"
    );
    let mesmo_linha = parse("-       for (const step of rest.steps) {");
    assert!(mesmo_linha.iter().all(|b| !matches!(b, Block::CodeBlock { .. })), "{mesmo_linha:?}");
}

fn formato_tem_codigo(blocos: &[Block], trecho: &str) -> bool {
    blocos.iter().any(|b| match b {
        Block::CodeBlock { code, .. } => code.contains(trecho),
        Block::List { items, .. } => items.iter().any(|item| formato_tem_codigo(&item.blocks, trecho)),
        Block::Quote(inner) | Block::Details { body: inner, .. } => formato_tem_codigo(inner, trecho),
        _ => false,
    })
}
