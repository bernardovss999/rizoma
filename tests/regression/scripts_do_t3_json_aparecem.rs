// Porte de t3ProjectFile.test.ts e useT3ProjectFileScripts do T3: o t3.json com comentários e vírgula sobrando vira a lista de scripts; arquivo inválido não mostra nada.
use crate::contratos::projeto_t3::*;

#[test]
fn le_jsonc_com_comentario_e_virgula_sobrando() {
    let arquivo = ler(
        r#"{
      // team scripts
      "iconPath": "assets/logo.svg",
      "scripts": [
        { "name": "Dev", "command": "pnpm dev", "stopOnSettle": true, },
      ],
    }"#,
    )
    .unwrap();
    assert_eq!(arquivo.icon_path.as_deref(), Some("assets/logo.svg"));
    let dev = &arquivo.scripts.unwrap()[0];
    assert_eq!((dev.name.as_str(), dev.command.as_str(), dev.stop_on_settle), ("Dev", "pnpm dev", Some(true)));
    assert_eq!(dev.icone(), "play");
}

#[test]
fn url_dentro_de_comentario_de_bloco_nao_quebra_a_leitura() {
    let arquivo = ler(
        r#"{
        /* See https://t3.codes/schema/t3.json */
        "defaultThreadEnvMode": "worktree"
      }"#,
    )
    .unwrap();
    assert_eq!(arquivo, ArquivoProjeto { default_thread_env_mode: Some("worktree".into()), ..Default::default() });
}

#[test]
fn barra_dupla_dentro_de_texto_fica() {
    let arquivo = ler(r#"{ "scripts": [{ "name": "Docs", "command": "open http://localhost:3000/a,]" }] }"#).unwrap();
    assert_eq!(arquivo.scripts.unwrap()[0].command, "open http://localhost:3000/a,]");
}

#[test]
fn campo_fora_do_esquema_invalida_o_arquivo() {
    // Ícone fora da lista, nome vazio depois de aparar, modo desconhecido e mais de 50 scripts.
    assert_eq!(estado_do_conteudo(Some(r#"{ "scripts": [{ "name": "A", "command": "a", "icon": "rocket" }] }"#)), Estado::Invalido);
    assert_eq!(estado_do_conteudo(Some(r#"{ "scripts": [{ "name": "  ", "command": "a" }] }"#)), Estado::Invalido);
    assert_eq!(estado_do_conteudo(Some(r#"{ "defaultThreadEnvMode": "cloud" }"#)), Estado::Invalido);
    let muitos: Vec<String> = (0..51).map(|i| format!(r#"{{ "name": "s{i}", "command": "x" }}"#)).collect();
    assert_eq!(estado_do_conteudo(Some(&format!(r#"{{ "scripts": [{}] }}"#, muitos.join(",")))), Estado::Invalido);
    assert_eq!(estado_do_conteudo(Some("{ nada")), Estado::Invalido);
    assert!(Estado::Invalido.scripts().is_empty());
}

#[test]
fn chave_desconhecida_e_ignorada_e_texto_e_aparado() {
    let arquivo = ler(r#"{ "futuro": 1, "scripts": [{ "name": " Testes ", "command": " cargo test ", "icon": "test", "runOnWorktreeCreate": true, "async": false }] }"#).unwrap();
    let s = &arquivo.scripts.as_ref().unwrap()[0];
    assert_eq!((s.name.as_str(), s.command.as_str(), s.icone()), ("Testes", "cargo test", "test"));
    assert!(s.segura_o_agente());
    assert_eq!(scripts_ao_criar_worktree(arquivo.scripts.as_ref().unwrap()).len(), 1);
}

#[test]
fn pasta_sem_arquivo_e_ausente_e_com_arquivo_traz_os_scripts() {
    assert_eq!(estado_da_pasta(None), Estado::Ausente);
    let pasta = std::env::temp_dir().join(format!("rizoma-t3json-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let _ = std::fs::remove_file(pasta.join(NOME_DO_ARQUIVO));
    assert_eq!(estado_da_pasta(Some(&pasta)), Estado::Ausente);
    std::fs::write(pasta.join(NOME_DO_ARQUIVO), r#"{ "scripts": [{ "name": "Build", "command": "cargo build", "icon": "build" }] }"#).unwrap();
    let scripts = scripts_da_pasta(Some(&pasta));
    assert_eq!(scripts.len(), 1);
    assert_eq!(scripts[0].icone(), "build");
    let _ = std::fs::remove_dir_all(&pasta);
}
