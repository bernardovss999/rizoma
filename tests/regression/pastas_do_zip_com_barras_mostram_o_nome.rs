// Arquivo .zip na aba Arquivos lista pastas e arquivos; pastas com barras à esquerda ou repetidas mostram o nome (T3 #41301).
use crate::t3::paineis::arquivo_zip::{EntradaZip, filhos, listar, zip_guardado};

fn e(path: &str, size: u64) -> EntradaZip {
    EntradaZip { path: path.into(), directory: path.ends_with('/'), size, modified: None }
}

#[test]
fn pastas_com_barras_a_esquerda_e_repetidas_mostram_o_nome() {
    let entradas = [e("/docs/", 0), e("//docs//a.txt", 3), e("docs/b.txt", 4), e("/raiz.txt", 1), e("raiz.txt", 2)];
    let raiz = filhos(&entradas, "");
    let nomes: Vec<(&str, bool)> = raiz.iter().map(|f| (f.path.as_str(), f.directory)).collect();
    assert_eq!(nomes, [("docs", true), ("raiz.txt", false), ("raiz.txt", false)], "uma pasta docs; /raiz.txt e raiz.txt são duas linhas");
    assert_eq!(raiz[0].size, 7, "a pasta soma o que contém");
    let entradas_crus: Vec<&str> = raiz[1..].iter().map(|f| f.entry_path.as_str()).collect();
    assert!(entradas_crus.contains(&"/raiz.txt") && entradas_crus.contains(&"raiz.txt"), "cada linha abre a sua entrada");
    let dentro: Vec<String> = filhos(&entradas, "docs/").into_iter().map(|f| f.path).collect();
    assert_eq!(dentro, ["docs/a.txt", "docs/b.txt"]);
}

#[test]
fn le_o_diretorio_central_de_um_zip_real() {
    let bytes = zip_guardado(&[("/pasta//um.txt", b"um"), ("pasta/dois.txt", b"dois!"), ("leia.md", b"# oi")]);
    let entradas = listar(&bytes).expect("zip legível");
    assert_eq!(entradas.len(), 3);
    assert_eq!(entradas[0].modified.as_deref(), Some("2025-11-23 00:00"));
    let raiz: Vec<String> = filhos(&entradas, "").into_iter().map(|f| f.path).collect();
    assert_eq!(raiz, ["pasta", "leia.md"]);
    assert!(listar(b"PK nada").is_err(), "zip danificado vira erro, não pânico");
}
