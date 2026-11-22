//! Bug: a contagem +/− do painel de diff mostrava o número cru (`+12345`) e o cabeçalho do trecho saía inteiro numa cor só.

use super::*;

#[test]
fn contagem_do_diff_sai_compacta_como_no_t3() {
    assert_eq!(textos_da_contagem(7, 0), ("+7".to_owned(), "−0".to_owned()));
    assert_eq!(textos_da_contagem(1200, 999), ("+1.2k".to_owned(), "−999".to_owned()));
    assert_eq!(textos_da_contagem(12_345, 1_200_000), ("+12k".to_owned(), "−1.2m".to_owned()));
}

#[test]
fn cabecalho_do_trecho_separa_intervalo_e_funcao() {
    assert_eq!(partes_do_cabecalho("@@ -1,4 +1,6 @@ fn principal()"), ("@@ -1,4 +1,6 @@", "fn principal()"));
    assert_eq!(partes_do_cabecalho("@@ -1 +1 @@"), ("@@ -1 +1 @@", ""));
    assert_eq!(partes_do_cabecalho("qualquer coisa"), ("qualquer coisa", ""));
}

#[test]
fn numero_com_milhares_do_aviso_de_diff_longo() {
    assert_eq!(milhares(3000), "3.000");
    assert_eq!(milhares(2000), "2.000");
    assert_eq!(milhares(999), "999");
}
