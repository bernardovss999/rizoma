// Bug: `![alt](img.png)` sozinho virava link de texto e `@arquivo`/`/skill` no pedido apareciam como texto cru.
use crate::t3::markdown::{parse, Block};
use crate::t3::pedido_chips::{dividir, tem_chip, Trecho};

#[test]
fn imagem_sozinha_no_paragrafo_vira_bloco_de_imagem() {
    let blocos = parse("veja:\n\n![tela](img/a.png)\n\nfim");
    assert_eq!(blocos.len(), 3);
    assert_eq!(blocos[1], Block::Image { alt: "tela".into(), url: "img/a.png".into() });
}

#[test]
fn imagem_no_meio_do_texto_continua_em_linha() {
    let blocos = parse("olhe ![x](a.png) aqui");
    assert!(matches!(&blocos[0], Block::Paragraph(_)));
}

#[test]
fn arquivo_mencionado_vira_chip_com_o_nome_curto() {
    let t = dividir("leia @src/t3/mod.rs, por favor");
    assert_eq!(t[1], Trecho::Arquivo("src/t3/mod.rs".into()));
    assert_eq!(t[1].rotulo(), "mod.rs");
    assert_eq!(t[2], Trecho::Texto(", por favor".into()));
}

#[test]
fn email_e_barra_no_meio_nao_viram_chip() {
    assert!(!tem_chip("escreva para a@b.com e/ou ligue"));
}

#[test]
fn skill_so_vale_no_comeco_do_pedido() {
    assert_eq!(dividir("/revisar o diff")[0], Trecho::Skill("revisar".into()));
    assert!(!tem_chip("use /revisar depois"));
    assert!(!tem_chip("/usr/bin/x é um caminho"));
}
