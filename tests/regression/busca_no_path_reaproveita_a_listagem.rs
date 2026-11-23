// Busca de comando no PATH lista cada pasta uma vez e reaproveita a listagem enquanto a pasta não muda (T3 #40634).
use crate::t3::paridade_b::lista_path::{achar_no_path, listagens_de, nome_listavel};

#[test]
fn acha_na_ordem_do_path_e_reaproveita_a_listagem() {
    let raiz = std::env::temp_dir().join(format!("rz19-pb-path-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let (a, b) = (raiz.join("a"), raiz.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(b.join("Claude.EXE"), b"x").unwrap();
    // A listagem só é guardada depois que a pasta assentou (2 s sem mudar).
    std::thread::sleep(std::time::Duration::from_millis(2_100));
    let pastas = vec![a.clone(), b.clone()];
    let achado = achar_no_path(&pastas, "claude.exe").expect("acha sem diferenciar caixa");
    assert!(achado.starts_with(&b));
    assert_eq!((listagens_de(&a), listagens_de(&b)), (1, 1));
    assert!(achar_no_path(&pastas, "claude.exe").is_some());
    assert!(achar_no_path(&pastas, "codex.exe").is_none());
    assert_eq!((listagens_de(&a), listagens_de(&b)), (1, 1), "as pastas assentadas não são relidas a cada busca");
    // Um arquivo novo muda a data da pasta: ela é relida e o comando passa a ser achado.
    std::fs::write(a.join("codex.exe"), b"x").unwrap();
    assert_eq!(achar_no_path(&pastas, "codex.exe"), Some(a.join("codex.exe")));
    assert_eq!(listagens_de(&a), 2);
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn nomes_que_a_listagem_nao_garante() {
    assert!(nome_listavel("claude.exe"));
    assert!(!nome_listavel("PROGRA~1.EXE"), "nome 8.3");
    assert!(!nome_listavel("ferramenta."), "ponto no fim");
    assert!(!nome_listavel("ação.exe"), "fora do ASCII");
}
