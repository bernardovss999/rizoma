// Bug (v0.2.0): a lista pedia só `number,title,url` à gh, então toda issue do GitHub aparecia "Sem descrição".
use super::{aplicar_vindas, ler_github_com};

/// Responde como a `gh`: só os campos pedidos em `--json`, e só as issues do `--state` pedido.
pub(super) fn gh_de_mentira(args: &[&str], issues: &[serde_json::Value]) -> Result<String, String> {
    let valor = |nome: &str| args.iter().position(|a| *a == nome).and_then(|i| args.get(i + 1)).copied().unwrap_or("");
    let estado = valor("--state").to_uppercase();
    let campos: Vec<&str> = valor("--json").split(',').collect();
    let lista: Vec<serde_json::Value> = issues
        .iter()
        .filter(|i| estado == "ALL" || i["state"].as_str() == Some(estado.as_str()))
        .map(|i| serde_json::Value::Object(i.as_object().unwrap().iter().filter(|(k, _)| campos.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect()))
        .collect();
    Ok(serde_json::Value::Array(lista).to_string())
}

pub(super) fn repo_de_teste(nome: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rz-forja-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    crate::gitops::git_output(&dir, &["init", "-q"]).unwrap();
    crate::gitops::git_output(&dir, &["remote", "add", "origin", "https://github.com/o/r.git"]).unwrap();
    dir
}

#[test]
fn issues_do_github_sem_descricao() {
    let dir = repo_de_teste("descricao");
    let fixture: Vec<serde_json::Value> = serde_json::from_str(include_str!("../fixtures/gh-issue-list.json")).unwrap();
    let lidas = ler_github_com(&dir, &|args| gh_de_mentira(args, &fixture)).unwrap();
    let (mut list, mut extras) = (Vec::new(), crate::contratos::issues_extras::Mapa::new());
    aplicar_vindas(&mut list, &mut extras, lidas, 10);
    let nove = list.iter().find(|i| i.key == "o/r#9").expect("a issue 9 entrou");
    assert!(nove.body.contains("Passos para reproduzir"), "a descrição veio da gh: {:?}", nove.body);
    assert_eq!(extras.get("o/r#9").map(|e| e.labels.clone()).unwrap_or_default(), ["bug"], "as etiquetas do GitHub entram");
    assert_eq!(extras.get("o/r#9").map(|e| e.assignees.clone()).unwrap_or_default(), ["bia"], "os responsáveis do GitHub entram");
    let _ = std::fs::remove_dir_all(&dir);
}
