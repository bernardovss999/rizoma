// Porte de templates/candidates/update do IssueService do T3: etiquetas e responsáveis sem repetir, candidatos do repositório, gh com --add-label/--reason "not planned" e modelos de .github/ISSUE_TEMPLATE.
use crate::contratos::issues::{self, Category};
use crate::contratos::issues_extras::*;
use crate::contratos::issues_servico::{OperacaoGh, aplicar_gh, gh_issue_args, registro_padrao};

#[test]
fn etiqueta_e_responsavel_nao_repetem_e_saem_sem_diferenciar_maiusculas() {
    let mut m = Mapa::new();
    assert!(alterar(&mut m, "RZ-1", Campo::Etiqueta, " bug ", true));
    assert!(!alterar(&mut m, "RZ-1", Campo::Etiqueta, "BUG", true));
    assert!(alterar(&mut m, "RZ-1", Campo::Responsavel, "@bernardo", true));
    assert_eq!(m["RZ-1"].assignees, ["bernardo"]);
    assert!(alterar(&mut m, "RZ-1", Campo::Etiqueta, "Bug", false));
    assert!(alterar(&mut m, "RZ-1", Campo::Responsavel, "bernardo", false));
    assert!(m.is_empty(), "issue sem nada sai do arquivo");
    assert!(!alterar(&mut m, "RZ-1", Campo::Etiqueta, "   ", true));
}

#[test]
fn candidatos_juntam_o_repositorio_e_o_que_esta_em_uso() {
    let mut m = Mapa::new();
    alterar(&mut m, "RZ-1", Campo::Etiqueta, "interface", true);
    let c = candidatos(&m, Campo::Etiqueta, &["bug".into(), "Interface".into()]);
    assert_eq!(c, ["bug", "Interface"]);
    assert_eq!(ler_etiquetas_gh(r#"[{"name":"bug"},{"name":"docs"}]"#), ["bug", "docs"]);
    assert_eq!(ler_responsaveis_gh(r#"[{"login":"octo","id":1}]"#), ["octo"]);
    assert!(ler_etiquetas_gh("não é json").is_empty());
}

#[test]
fn gh_recebe_etiqueta_responsavel_e_fechar_como_nao_planejada() {
    assert_eq!(gh_args("o/r#7", Campo::Etiqueta, "bug", true).unwrap(), ["issue", "edit", "7", "--repo", "o/r", "--add-label", "bug"]);
    assert_eq!(gh_args("o/r#7", Campo::Responsavel, "@octo", false).unwrap()[5..], ["--remove-assignee".to_string(), "octo".to_string()]);
    assert!(gh_args("RZ-1", Campo::Etiqueta, "bug", true).is_none());
    assert_eq!(gh_issue_args("o/r#7", &OperacaoGh::FecharNaoPlanejada).unwrap().0, ["issue", "close", "7", "--repo", "o/r", "--reason", "not planned"]);
    assert_eq!(gh_issue_args("o/r#7", &OperacaoGh::Etiqueta { nome: "bug".into(), acrescentar: true }).unwrap().0[1], "edit");
}

#[test]
fn fechar_como_nao_planejada_muda_o_estado_local() {
    let mut list = Vec::new();
    let key = issues::create(&mut list, "Ideia", "", "", "", "", 1).unwrap();
    aplicar_gh(&mut list, &registro_padrao(), &key, &OperacaoGh::FecharNaoPlanejada, 2).unwrap();
    assert_eq!((list[0].category, list[0].state.as_str()), (Category::Closed, "Não planejada"));
    assert!(registro_padrao().get("local").unwrap().caps.labels);
}

#[test]
fn modelos_em_markdown_e_formulario_yaml() {
    let md = ler_modelo_md("bug.md", "---\r\nname: Relato de bug\r\nabout: \"Algo quebrou\"\r\ntitle: '[bug] '\r\nlabels: [\"bug\", ui]\r\nassignees: octo\r\n---\r\n## Passos\r\n").unwrap();
    assert_eq!((md.nome.as_str(), md.sobre.as_str(), md.titulo.as_str(), md.corpo.as_str()), ("Relato de bug", "Algo quebrou", "[bug]", "## Passos"));
    assert_eq!((md.etiquetas, md.responsaveis), (vec!["bug".to_string(), "ui".to_string()], vec!["octo".to_string()]));
    assert!(ler_modelo_md("x.md", "sem cabeçalho").is_none());
    let yml = ler_modelo_yml(
        "feature.yml",
        "name: Pedido de recurso\ndescription: Uma ideia\nlabels: [enhancement]\nbody:\n  - type: textarea\n    attributes:\n      label: O que falta\n  - type: input\n    attributes:\n      label: Contexto\n",
    )
    .unwrap();
    assert_eq!(yml.nome, "Pedido de recurso");
    assert_eq!(yml.etiquetas, ["enhancement"]);
    assert_eq!(yml.corpo, "### O que falta\n\n### Contexto");
}

#[test]
fn modelos_da_pasta_ignoram_config_e_vem_em_ordem() {
    let pasta = std::env::temp_dir().join(format!("rizoma-modelos-{}", std::process::id()));
    let dir = pasta.join(".github").join("ISSUE_TEMPLATE");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.yml"), "blank_issues_enabled: false\nname: nao\n").unwrap();
    std::fs::write(dir.join("b.md"), "---\nname: B\n---\ncorpo").unwrap();
    std::fs::write(dir.join("a.yml"), "name: A\n").unwrap();
    let nomes: Vec<String> = modelos(&pasta).into_iter().map(|m| m.nome).collect();
    assert_eq!(nomes, ["A", "B"]);
    assert!(modelos(&pasta.join("nada")).is_empty());
    let _ = std::fs::remove_dir_all(&pasta);
}
