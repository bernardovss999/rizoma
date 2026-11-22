// Prosa árabe que abre com termo em inglês não vira ltr; código e URL não votam na direção.
use crate::contratos::direcao_texto::TextDirection::*;
use crate::contratos::direcao_texto::*;

#[test]
fn sem_letra_nao_tem_direcao() {
    assert_eq!(text_direction(""), None);
    assert_eq!(text_direction("123 !!! 456"), None);
}

#[test]
fn sem_rtl_e_ltr() {
    assert_eq!(text_direction("Hello world"), Some(Ltr));
    assert_eq!(text_direction("Olá, mundo."), Some(Ltr));
}

#[test]
fn arabe_com_termo_ingles_no_inicio_e_rtl() {
    assert_eq!(text_direction("GitHub هو منصة لإدارة الشيفرة المصدرية والتعاون"), Some(Rtl));
    assert_eq!(text_direction("שלום עולם"), Some(Rtl));
}

#[test]
fn uma_frase_inglesa_longa_nao_vence_as_arabes() {
    let t = "مرحبا بك. This is a very long english sentence with many many words in it. أهلا وسهلا.";
    assert_eq!(text_direction(t), Some(Rtl));
}

#[test]
fn abreviatura_nao_quebra_frase() {
    assert!(has_right_to_left_letter("abc ب"));
    assert!(!has_right_to_left_letter("abc"));
    assert_eq!(text_direction("مثال e.g. بعض الكلمات العربية here"), Some(Rtl));
}

#[test]
fn empate_de_frases_usa_a_maioria_das_palavras() {
    assert_eq!(text_direction("one two three four.\nمرحبا بك في العالم الجميل"), Some(Rtl));
    assert_eq!(text_direction("مرحبا.\nhello there my friend"), Some(Ltr));
}

#[test]
fn codigo_e_url_saem_da_prosa() {
    let md = "مرحبا بالعالم\n```js\nconst a = 1; const b = 2; const c = 3; const d = 4;\n```\nhttps://example.com/long/path/here `inline code words here`";
    assert_eq!(markdown_prose_direction(md), Some(Rtl));
    assert_eq!(markdown_prose_direction("```\ncode only\n```"), None);
    assert_eq!(markdown_prose_direction("see https://example.com now"), Some(Ltr));
}
