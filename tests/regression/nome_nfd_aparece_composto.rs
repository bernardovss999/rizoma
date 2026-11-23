// Nomes de arquivo em NFD (macOS) aparecem compostos no chip, no rótulo do link, no menu @ e no título (T3 #39610).
use crate::contratos::links_arquivo::{file_link_label, parent_suffixes, FilePathPosition};
use crate::contratos::navegacao_pastas::nfc;
use crate::t3::markdown_conversa::chip_de_codigo;

const NFD: &str = "\u{1109}\u{1175}\u{110b}\u{1161}\u{11ab}";
const NFC: &str = "\u{c2dc}\u{c548}";

fn pos(path: &str) -> FilePathPosition {
    FilePathPosition { path: path.into(), line: None, column: None, end_line: None }
}

#[test]
fn hangul_decomposto_vira_silabas() {
    assert_eq!(nfc(NFD), NFC);
    assert_eq!(nfc("Cafe\u{301}"), "Café");
    assert_eq!(nfc("\u{1100}\u{1161}"), "\u{ac00}", "sem consoante final");
}

#[test]
fn rotulo_do_link_e_sufixo_da_pasta_compostos() {
    assert_eq!(file_link_label(&pos(&format!("/repo/{NFD}")), &[]), NFC);
    let caminho = format!("/repo/{NFD}/a.txt");
    let sufixos = parent_suffixes(&[caminho.as_str(), "/repo/other/a.txt"]);
    assert_eq!(file_link_label(&pos(&caminho), &sufixos), format!("a.txt · repo/{NFC}"));
}

#[test]
fn chip_de_caminho_mostra_o_nome_composto() {
    let chip = chip_de_codigo(&format!("src/{NFD}.rs:3")).expect("é caminho");
    assert_eq!(chip.nome_curto, format!("{NFC}.rs:3"));
    assert!(chip.caminho.contains(NFD), "o caminho real continua o do disco");
}

#[test]
fn titulo_do_pedido_compoe_o_caminho_citado() {
    assert_eq!(crate::textgen::derive_title(&format!("Read @{NFD}/a.txt")).unwrap(), format!("Read @{NFC}/a.txt"));
}
