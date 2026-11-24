// Link de arquivo cujo rótulo tem colchetes é achado; link dentro de link não vale (T3 #40781, markdownLinks.test.ts).
use crate::t3::markdown::{parse, Block, Inline};

fn urls(texto: &str) -> Vec<String> {
    fn de_inlines(v: &[Inline], out: &mut Vec<String>) {
        for i in v {
            match i {
                Inline::Link { url, .. } if !url.is_empty() => out.push(url.clone()),
                Inline::Bold(x) | Inline::Italic(x) | Inline::Strike(x) => de_inlines(x, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for b in parse(texto) {
        if let Block::Paragraph(v) = b {
            de_inlines(&v, &mut out);
        }
    }
    out
}

#[test]
fn rotulo_com_colchetes_balanceados() {
    assert_eq!(urls("See [the [docs] guide](docs/guide.md) and [[1]](src/a.ts)"), ["docs/guide.md", "src/a.ts"]);
}

#[test]
fn rotulo_com_colchetes_escapados() {
    assert_eq!(urls("[a [b](x) [c \\[d](y) [e\\]](z)"), ["x", "y", "z"]);
}

#[test]
fn link_nao_atravessa_paragrafo_nem_contem_outro_link() {
    assert_eq!(urls("[a [b]\n\nc](src/a.ts) [outer [inner]()](src/b.ts)"), Vec::<String>::new());
}

#[test]
fn imagem_dentro_de_link_continua_valendo() {
    assert_eq!(urls("Veja [![logo](logo.png)](https://exemplo.com)"), ["https://exemplo.com"]);
}

#[test]
fn titulo_com_a_outra_aspa_mantem_o_link() {
    // T3 #40464: o título pode ter a outra aspa; aspas que não fecham invalidam o link.
    assert_eq!(urls("[a](a.ts \"it's a title\") [b](b.ts 'a \"quoted\" title') [c](ok)"), ["a.ts", "b.ts", "ok"]);
    assert_eq!(urls("[a](a.ts \"mixed') [b](b.ts)"), ["b.ts"]);
    assert_eq!(urls("[a](a.ts \"it's

[b](lib/a.ts)\")"), ["lib/a.ts"]);
}
