// Alvo de um link de issue: projeto vinculado ao repositório, empréstimo no mesmo host, fork, porta do servidor, Linear por equipe e host parecido virando link comum (porte de issueLinks.test.ts).
use crate::contratos::clientes_controle::*;
use crate::contratos::registro_controle::*;

fn projeto(id: &str, repository: &str, origin: Option<&str>) -> ProjetoIssue {
    let mut partes = repository.split('/');
    ProjetoIssue {
        id: id.into(),
        repository_identity: Some(Identidade {
            canonical_key: Some(format!("github.com/{repository}")),
            provider: Some("github".into()),
            display_name: Some(repository.into()),
            owner: partes.next().map(str::to_string),
            name: partes.next().map(str::to_string),
            origin: origin.map(|o| OrigemRepositorio { canonical_key: format!("github.com/{o}"), remote_url: None, display_name: Some(o.into()) }),
            ..Default::default()
        }),
    }
}

fn enterprise(id: &str, host: &str) -> ProjetoIssue {
    ProjetoIssue {
        id: id.into(),
        repository_identity: Some(Identidade {
            canonical_key: Some(format!("{host}/acme/web")),
            provider: Some("github".into()),
            display_name: Some("acme/web".into()),
            owner: Some("acme".into()),
            name: Some("web".into()),
            ..Default::default()
        }),
    }
}

fn projetos() -> Vec<ProjetoIssue> {
    vec![projeto("p1", "acme/api", None), projeto("p2", "acme/web", None)]
}

#[test]
fn le_issue_pelo_projeto_vinculado_ao_repositorio() {
    let ps = projetos();
    let (_, r) = resolve_issue_link_target("https://github.com/acme/web/issues/7", &ps, None, None).unwrap();
    assert_eq!(r, RefIssue { project_id: "p2".into(), tracker: "github".into(), host: "github.com".into(), scope: "acme/web".into(), key: "7".into() });
}

#[test]
fn empresta_projeto_do_mesmo_host_para_repositorio_sem_vinculo() {
    let ps = projetos();
    let (_, r) = resolve_issue_link_target("https://github.com/other/repo/issues/9", &ps, None, None).unwrap();
    assert_eq!((r.project_id.as_str(), r.tracker.as_str(), r.host.as_str(), r.scope.as_str(), r.key.as_str()), ("p1", "github", "github.com", "other/repo", "9"));
}

#[test]
fn issue_do_fork_e_lida_pelo_fork() {
    let ps = vec![projeto("p1", "acme/api", None), projeto("fork", "acme/web", Some("me/web"))];
    let (_, r) = resolve_issue_link_target("https://github.com/me/web/issues/3", &ps, None, None).unwrap();
    assert_eq!((r.project_id.as_str(), r.scope.as_str(), r.key.as_str()), ("fork", "me/web", "3"));
}

#[test]
fn prefere_o_projeto_na_porta_do_link() {
    let ps = vec![enterprise("bare", "github.example.com"), enterprise("ported", "github.example.com:8443")];
    let (_, r) = resolve_issue_link_target("https://github.example.com:8443/acme/web/issues/7", &ps, None, None).unwrap();
    assert_eq!(r.project_id, "ported");
    // O nome do Enterprise Server não precisa dizer "github": o projeto nele responde por ele.
    let custom = vec![enterprise("custom", "code.acme.test")];
    let (_, r) = resolve_issue_link_target("https://code.acme.test/acme/web/issues/7", &custom, None, None).unwrap();
    assert_eq!((r.project_id.as_str(), r.host.as_str(), r.key.as_str()), ("custom", "code.acme.test", "7"));
}

#[test]
fn linear_pela_equipe_senao_qualquer_projeto_no_linear() {
    let ps = projetos();
    let rastreadores = Rastreadores {
        trackers: vec![ConexaoRastreador { tracker: "linear".into(), account: Some("julius".into()), workspace: Some("acme".into()) }],
        bindings: vec![("p1".into(), "linear".into(), "API".into()), ("p2".into(), "linear".into(), "WEB".into())],
    };
    let resolve = |url: &str| resolve_issue_link_target(url, &ps, None, Some(&rastreadores)).map(|(_, r)| r);
    assert_eq!(
        resolve("https://linear.app/acme/issue/WEB-17/fix-it"),
        Some(RefIssue { project_id: "p2".into(), tracker: "linear".into(), host: "linear.app".into(), scope: "WEB".into(), key: "WEB-17".into() })
    );
    let r = resolve("https://linear.app/acme/issue/OPS-3").unwrap();
    assert_eq!((r.project_id.as_str(), r.scope.as_str(), r.key.as_str()), ("p1", "OPS", "OPS-3"));
    assert_eq!(resolve("https://linear.app.evil.example/acme/issue/WEB-17"), None);
    // Chaves de equipe se repetem entre espaços; só os links do espaço conectado são dele.
    assert_eq!(resolve("https://linear.app/othercorp/issue/WEB-17"), None);
    assert!(resolve_issue_link_target("https://linear.app/acme/issue/WEB-17", &ps, None, None).is_none());
    assert!(is_standalone_issue_link("https://linear.app/acme/issue/WEB-17"));
    assert!(may_contain_standalone_issue_link("veja linear.app/acme"));
    assert!(!may_contain_standalone_issue_link("nada aqui"));
}

#[test]
fn host_parecido_e_pull_request_ficam_links_comuns() {
    let ps = projetos();
    for url in ["https://github.com.evil.example/acme/web/issues/7", "https://github.com/acme/web/pull/7"] {
        assert!(resolve_issue_link_target(url, &ps, None, None).is_none(), "{url}");
    }
}

#[test]
fn projeto_preferido_ganha_entre_emprestimos() {
    let ps = projetos();
    let (_, r) = resolve_issue_link_target("https://github.com/other/repo/issues/9", &ps, Some("p2"), None).unwrap();
    assert_eq!(r.project_id, "p2");
}
