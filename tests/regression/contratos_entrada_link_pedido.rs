// Entrada "vincular pedido": URL de host conhecido, número contra o repositório da conversa, comandos de checkout e mensagens de erro (porte de pullRequestLinkInput.test.ts).
use crate::contratos::clientes_controle::*;
use crate::contratos::registro_controle::*;

fn gh_web(n: u64) -> Option<String> {
    Especie::Github.change_request_url(&EntradaUrl { host: "github.com".into(), repository: "acme/web".into(), number: n, ..Default::default() })
}

fn az_web(n: u64) -> Option<String> {
    Especie::AzureDevops.change_request_url(&EntradaUrl { host: "ssh.dev.azure.com".into(), repository: "v3/org/project/web".into(), number: n, ..Default::default() })
}

fn nenhuma(_: u64) -> Option<String> {
    None
}

fn projeto(def: Especie, host: &str, repo: &str, f: fn(u64) -> Option<String>) -> ProjetoLink {
    ProjetoLink { host: host.into(), repository: repo.into(), terminology: def.change_request(), definition: def, remote_url: None, web_url: None, url_fixa: Some(f) }
}

fn link(host: &str, repo: &str, n: u64, url: &str) -> Option<ResultadoLink> {
    Some(ResultadoLink::Link(LinkResolvido { host: host.into(), repository: repo.into(), number: n, url: url.into() }))
}

#[test]
fn canonicaliza_as_duas_rotas_do_gitcafe() {
    for host in ["git.cafe", "staging.git.cafe"] {
        for (repository, route) in [("web", "pull"), ("web", "pulls"), ("pull", "pull"), ("pull", "pulls"), ("pulls", "pull"), ("pulls", "pulls")] {
            let url = format!("https://{host}/acme/{repository}/{route}/42");
            let u = crate::contratos::url::parse_url(&url, None).unwrap();
            assert!(Especie::Gitcafe.parse_change_request_url(&u).is_some(), "{url}");
            assert_eq!(parse_pull_request_reference(&url).as_deref(), Some(url.as_str()));
            assert_eq!(
                resolve_link_pull_request_input(&url, None, &|_| true),
                link(host, &format!("acme/{repository}"), 42, &format!("https://{host}/acme/{repository}/pulls/42")),
                "{url}"
            );
        }
    }
}

#[test]
fn vincula_url_de_host_suportado_sem_projeto_na_conversa() {
    for (url, host) in [
        ("https://bitbucket.org/acme/web/pull-requests/42", "bitbucket.org"),
        ("https://github.acme.test/acme/web/pull/42", "github.acme.test"),
        ("https://git.acme.test/acme/web/-/merge_requests/42", "git.acme.test"),
    ] {
        let r = resolve_link_pull_request_input(&format!(" {url} "), None, &|c| c.host == host);
        assert_eq!(r, link(host, "acme/web", 42, url), "{url}");
    }
}

#[test]
fn valida_o_repositorio_azure_inteiro() {
    let tem = |r: &LinkResolvido| r.host == "dev.azure.com" && r.repository == "org-a/project/_git/web";
    match resolve_link_pull_request_input("https://dev.azure.com/org-a/project/_git/web/pullrequest/42", None, &tem) {
        Some(ResultadoLink::Link(l)) => assert_eq!((l.repository.as_str(), l.number), ("org-a/project/_git/web", 42)),
        outro => panic!("{outro:?}"),
    }
    match resolve_link_pull_request_input("https://dev.azure.com/org-b/project/_git/web/pullrequest/42", None, &tem) {
        Some(ResultadoLink::Erro(e)) => assert!(e.contains("org-b/project/_git/web"), "{e}"),
        outro => panic!("{outro:?}"),
    }
}

#[test]
fn numero_azure_vira_url_canonica_do_navegador() {
    let p = projeto(Especie::AzureDevops, "ssh.dev.azure.com", "v3/org/project/web", az_web);
    assert_eq!(
        resolve_link_pull_request_input("#42", Some(&p), &|_| true),
        link("dev.azure.com", "org/project/_git/web", 42, "https://dev.azure.com/org/project/_git/web/pullrequest/42")
    );
}

#[test]
fn numero_resolve_contra_o_repositorio_da_conversa() {
    let p = projeto(Especie::Github, "github.com", "acme/web", gh_web);
    assert_eq!(resolve_link_pull_request_input("#42", Some(&p), &|_| true), link("github.com", "acme/web", 42, "https://github.com/acme/web/pull/42"));
}

#[test]
fn nomeia_o_pedido_do_host_quando_nao_ha_url_para_o_numero() {
    let p = ProjetoLink { terminology: Especie::Gitlab.change_request(), ..projeto(Especie::Github, "github.com", "acme/web", nenhuma) };
    assert_eq!(
        resolve_link_pull_request_input("#42", Some(&p), &|_| true),
        Some(ResultadoLink::Erro("Paste a full URL; this project's host has no known merge request URL.".into()))
    );
}

#[test]
fn vincula_url_de_outro_repositorio_num_host_com_projeto() {
    let p = projeto(Especie::Github, "github.com", "acme/web", gh_web);
    assert_eq!(
        resolve_link_pull_request_input("https://github.com/acme/api/pull/7", Some(&p), &|r| r.host == "github.com"),
        link("github.com", "acme/api", 7, "https://github.com/acme/api/pull/7")
    );
}

#[test]
fn recusa_url_num_host_sem_checkout() {
    let p = projeto(Especie::Github, "github.com", "acme/web", gh_web);
    match resolve_link_pull_request_input("https://gitlab.com/acme/api/-/merge_requests/7", Some(&p), &|_| false) {
        Some(ResultadoLink::Erro(e)) => assert!(e.contains("gitlab.com")),
        outro => panic!("{outro:?}"),
    }
}

#[test]
fn numero_sem_repositorio_pede_a_url_inteira() {
    assert_eq!(
        resolve_link_pull_request_input("42", None, &|_| true),
        Some(ResultadoLink::Erro("Paste the full pull request URL; this thread has no repository to resolve the number against.".into()))
    );
    assert_eq!(resolve_link_pull_request_input("#0", None, &|_| true), None);
    assert_eq!(resolve_link_pull_request_input("feature/x", None, &|_| true), None);
}

#[test]
fn aceita_urls_legadas_do_azure() {
    for url in [
        "https://acme.visualstudio.com/project/_git/t3code/pullrequest/42",
        "https://acme.visualstudio.com/DefaultCollection/project/_git/t3code/pullrequest/42",
    ] {
        assert_eq!(parse_pull_request_reference(url).as_deref(), Some(url));
    }
}

#[test]
fn aceita_merge_requests_de_gitlab_proprio() {
    for url in ["https://code.example.com/group/project/-/merge_requests/42", "http://git.internal/group/sub/project/-/merge_requests/7"] {
        assert_eq!(parse_pull_request_reference(url).as_deref(), Some(url));
    }
}

#[test]
fn aceita_pr_do_github_enterprise_e_o_comando_gh() {
    for url in ["https://github.acme.test/acme/web/pull/42", "https://git.corp.example/acme/web/pull/42/files?diff=split"] {
        assert_eq!(parse_pull_request_reference(url).as_deref(), Some(url));
        assert_eq!(parse_pull_request_reference(&format!("gh pr checkout {url}")).as_deref(), Some(url));
    }
}

#[test]
fn aceita_comandos_de_checkout_com_numero() {
    assert_eq!(parse_pull_request_reference("gh pr checkout 42").as_deref(), Some("42"));
    assert_eq!(parse_pull_request_reference("glab mr checkout 42").as_deref(), Some("42"));
    assert_eq!(parse_pull_request_reference("az repos pr checkout --id=42").as_deref(), Some("42"));
    assert_eq!(parse_pull_request_reference("az repos pr checkout --id 42 --remote-name origin").as_deref(), Some("42"));
    assert_eq!(parse_pull_request_reference("tea pulls co 9").as_deref(), Some("9"));
}

#[test]
fn recusa_o_que_nao_e_pedido() {
    assert_eq!(parse_pull_request_reference("feature/my-branch"), None);
    assert_eq!(parse_pull_request_reference("   "), None);
}

#[test]
fn projeto_do_link_a_partir_da_identidade() {
    let id = Identidade {
        canonical_key: Some("github.com/acme/web".into()),
        remote_url: Some("git@github.com:acme/web.git".into()),
        provider: Some("github".into()),
        display_name: Some("acme/web".into()),
        ..Default::default()
    };
    let p = pull_request_link_project(Some(&id)).unwrap();
    assert_eq!((p.host.as_str(), p.repository.as_str(), p.terminology.singular), ("github.com", "acme/web", "pull request"));
    assert_eq!(p.web_url_de(5).as_deref(), Some("https://github.com/acme/web/pull/5"));
    assert!(pull_request_link_project(Some(&Identidade::default())).is_none());
    assert!(pull_request_link_project(None).is_none());
}
