// Prévia de RTF mostra o documento (não o código), sem texto oculto nem excluído e com as quebras certas
// (T3 openRtf; #40783, #40468, #40437, #40264 em extendedDocumentPreview.test.ts).
use crate::t3::paridade_b::rtf::{abrir_rtf, texto_da_pagina, ErroRtf};

fn paginas(rtf: &str) -> Vec<String> {
    abrir_rtf(rtf.as_bytes()).unwrap().iter().map(texto_da_pagina).collect()
}

fn texto(rtf: &str) -> String {
    paginas(rtf).join("\u{c}")
}

#[test]
fn texto_oculto_some_e_o_visivel_fica() {
    // T3 #40783
    assert_eq!(texto(r"{\rtf1 A{\v hidden{\v0 B}hidden}C\v hidden\v0 D\v hidden\plain E}"), "ABCDE");
    assert_eq!(texto(r"{\rtf1\ansi{\v\line\line\line}First line\line Second line}"), "First line\nSecond line");
}

#[test]
fn quebra_suave_do_textedit_vira_quebra_de_linha() {
    // T3 #40468
    let quebra = "First line\nSecond line";
    assert_eq!(texto(r"{\rtf1\ansi First line\line Second line}"), quebra);
    assert_eq!(texto(r"{\rtf1\ansi First line\uc0\u8232 Second line}"), quebra);
    assert_eq!(texto(r"{\rtf1\ansi First line\u8232?Second line{\deleted\u8232?}}"), quebra);
}

#[test]
fn quebras_de_secao_e_coluna_nao_juntam_texto_nem_criam_linha_em_branco() {
    // T3 #40437
    assert_eq!(
        paginas(r"{\rtf1\ansi\sectd\cols2\pard North quota: 120\column South quota: 240\page East quota: 360\sect\sectd\pard West quota: 480\par}"),
        ["North quota: 120\nSouth quota: 240", "East quota: 360\nWest quota: 480\n"]
    );
    assert_eq!(paginas(r"{\rtf1\ansi First\par\sect\sectd Second\par\column Third\page\sect Fourth}"), ["First\nSecond\nThird", "Fourth"]);
}

#[test]
fn exclusoes_rastreadas_somem() {
    // T3 #40264
    assert_eq!(texto(r"{\rtf1 aaa{\deleted bbb}{\revised BBB}ccc}"), "aaaBBBccc");
    assert_eq!(texto(r"{\rtf1 A\deleted old\deleted0 B\deleted old\plain C}"), "ABC");
    assert_eq!(texto(r"{\rtf1 A{\deleted\uc1\u945\deleted0 old}B}"), "AB");
}

#[test]
fn formatacao_bytes_escapados_e_erros() {
    let p = abrir_rtf(br"{\rtf1\ansi\ansicpg1252 Ol\'e1 {\b negrito} {\i it\'e1lico}\u8364?}").unwrap();
    assert_eq!(texto_da_pagina(&p[0]), "Olá negrito itálico€");
    assert!(p[0].iter().any(|t| t.negrito && t.texto == "negrito"));
    assert!(p[0].iter().any(|t| t.italico && t.texto == "itálico"));
    assert_eq!(texto(r"{\rtf1{\fonttbl{\f0 Arial;}}{\colortbl;\red0;}{\*\generator x;}Corpo}"), "Corpo");
    assert_eq!(abrir_rtf(b"texto solto"), Err(ErroRtf::Invalido));
    assert_eq!(abrir_rtf(br"{\rtf1 aberto"), Err(ErroRtf::Danificado));
    assert_eq!(abrir_rtf(br"{\rtf1 \'zz}"), Err(ErroRtf::Byte));
}
