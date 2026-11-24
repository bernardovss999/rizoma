// Scripts, PRs e pastas abertas gravavam `<projeto>/.rizoma/*.json`: sujavam o repositório do usuário e travavam a troca de ramo.
use crate::desktop::estado_da_interface::{arquivo_migrando, pasta_do_projeto};
use crate::desktop::paineis::{salvar_script, scripts_personalizados};

#[test]
fn scripts_ficam_na_pasta_de_dados_e_o_arquivo_antigo_migra() {
    let dir = std::env::temp_dir().join(format!("rz-estado-fora-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(dir.join(".rizoma")).unwrap();
    std::fs::write(dir.join(".rizoma").join("scripts.json"), r#"[{"nome":"velho","comando":"echo velho"}]"#).unwrap();
    // A primeira leitura move o arquivo antigo para a pasta de dados do app.
    let lidos = scripts_personalizados(&dir);
    assert_eq!(lidos.len(), 1);
    assert_eq!(lidos[0].nome, "velho");
    assert!(!dir.join(".rizoma").exists(), "nada sobra dentro do projeto do usuário");
    assert!(pasta_do_projeto(&dir).join("scripts.json").is_file(), "o estado foi para a pasta de dados");
    // Salvar um script novo não recria a pasta no projeto.
    salvar_script(&dir, "novo", "echo novo").unwrap();
    assert!(!dir.join(".rizoma").exists());
    assert_eq!(scripts_personalizados(&dir).len(), 2);
    // Pasta somente leitura: o estado continua sendo gravável (é da pasta de dados, não do projeto).
    assert!(arquivo_migrando(&dir, "outro.json").starts_with(pasta_do_projeto(&dir)));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(pasta_do_projeto(&dir)).ok();
}
