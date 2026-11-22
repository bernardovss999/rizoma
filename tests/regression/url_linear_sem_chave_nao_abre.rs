use crate::contratos::issues::{self, Category, ListState};

// URL do Linear sem a chave EQUIPE-n, ou http, não pode virar issue.
#[test]
fn url_linear_exige_https_e_chave_e_o_quadro_local_fecha() {
    assert!(issues::parse_linear_url("https://linear.app/acme/issue/ENG-12/titulo").is_some());
    assert!(issues::parse_linear_url("https://linear.app/acme/issue/eng-12").is_none());
    assert!(issues::parse_linear_url("https://linear.app/acme/issue/ENG-0").is_none());
    let mut list = Vec::new();
    assert!(issues::create(&mut list, "", "", "https://linear.app/acme/issue/ENG-0", "", "", 1).is_err());
    let key = issues::create(&mut list, "Local", "texto", "", "t", "site", 2).unwrap();
    assert_eq!(key, "RZ-1");
    assert!(issues::set_category(&mut list, &key, Category::Closed, 3));
    assert!(issues::list_filtered(&list, ListState::Open).is_empty());
}
