// Porte de useLocalStorage.test.ts do T3: com o armazenamento indisponível a leitura falha dizendo a operação, e volta a funcionar quando ele reabre (o erro não fica guardado).
use crate::contratos::armazem_local::*;

#[test]
fn tenta_de_novo_quando_o_armazenamento_volta() {
    let base = std::env::temp_dir().join(format!("rizoma-armazem-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let caminho = base.join("local.json");
    // Indisponível: no lugar do arquivo há uma pasta.
    std::fs::create_dir_all(&caminho).unwrap();
    let armazem = ArmazemLocal::new(&caminho);
    let erro = armazem.ler::<String>("read-key").unwrap_err();
    assert_eq!(erro, ErroArmazem { operacao: "read", chave: "read-key".into() });
    assert_eq!(erro.to_string(), "Não consegui ler o item read-key do armazenamento local.");

    std::fs::remove_dir_all(&caminho).unwrap();
    std::fs::write(&caminho, r#"{ "read-key": "saved value" }"#).unwrap();
    assert_eq!(armazem.ler::<String>("read-key").unwrap().as_deref(), Some("saved value"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn gravar_ler_apagar_e_decode_errado() {
    let base = std::env::temp_dir().join(format!("rizoma-armazem2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let armazem = ArmazemLocal::new(base.join("local.json"));
    assert_eq!(armazem.ler::<u32>("n").unwrap(), None);
    armazem.gravar("n", &7u32).unwrap();
    armazem.gravar("s", &"texto").unwrap();
    assert_eq!(armazem.ler::<u32>("n").unwrap(), Some(7));
    assert_eq!(armazem.ler::<u32>("s").unwrap_err().operacao, "decode");
    armazem.apagar("n").unwrap();
    assert_eq!(armazem.ler::<u32>("n").unwrap(), None);
    assert_eq!(armazem.ler::<String>("s").unwrap().as_deref(), Some("texto"));
    let sem_pasta = ArmazemLocal::new(base.join("nao-existe").join("local.json"));
    assert_eq!(sem_pasta.gravar("k", &1).unwrap_err().operacao, "write");
    let _ = std::fs::remove_dir_all(&base);
}
