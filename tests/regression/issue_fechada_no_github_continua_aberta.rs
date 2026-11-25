// Bug (v0.2.0): só as issues abertas eram lidas; a que fechava no GitHub continuava "Aberta" no app para sempre.
use super::issues_do_github_sem_descricao::{gh_de_mentira, repo_de_teste};
use super::{aplicar_vindas, ler_github_com};
use crate::contratos::issues::Category;

#[test]
fn issue_fechada_no_github_continua_aberta() {
    let dir = repo_de_teste("fechada");
    let fixture: Vec<serde_json::Value> = serde_json::from_str(include_str!("../fixtures/gh-issue-list.json")).unwrap();
    let mut list = Vec::new();
    // Da última leitura: a issue 7 estava aberta. No GitHub ela já foi fechada.
    crate::contratos::issues_servico::importar_github(&mut list, "o/r", &[(7, "Menu não fecha".into(), "https://github.com/o/r/issues/7".into(), String::new())], 1);
    let lidas = ler_github_com(&dir, &|args| gh_de_mentira(args, &fixture)).unwrap();
    aplicar_vindas(&mut list, &mut Default::default(), lidas, 10);
    let sete = list.iter().find(|i| i.key == "o/r#7").unwrap();
    assert_eq!(sete.category, Category::Closed, "fechada no GitHub, fechada no app: {sete:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
