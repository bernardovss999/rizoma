// Menção @-arquivo aparece pelo nome nas prévias (fila, título), não como link cru (T3 #40924).
use crate::contratos::tokens_compositor::{composer_file_links_to_plain_text, serialize_composer_file_link};

#[test]
fn mostra_o_nome_e_deixa_os_outros_links() {
    let mencoes = ["src/foo.ts", ".gitignore", "pkg/__init__.py", "docs/My File (draft).md"].map(serialize_composer_file_link).join(" ");
    assert_eq!(composer_file_links_to_plain_text(&format!("Review {mencoes}")), "Review foo.ts .gitignore __init__.py My File (draft).md");
    let links = "See [docs](https://example.com) and [the config](src/config.ts)";
    assert_eq!(composer_file_links_to_plain_text(links), links);
}

#[test]
fn titulo_da_conversa_usa_o_nome_do_arquivo() {
    let pedido = format!("Revise {}", serialize_composer_file_link("src/foo.ts"));
    assert_eq!(crate::threads::title_from(&pedido), "Revise foo.ts");
}
