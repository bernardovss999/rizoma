//! Testes de `textgen`.

use super::*;

fn ch(path: &str, added: u64, deleted: u64) -> Change {
    Change { path: path.into(), added, deleted }
}

#[test]
fn titulo_tira_cumprimento_e_rodeio() {
    assert_eq!(derive_title("Oi, bom dia! Preciso que você corrija o login que falha no celular.").unwrap(), "Corrija o login que falha no celular");
    assert_eq!(derive_title("Olá. Pode por favor ajustar o espaçamento do menu?").unwrap(), "Ajustar o espaçamento do menu");
    assert_eq!(derive_title("Eu quero que você crie uma página de preços para a padaria").unwrap(), "Crie uma página de preços para a padaria");
}

#[test]
fn titulo_pula_link_cerca_de_codigo_e_so_cumprimento() {
    assert_eq!(derive_title("oi!"), None);
    assert_eq!(derive_title("https://exemplo.com/x"), None);
    assert_eq!(derive_title("```\nlet x = 1;\n```\nRefatore o módulo de contas"), Some("Refatore o módulo de contas".into()));
    assert_eq!(derive_title("Bom dia.\nQuero revisar o PR 12 do site v0.0.12."), Some("Revisar o PR 12 do site v0.0.12".into()));
}

#[test]
fn titulo_tem_no_maximo_60_caracteres_sem_cortar_palavra() {
    let t = derive_title("Atualize a documentação de instalação do aplicativo para incluir os passos do Windows e do macOS").unwrap();
    assert!(t.chars().count() <= 60, "{t}");
    assert!(t.ends_with('…') && !t.contains("  "));
    assert!(!t.trim_end_matches('…').ends_with("macO"), "{t}");
}

#[test]
fn numstat_le_binarios_e_renomeacoes() {
    let raw = "10\t2\tsrc/a.rs\n-\t-\timg/logo.png\n3\t0\tsrc/{velho => novo}/b.rs\n1\t1\tx.rs => y.rs\n";
    let c = parse_numstat(raw);
    assert_eq!(c[0], ch("src/a.rs", 10, 2));
    assert_eq!(c[1], ch("img/logo.png", 0, 0));
    assert_eq!(c[2].path, "src/novo/b.rs");
    assert_eq!(c[3].path, "y.rs");
}

#[test]
fn commit_de_varios_arquivos_na_mesma_pasta_usa_a_pasta_como_escopo() {
    let changes = [ch("src/desktop/extras.rs", 40, 12), ch("src/desktop/inicio.rs", 3, 1), ch("src/desktop/cerebro.rs", 9, 9), ch("src/desktop/oficina.rs", 2, 2)];
    let c = commit_message(Some("main"), &changes, "");
    assert_eq!(c.subject, "feat(desktop): atualiza extras.rs, inicio.rs, cerebro.rs e mais 1");
    assert!(c.subject.chars().count() <= 72);
    assert!(c.body.contains("- src/desktop/extras.rs (+40 −12)") && c.body.contains("4 arquivo(s), +54 −24"));
    assert_eq!(c.branch, "feat/desktop");
}

#[test]
fn commit_tipos_por_arquivo_ramo_e_pedido() {
    assert!(commit_message(None, &[ch("README.md", 3, 1)], "").subject.starts_with("docs"));
    assert!(commit_message(None, &[ch("tests/regression/a.rs", 30, 0), ch("tests/regression/mod.rs", 1, 0)], "").subject.starts_with("test(regression)"));
    assert!(commit_message(None, &[ch("Cargo.toml", 1, 1), ch("Cargo.lock", 20, 4)], "").subject.starts_with("chore"));
    assert!(commit_message(None, &[ch("src/login.rs", 5, 2)], "Conserte o login que falha").subject.starts_with("fix(login): corrige login.rs"));
    assert!(commit_message(Some("fix/menu"), &[ch("src/a.rs", 5, 2), ch("src/b.rs", 1, 1)], "").subject.starts_with("fix:"));
    assert!(commit_message(None, &[ch("src/velho.rs", 2, 80)], "").subject.starts_with("refactor"));
    assert_eq!(commit_message(None, &[ch("src/novo.rs", 80, 0)], "").subject, "feat(novo): adiciona novo.rs");
    assert_eq!(commit_message(None, &[], ""), Commit::default());
}

#[test]
fn commit_com_nomes_enormes_continua_em_72_caracteres() {
    let a = "a".repeat(40);
    let changes = [ch(&format!("{a}.rs"), 1, 1), ch(&format!("{a}2.rs"), 1, 1)];
    let c = commit_message(None, &changes, "");
    assert!(c.subject.chars().count() <= 72, "{}", c.subject);
}

#[test]
fn pr_com_um_commit_usa_o_assunto_dele() {
    let changes = [ch("src/a.rs", 5, 1), ch("tests/a_test.rs", 9, 0)];
    let (title, body) = pr_content("main", "feat/menu", "abc1234 feat(menu): adiciona menu\n", &changes, "oi, faça o menu");
    assert_eq!(title, "feat(menu): adiciona menu");
    assert!(body.starts_with("## Summary\n- feat(menu): adiciona menu"));
    assert!(body.contains("## Testing") && body.contains("tests/a_test.rs"));
}

#[test]
fn pr_com_varios_commits_usa_o_pedido_e_sem_teste_diz_que_nao_rodou() {
    let commits = "c3 terceiro\nb2 segundo\na1 primeiro\n";
    let (title, body) = pr_content("main", "feat/x", commits, &[ch("src/a.rs", 1, 0)], "Bom dia. Adicione login com Google");
    assert_eq!(title, "Adicione login com Google");
    let primeiro = body.find("- primeiro").unwrap();
    assert!(primeiro < body.find("- terceiro").unwrap(), "do mais antigo para o mais novo");
    assert!(body.contains("Não executado"));
    let (sem_pedido, _) = pr_content("main", "feat/menu-mobile", commits, &[], "");
    assert_eq!(sem_pedido, "Menu mobile");
    let (so_ramo, body) = pr_content("main", "x1", "", &[], "");
    assert_eq!(so_ramo, "Alterações de x1");
    assert!(body.contains("Mudanças de x1 contra main"));
}

#[test]
fn guia_ordena_config_primeiro_testes_por_ultimo_e_marca_riscos() {
    let changes = [ch("tests/a_test.rs", 20, 0), ch("src/a.rs", 10, 2), ch("Cargo.toml", 1, 0), ch("Cargo.lock", 9, 3), ch("docs/guia.md", 4, 0)];
    let patch = "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1,3 @@\n+let x = f().unwrap();\n+// TODO tratar erro\n+unsafe { g() }\n-velho\ndiff --git a/tests/a_test.rs b/tests/a_test.rs\n";
    let stops = review_guide(&changes, patch);
    let titles: Vec<&str> = stops.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["Configuração: Cargo.toml", "Arquivos gerados (lockfiles)", "Código: src/a.rs", "Documentação: docs/guia.md", "Teste: tests/a_test.rs"]);
    let code = &stops[2];
    assert!(code.summary.contains("+10") && code.summary.contains("−2"));
    assert!(code.attention.contains("TODO/FIXME (1×)") && code.attention.contains("unwrap()") && code.attention.contains("unsafe"));
    assert!(stops[4].attention.is_empty());
    assert_eq!(stops.iter().flat_map(|s| &s.files).count(), changes.len(), "todo arquivo aparece uma vez");
}

#[test]
fn guia_agrupa_o_excesso_de_arquivos() {
    let changes: Vec<Change> = (0..60).map(|i| ch(&format!("src/f{i}.rs"), 1, 0)).collect();
    let stops = review_guide(&changes, "");
    assert_eq!(stops.len(), 40);
    assert_eq!(stops.iter().map(|s| s.files.len()).sum::<usize>(), 60);
}

#[test]
fn memoria_classifica_por_palavra_chave() {
    assert_eq!(memory_kind("Decidimos usar SQLite em vez de JSON"), "decision");
    assert_eq!(memory_kind("Sempre rode os testes antes do commit"), "rule");
    assert_eq!(memory_kind("Cuidado: o Drive travava a janela"), "gotcha");
    assert_eq!(memory_kind("Criei a página de preços"), "fact");
}

#[test]
fn nota_de_memoria_traz_pedido_resposta_arquivos_e_verificacao() {
    let (title, kind, body) = memory_note(
        "Oi! Conserte o menu mobile que não fecha. Ele fica preso.",
        "Corrigi o menu. A causa era o overflow no body. Testes passaram.",
        &["menu.js".into(), "menu.css".into()],
        Some("testes passaram"),
    );
    assert_eq!(title, "Conserte o menu mobile que não fecha");
    assert_eq!(kind, "gotcha");
    assert!(body.contains("**Pedido:** Conserte o menu mobile que não fecha. Ele fica preso."));
    assert!(body.contains("**Resultado:** Corrigi o menu. A causa era o overflow no body. Testes passaram."));
    assert!(body.contains("menu.js, menu.css") && body.ends_with("**Verificação:** testes passaram"));
    let (_, _, vazio) = memory_note("", "", &[], None);
    assert!(vazio.is_empty());
}
