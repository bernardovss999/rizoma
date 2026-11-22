// Recurso novo: Ctrl+clique na tela do terminal acha o link sob a coluna (ligação do terminal_links à tela).
use super::*;

fn celulas(s: &str) -> Vec<String> {
    s.chars().map(|c| c.to_string()).collect()
}

#[test]
fn acha_a_url_sob_a_coluna_e_nao_fora_dela() {
    let c = celulas("veja https://exemplo.com/a agora");
    assert_eq!(link_na_coluna(&c, 8).unwrap().text, "https://exemplo.com/a");
    assert!(link_na_coluna(&c, 1).is_none());
    assert!(link_na_coluna(&c, 500).is_none());
}

#[test]
fn celula_vazia_conta_como_espaco_e_acha_caminho_com_linha() {
    let mut c = celulas("erro em src/main.rs:12:5");
    c.extend(std::iter::repeat_n(String::new(), 20));
    let l = link_na_coluna(&c, 10).unwrap();
    assert_eq!(l.text, "src/main.rs:12:5");
}
