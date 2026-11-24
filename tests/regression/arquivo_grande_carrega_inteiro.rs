// T3 #40631 (`fullFileText.test.ts`): o arquivo inteiro é lido sem o BOM do começo (um U+FEFF depois fica), para no teto
// de linhas/bytes ("grande demais") e só as linhas à vista entram no desenho.
use crate::contratos::texto_inteiro::{Inteiro, LIMITE_INTEIRO, MAX_LINHAS, faixa_visivel, ler_inteiro};

fn pasta(nome: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("rizoma-inteiro-{nome}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn tira_o_bom_do_comeco_e_mantem_um_feff_depois() {
    let dir = pasta("bom");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice("one\n\u{feff}two\n".as_bytes());
    std::fs::write(dir.join("a.ts"), &bytes).unwrap();
    assert_eq!(ler_inteiro(&dir.join("a.ts")), Inteiro::Pronto("one\n\u{feff}two\n".into()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn passa_do_teto_de_linhas_ou_de_bytes_vira_grande() {
    let dir = pasta("teto");
    std::fs::write(dir.join("linhas.txt"), "\n".repeat(MAX_LINHAS + 10)).unwrap();
    assert_eq!(ler_inteiro(&dir.join("linhas.txt")), Inteiro::Grande);
    std::fs::write(dir.join("bytes.txt"), "x".repeat(LIMITE_INTEIRO + 1)).unwrap();
    assert_eq!(ler_inteiro(&dir.join("bytes.txt")), Inteiro::Grande);
    std::fs::write(dir.join("bin.dat"), [b'a', 0, b'b']).unwrap();
    assert!(matches!(ler_inteiro(&dir.join("bin.dat")), Inteiro::Falhou(_)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn so_as_linhas_a_vista() {
    // 1000 linhas de 20 px; o recorte mostra de 400 a 600 px do conteúdo que começa em 100.
    assert_eq!(faixa_visivel(1000, 20.0, 100.0, 500.0, 700.0), (20, 31));
    assert_eq!(faixa_visivel(1000, 20.0, 100.0, 0.0, 300.0), (0, 11));
    assert_eq!(faixa_visivel(5, 20.0, 0.0, 0.0, 900.0), (0, 5));
    assert_eq!(faixa_visivel(0, 20.0, 0.0, 0.0, 900.0), (0, 0));
}
