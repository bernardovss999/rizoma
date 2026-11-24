// Link de arquivo do compositor para nomes com # ? & ' , % ! ~ @ abre depois de enviar (T3 #41270).
use crate::contratos::tokens_compositor::{collect_composer_inline_tokens, serialize_composer_file_link};
use crate::t3::markdown_conversa::{LinkNaConversa, chip_de_link, classificar_link};

const NOMES: &[&str] = &["C#/Program.cs", "docs/R&D/notes.md", "docs/Bob's notes.md", "docs/a,b.ts", "docs/100%.md", "docs/why?.md", "icon@2x.png"];

fn destino(link: &str) -> &str {
    &link[link.find("](").unwrap() + 2..link.len() - 1]
}

#[test]
fn a_mensagem_enviada_abre_o_arquivo_com_pontuacao() {
    for nome in NOMES {
        let link = serialize_composer_file_link(nome);
        let LinkNaConversa::Arquivo { chip, .. } = classificar_link(nome.rsplit('/').next().unwrap(), destino(&link)) else {
            panic!("{link} não virou link de arquivo");
        };
        assert_eq!(chip.caminho.trim_start_matches("./"), *nome, "{link}");
    }
}

#[test]
fn o_chip_do_compositor_mostra_o_proprio_caminho_sem_o_ponto_barra() {
    for nome in NOMES {
        let link = serialize_composer_file_link(nome);
        let tokens = collect_composer_inline_tokens(&format!("fix {link} please"), &[]);
        assert_eq!(tokens.len(), 1, "{link}");
        assert_eq!(tokens[0].kind, "mention");
        assert_eq!(tokens[0].value, *nome, "{link}");
        assert_eq!(tokens[0].source, link);
    }
}

#[test]
fn o_ponto_barra_escrito_pelo_autor_continua() {
    for (link, valor) in [("[draft:notes.md](./draft:notes.md)", "./draft:notes.md"), ("[a.ts](./src/a.ts)", "./src/a.ts")] {
        let tokens = collect_composer_inline_tokens(&format!("fix {link} please"), &[]);
        assert_eq!(tokens.len(), 1, "{link}");
        assert_eq!(tokens[0].value, valor);
    }
}

#[test]
fn nome_comum_nao_ganha_ponto_barra_e_hash_vira_linha() {
    assert_eq!(serialize_composer_file_link("src/a.ts"), "[a.ts](src/a.ts)");
    let chip = chip_de_link("src/a.ts#L12").expect("chip");
    assert_eq!((chip.caminho.as_str(), chip.linha), ("src/a.ts", Some(12)));
    let chip = chip_de_link("docs/My%20File.md").expect("chip");
    assert_eq!(chip.caminho, "docs/My File.md");
}
