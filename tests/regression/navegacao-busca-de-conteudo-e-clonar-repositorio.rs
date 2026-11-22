// Paleta sem busca no conteúdo do projeto nem clonar/criar repositório: a lógica pura dessas três coisas.
use super::*;

#[test]
fn busca_de_conteudo_acha_linhas_sem_distinguir_maiusculas_e_respeita_o_limite() {
    let dir = std::env::temp_dir().join(format!("rizoma-busca-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("node_modules")).unwrap();
    std::fs::write(dir.join("src/a.txt"), "um\n  Orçamento da casa  \nfim\norcamento de novo\n").unwrap();
    std::fs::write(dir.join("node_modules/b.txt"), "orçamento escondido\n").unwrap();
    std::fs::write(dir.join("bin.dat"), [0xff_u8, 0xfe, 0x00, 0x80]).unwrap();
    let hits = search_content(&dir, "ORÇAMENTO", 10);
    assert_eq!(hits, vec![ContentHit { path: "src/a.txt".into(), line: 2, text: "Orçamento da casa".into() }]);
    assert_eq!(search_content(&dir, "orcamento", 1).len(), 1);
    assert!(search_content(&dir, "   ", 10).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn endereco_git_e_nome_da_pasta_do_clone() {
    assert!(is_git_url("https://github.com/pingdotgg/t3code.git"));
    assert!(is_git_url("git@github.com:pingdotgg/t3code.git"));
    assert!(!is_git_url("nova conversa"));
    assert!(!is_git_url("https://x"));
    assert_eq!(repo_name_from_url("https://github.com/pingdotgg/t3code.git").as_deref(), Some("t3code"));
    assert_eq!(repo_name_from_url("https://github.com/pingdotgg/t3code/").as_deref(), Some("t3code"));
    assert_eq!(repo_name_from_url("git@github.com:pingdotgg/t3code.git").as_deref(), Some("t3code"));
}

#[test]
fn nome_de_pasta_recusa_separadores_e_so_pontos() {
    assert_eq!(folder_name("  meu-site ").as_deref(), Some("meu-site"));
    assert_eq!(folder_name("a/b"), None);
    assert_eq!(folder_name(r"a\b"), None);
    assert_eq!(folder_name(".."), None);
    assert_eq!(folder_name(""), None);
    assert_eq!(folder_name("x:y"), None);
}
