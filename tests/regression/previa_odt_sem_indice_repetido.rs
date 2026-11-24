// Prévia de .odt: mostra o texto, o título de cada índice uma vez só e sem os separadores do modelo (T3 #40509).
use crate::t3::paridade_b::odt::{abrir_odt, ErroOdt};
use crate::t3::paridade_b::rtf::texto_da_pagina;
use crate::t3::paridade_b::zip_leitura::{inflar, ler_entrada};

const ODT: &[u8] = include_bytes!("../fixtures/paridade_b_indice.odt");

#[test]
fn indice_aparece_uma_vez_sem_separadores() {
    let paginas = abrir_odt(ODT).expect("abre o .odt");
    assert_eq!(paginas.len(), 1);
    let texto = texto_da_pagina(&paginas[0]);
    let esperado = format!("Relatório & notas\nField notes\n{}Fim  do\ttexto\n• item um\n", "Index\nField notes: 1\n".repeat(7));
    assert_eq!(texto, esperado);
    assert!(!texto.contains(": \n") && !texto.contains("comentário"), "sem separador do modelo nem anotação");
    assert!(paginas[0].iter().any(|t| t.negrito && t.texto.starts_with("Relatório")), "o título sai em negrito");
}

#[test]
fn zip_e_deflate_proprios() {
    assert_eq!(ler_entrada(ODT, "mimetype").as_deref(), Some(&b"application/vnd.oasis.opendocument.text"[..]));
    assert!(ler_entrada(ODT, "nao-existe.xml").is_none());
    // Bloco guardado (tipo 0): "oi".
    assert_eq!(inflar(&[0x01, 0x02, 0x00, 0xfd, 0xff, b'o', b'i'], 10).as_deref(), Some(&b"oi"[..]));
    assert_eq!(abrir_odt(b"nao e zip"), Err(ErroOdt::NaoAbre));
}
