// Registro de controle de código: links de pedido de sete hosts, mesma ordem de reivindicação, remotos, chaves de repositório, hosts do projeto e vínculos de issue (porte de sourceControlClients.test.ts).
use crate::contratos::clientes_controle::*;
use crate::contratos::registro_controle::*;

fn parse(url: &str) -> Option<(String, String, u64, Option<String>)> {
    source_control_clients().parse_change_request_url(url).map(|p| (p.link.host, p.link.repository, p.link.number, p.link.authority))
}

fn l(host: &str, repo: &str, n: u64) -> Option<(String, String, u64, Option<String>)> {
    Some((host.into(), repo.into(), n, None))
}

fn la(host: &str, repo: &str, n: u64, auth: &str) -> Option<(String, String, u64, Option<String>)> {
    Some((host.into(), repo.into(), n, Some(auth.into())))
}

fn kind_of(url: &str) -> Option<&'static str> {
    source_control_clients().parse_change_request_url(url).map(|p| p.definition.kind())
}

#[test]
fn le_pr_do_github_em_minusculas() {
    assert_eq!(parse("https://github.com/T3Tools/T3Code/pull/123"), l("github.com", "t3tools/t3code", 123));
}

#[test]
fn le_pr_do_gitcafe_nas_rotas_pull_e_pulls() {
    for path in ["pull", "pulls"] {
        let url = format!("https://git.cafe/PingDotGG/T3Code/{path}/23897");
        assert_eq!(parse(&url), l("git.cafe", "pingdotgg/t3code", 23897), "{path}");
        assert_eq!(kind_of(&url), Some("gitcafe"));
    }
    assert_eq!(parse("https://staging.git.cafe/team/repo/pull/7/files"), l("staging.git.cafe", "team/repo", 7));
}

#[test]
fn le_pr_do_cursor_origin_sob_o_host_git_dele() {
    for url in ["https://cursor.com/codebase/Acme.Team/Web-App/pull/42", "http://www.cursor.com/codebase/Acme.Team/Web-App/pull/42/files?w=1#diff"] {
        assert_eq!(parse(url), l("origin.cursor.com", "acme.team/web-app", 42), "{url}");
        assert_eq!(kind_of(url), Some("cursor-origin"));
    }
    assert_eq!(
        source_control_clients().parse_change_request_url("https://cursor.com/codebase/acme/web/pull/42").unwrap().link.repository_url,
        "https://cursor.com/codebase/acme/web"
    );
    assert_eq!(parse("https://cursor.com/codebase/acme/web"), None);
    assert_eq!(kind_of("https://www.cursor.com/updates/pull/42"), None);
    assert_eq!(kind_of("https://github.com/acme/web/pull/42"), Some("github"));
}

#[test]
fn le_forgejo_mesmo_com_github_no_nome_do_host() {
    assert_eq!(parse("https://github.internal/team/repo/pulls/7"), la("github.internal", "team/repo", 7, "github.internal"));
}

#[test]
fn le_pr_do_github_em_qualquer_host_enterprise() {
    assert_eq!(parse("https://code.github.example.com/acme/web/pull/42"), l("code.github.example.com", "acme/web", 42));
    assert_eq!(kind_of("https://scm.example.test/acme/web/pull/42"), Some("github"));
    assert_eq!(
        source_control_clients().change_request_url_from_reference_autolink("https://code.github.example.com/acme/web/issues/42").as_deref(),
        Some("https://code.github.example.com/acme/web/pull/42")
    );
}

#[test]
fn le_merge_request_do_gitlab_em_qualquer_host_com_grupos() {
    assert_eq!(parse("https://gitlab.com/t3tools/platform/t3code/-/merge_requests/42"), l("gitlab.com", "t3tools/platform/t3code", 42));
    assert_eq!(parse("https://code.acme.test/team/project/-/merge_requests/9"), l("code.acme.test", "team/project", 9));
    assert_eq!(
        source_control_clients().change_request_url_from_reference_autolink("https://gitlab.com/team/apps/web/-/merge_requests/42").as_deref(),
        Some("https://gitlab.com/team/apps/web/-/merge_requests/42")
    );
}

#[test]
fn le_bitbucket_e_as_duas_formas_do_azure() {
    assert_eq!(parse("https://bitbucket.org/workspace/repo/pull-requests/5"), l("bitbucket.org", "workspace/repo", 5));
    assert_eq!(parse("https://dev.azure.com/acme/platform/_git/t3code/pullrequest/17"), l("dev.azure.com", "acme/platform/_git/t3code", 17));
    assert_eq!(parse("https://acme.visualstudio.com/platform/_git/t3code/pullrequest/17"), l("acme.visualstudio.com", "platform/_git/t3code", 17));
}

#[test]
fn azure_server_em_portas_diferentes_fica_distinto() {
    let c = source_control_clients();
    for host in ["scm.example.test", "git.cafe", "code.bitbucket.example.test"] {
        let repository = "tfs/collection/project/_git/repo";
        let linked = format!("https://{}:8443/tfs/Collection/Project/_git/Repo/pullrequest/123", host.to_uppercase());
        let other = linked.replace(":8443/", ":9443/");
        assert_eq!(parse(&linked), la(host, repository, 123, &format!("{host}:8443")), "{host}");
        assert!(c.is_same_change_request(&linked, &format!("{linked}?view=files")), "{host}");
        assert!(!c.is_same_change_request(&linked, &other), "{host}");
    }
}

#[test]
fn aguenta_segmentos_finais_barra_e_busca() {
    assert_eq!(parse("https://github.com/t3tools/t3code/pull/123/files?w=1"), l("github.com", "t3tools/t3code", 123));
    assert_eq!(parse("https://github.com/t3tools/t3code/pull/123/"), l("github.com", "t3tools/t3code", 123));
}

#[test]
fn nao_reivindica_o_que_nao_tem_certeza() {
    for link in [
        "https://github.com/t3tools/t3code/issues/123",
        "https://git.cafe/pingdotgg/t3code/issues/23897",
        "https://git.cafe/pingdotgg/t3code/pull/abc",
        "https://git.cafe/pingdotgg/t3code",
        "https://github.com/t3tools/t3code/commit/0a1b2c3",
        "https://github.com/t3tools/t3code",
        "https://github.com/t3tools/t3code/pull/abc",
        "https://gitlab.com/t3tools/t3code/-/issues/12",
        "https://blog.example.test/2026/updates/archive/pull/3",
        "https://scm.example.test/tfs/Collection/Project/_git/Repo",
        "https://scm.example.test/tfs/Collection/Project/pullrequest/123",
        "https://scm.example.test/tfs/Collection/Project/_git/Repo/pullrequest/abc",
        "https://scm.example.test/tfs/Collection/Project/_git/Repo/pullrequest/0",
        "https://scm.example.test/tfs/Collection/Project/_git/Repo/pullrequest/9007199254740992",
        "ftp://scm.example.test/tfs/Collection/Project/_git/Repo/pullrequest/123",
        "javascript:alert(1)//github.com/t3tools/t3code/pull/1",
        "not a url",
    ] {
        assert_eq!(parse(link), None, "{link}");
    }
}

#[test]
fn mesmo_pr_qualquer_caixa_ou_caminho_final() {
    assert!(source_control_clients().is_same_change_request("https://github.com/pingdotgg/t3code/pull/42", "https://github.com/PingDotGG/T3Code/pull/42/files"));
}

#[test]
fn forgejo_compara_pela_autoridade_web() {
    let base = "http://forge.example:3000/git/team/repo/pulls/42";
    for (url, esperado) in [
        ("http://forge.example:3000/git/team/repo/pulls/42/files", true),
        ("http://forge.example:4000/git/team/repo/pulls/42", false),
        ("http://forge.example/git/team/repo/pulls/42", false),
    ] {
        assert_eq!(source_control_clients().is_same_change_request(base, url), esperado, "{url}");
    }
}

#[test]
fn forgejo_e_github_ficam_distintos_num_host_github() {
    assert!(!source_control_clients().is_same_change_request("https://github.internal/team/repo/pulls/42", "https://github.internal/team/repo/pull/42"));
}

#[test]
fn monta_irmao_canonico_a_partir_do_link_lido() {
    let irmao = |url: &str, n: u64| {
        let p = source_control_clients().parse_change_request_url(url).unwrap();
        p.definition.change_request_url(&EntradaUrl { host: p.link.host, repository: p.link.repository, number: n, web_url: Some(p.link.repository_url), ..Default::default() })
    };
    for (url, esperado) in [
        ("http://git.example.test:3000/team/repo/pulls/42/files", "http://git.example.test:3000/team/repo/pulls/43"),
        ("https://github.com/pull/1/pull/42/files", "https://github.com/pull/1/pull/43"),
        ("https://dev.azure.com/acme/project/_git/web/pullrequest/42?view=files", "https://dev.azure.com/acme/project/_git/web/pullrequest/43"),
    ] {
        assert_eq!(irmao(url, 43).as_deref(), Some(esperado), "{url}");
    }
}

#[test]
fn le_de_volta_a_url_do_azure_montada_do_remoto() {
    for (host, repository) in [("ssh.dev.azure.com", "v3/org/project/web"), ("org.visualstudio.com", "defaultcollection/project/_git/web"), ("dev.azure.com", "org/project/_git/web")] {
        let url = source_control_clients()
            .get(Some("azure-devops"))
            .change_request_url(&EntradaUrl { host: host.into(), repository: repository.into(), number: 42, ..Default::default() })
            .unwrap();
        assert_eq!(parse(&url), l("dev.azure.com", "org/project/_git/web", 42), "{host}");
    }
}

#[test]
fn reconhece_remotos_numa_ordem_fixa() {
    let k = |u: &str| source_control_clients().recognize_remote(u).map(|p| p.kind);
    assert_eq!(k("https://gitea.github.example/o/r").as_deref(), Some("forgejo"));
    assert_eq!(k("https://forgejo.gitlab.example/o/r").as_deref(), Some("forgejo"));
    assert_eq!(k("https://gitlab.github.example/o/r").as_deref(), Some("github"));
    assert_eq!(k("https://bitbucket.gitlab.example/o/r").as_deref(), Some("gitlab"));
    assert_eq!(k("https://bitbucket.visualstudio.com/p/_git/r").as_deref(), Some("azure-devops"));
    assert_eq!(k("git@git.cafe:pingdotgg/t3code.git").as_deref(), Some("gitcafe"));
    assert_eq!(k("https://origin.cursor.com/acme/web.git").as_deref(), Some("cursor-origin"));
}

#[test]
fn remoto_sem_dono_e_desconhecido_e_caminho_local_nao_tem_host() {
    let c = source_control_clients();
    assert_eq!(
        c.recognize_remote("https://self-hosted.example.test:8443/group/repo.git"),
        Some(InfoProvedor { kind: "unknown".into(), name: "self-hosted.example.test:8443".into(), base_url: "https://self-hosted.example.test:8443".into() })
    );
    assert_eq!(
        c.recognize_remote("git@github-work:owner/repo.git"),
        Some(InfoProvedor { kind: "unknown".into(), name: "github-work".into(), base_url: "https://github-work".into() })
    );
    for local in ["/srv/git/repo.git", "C:/repos/project", "file:///srv/git/repo.git", ""] {
        assert_eq!(c.recognize_remote(local), None, "{local}");
    }
}

#[test]
fn chaves_de_repositorio_dos_remotos() {
    for (remote, key) in [
        ("git@github.com:T3Tools/T3Code.git", "github.com/t3tools/t3code"),
        ("ssh://git@gitlab.company.com:2222/team/project.git", "gitlab.company.com/team/project"),
        ("git@ssh.dev.azure.com:v3/T3Tools/Platform/T3Code", "dev.azure.com/t3tools/platform/_git/t3code"),
        ("T3Tools@vs-ssh.visualstudio.com:v3/T3Tools/Platform/T3Code", "t3tools.visualstudio.com/platform/_git/t3code"),
        ("https://T3Tools.visualstudio.com/DefaultCollection/Platform/_git/T3Code", "t3tools.visualstudio.com/defaultcollection/platform/_git/t3code"),
        ("git@ssh.dev.azure.com:v3/o/p", "ssh.dev.azure.com/v3/o/p"),
        ("ssh.dev.azure.com/v3/o/p/r", "ssh.dev.azure.com/v3/o/p/r"),
        ("C:/repos/project", "c:/repos/project"),
    ] {
        assert_eq!(source_control_clients().repository_key_from_remote(remote), key, "{remote}");
    }
}

#[test]
fn azure_compara_grafias_em_dev_azure_com() {
    let c = source_control_clients();
    assert_eq!(c.canonical_repository_key("org.visualstudio.com/defaultcollection/project/_git/repo"), "dev.azure.com/org/project/_git/repo");
    assert_eq!(c.find_by_repository_key("dev.azure.com/o/r"), Some(Especie::AzureDevops));
    assert_eq!(c.canonical_repository_key("tfs.corp.example/c/p/_git/r"), "tfs.corp.example/c/p/_git/r");
    assert_eq!(c.find_by_repository_key("github.com/o/r"), None);
}

#[test]
fn porta_do_remoto_http_so_no_forgejo() {
    let c = source_control_clients();
    let id = Identidade {
        canonical_key: Some("forge.example/team/repo".into()),
        remote_url: Some("http://forge.example:3000/team/repo.git".into()),
        ..Default::default()
    };
    assert_eq!(c.change_request_host(&id, Some("forgejo")).as_deref(), Some("forge.example:3000"));
    assert_eq!(c.change_request_host(&id, Some("gitlab")).as_deref(), Some("forge.example"));
    assert_eq!(c.change_request_host(&id, None).as_deref(), Some("forge.example"));
    let sem_chave = Identidade { remote_url: Some("https://x.example/a/b".into()), ..Default::default() };
    assert_eq!(c.change_request_host(&sem_chave, Some("github")).as_deref(), Some("github"));
}

#[test]
fn seletor_de_repositorio_pelo_caminho_exceto_azure() {
    let c = source_control_clients();
    let repo = Identidade { display_name: Some("group/subgroup/service".into()), owner: Some("group".into()), name: Some("service".into()), ..Default::default() };
    assert_eq!(c.repository_selector(Some(&repo)).as_deref(), Some("group/subgroup/service"));
    let gl = Identidade { provider: Some("gitlab".into()), ..repo.clone() };
    assert_eq!(c.repository_selector(Some(&gl)).as_deref(), Some("group/subgroup/service"));
    let az = Identidade { provider: Some("azure-devops".into()), ..repo.clone() };
    assert_eq!(c.repository_selector(Some(&az)).as_deref(), Some("service"));
    let o_r = Identidade { owner: Some("o".into()), name: Some("r".into()), ..Default::default() };
    assert_eq!(c.repository_selector(Some(&o_r)).as_deref(), Some("o/r"));
}

#[test]
fn issues_do_fork_ao_lado_do_upstream_so_no_mesmo_servidor() {
    for (remote, origin, ambos) in [
        ("https://github.com/acme/web.git", "https://github.com/me/web.git", true),
        ("git@github.com:acme/web.git", "https://github.com/me/web.git", true),
        ("https://github.com/acme/web.git", "https://gitlab.com/me/web.git", false),
        ("https://github.com/acme/web.git", "https://github.com:8443/me/web.git", false),
        ("git@github.com:acme/web.git", "https://github.com:8443/me/web.git", false),
        ("http://github.com/acme/web.git", "https://github.com/me/web.git", false),
    ] {
        let hostname = crate::contratos::url::parse_url(origin, None).unwrap().host;
        let id = Identidade {
            canonical_key: Some("github.com/acme/web".into()),
            remote_url: Some(remote.into()),
            provider: Some("github".into()),
            display_name: Some("acme/web".into()),
            origin: Some(OrigemRepositorio { canonical_key: format!("{hostname}/me/web"), remote_url: Some(origin.into()), display_name: None }),
            ..Default::default()
        };
        let scopes: Vec<String> = source_control_clients().issue_bindings(Some(&id)).into_iter().map(|b| b.scope).collect();
        let esperado: Vec<&str> = if ambos { vec!["acme/web", "me/web"] } else { vec!["acme/web"] };
        assert_eq!(scopes, esperado, "{remote} / {origin}");
    }
}

#[test]
fn dominio_publico_inclui_subdominios() {
    let c = source_control_clients();
    let k = |h: &str| c.find_by_public_domain(h).map(Especie::kind);
    assert_eq!(k("gist.github.com"), Some("github"));
    assert_eq!(k("GitLab.com"), Some("gitlab"));
    assert_eq!(k("codeberg.org"), Some("forgejo"));
    assert_eq!(k("git.cafe"), Some("gitcafe"));
    assert_eq!(k("notgithub.com"), None);
    assert_eq!(k("github.com.example"), None);
    assert_eq!(c.find_by_public_host("gist.github.com"), None);
}

#[test]
fn entrada_do_app_nomeia_o_repositorio_na_caixa_do_remoto() {
    for remote in ["https://github.com/octocat/Hello-World.git", "git@github.com:octocat/Hello-World.git"] {
        let (_, _, acesso) = app_sign_in_target_for_remote(remote).expect(remote);
        assert_eq!(acesso, AcessoApp { provider: "github".into(), host: "github.com".into(), repository: "octocat/Hello-World".into() });
    }
    assert!(app_sign_in_target_for_remote("https://ghe.acme.test/acme/web.git").is_none());
    assert!(app_sign_in_target_for_remote("https://gitlab.com/acme/web.git").is_none());
}

// Além do teste do T3: as partes do registro que as telas leem.
#[test]
fn registro_recusa_host_duplicado_e_get_cai_no_desconhecido() {
    let erro = Registro::novo(&[Especie::Github, Especie::Github], &[], &[]).unwrap_err();
    assert_eq!(erro, "Source control host 'github' is defined more than once.");
    let c = source_control_clients();
    assert_eq!(c.get(None), Especie::Github);
    assert_eq!(c.get(Some("nada")), Especie::Desconhecido);
    assert_eq!(c.get(Some("nada")).change_request().singular, "change request");
    assert_eq!(c.host_label_for_change_request_url("https://gitlab.com/a/b/-/merge_requests/1"), "GitLab");
    assert_eq!(c.host_label_for_change_request_url("https://example.test/x"), "the host");
    assert_eq!(capitalize_term("merge request"), "Merge request");
}

#[test]
fn comandos_e_rotas_por_host() {
    let gh = Especie::Github;
    assert_eq!(gh.checkout_command(&EntradaCheckout { number: 7, ..Default::default() }).as_deref(), Some("gh pr checkout 7"));
    assert_eq!(gh.change_request_head_ref(7).as_deref(), Some("refs/pull/7/head"));
    assert_eq!(Especie::Gitlab.change_request_head_ref(7).as_deref(), Some("refs/merge-requests/7/head"));
    assert_eq!(gh.change_request_checks_url("https://github.com/a/b/pull/1/"), "https://github.com/a/b/pull/1/checks");
    assert_eq!(gh.author_profile_url("dependabot[bot]", "https://github.com/a/b"), None);
    assert_eq!(gh.author_profile_url("octo cat", "https://github.com/a/b").as_deref(), Some("https://github.com/octo%20cat"));
    let fj = Especie::Forgejo.checkout_command(&EntradaCheckout { number: 3, repository_url: Some("https://c.org/o/it's".into()), ..Default::default() });
    assert_eq!(fj.as_deref(), Some("git fetch 'https://c.org/o/it'\\''s' refs/pull/3/head && git checkout -B pulls/3 FETCH_HEAD"));
    let bb = |branch: &str| Especie::Bitbucket.checkout_command(&EntradaCheckout { number: 5, head_branch: branch.into(), head_repository_name_with_owner: Some("ws/repo".into()), ..Default::default() });
    assert_eq!(bb("feat/x").as_deref(), Some("git clone --single-branch --branch feat/x https://bitbucket.org/ws/repo.git t3code-pr-5"));
    assert_eq!(bb("x;rm -rf"), None);
    assert!(Especie::Forgejo.review_summary_required("request-changes"));
    assert!(!Especie::Github.review_summary_required("request-changes"));
    assert_eq!(Especie::Github.change_request_actions_when_unreported(), &["close", "merge", "ready", "reopen"]);
    assert_eq!(Especie::Bitbucket.change_request_actions(), &["merge", "close"]);
}

#[test]
fn issues_commits_e_paginas_de_repositorio() {
    let c = source_control_clients();
    let (d, i) = c.parse_issue_url("https://gitlab.com/g/sub/p/-/work_items/12", None).unwrap();
    assert_eq!((d, i.scope.as_str(), i.key.as_str()), (Especie::Gitlab, "g/sub/p", "12"));
    let (d, i) = c.parse_issue_url("https://acme.visualstudio.com/Proj%20X/_workitems/edit/9", None).unwrap();
    assert_eq!((d, i.scope.as_str(), i.scope_alias.as_deref()), (Especie::AzureDevops, "proj x", Some("defaultcollection/proj x")));
    assert!(c.parse_issue_url("https://code.acme.test/a/b/issues/3", None).is_none());
    assert!(c.parse_issue_url("https://code.acme.test/a/b/issues/3", Some("github")).is_some());
    let sha = "0123456789abcdef0123456789abcdef01234567";
    let (d, cm) = c.parse_commit_url(&format!("https://github.com/A/B/pull/4/commits/{}", sha.to_uppercase()), None).unwrap();
    assert_eq!((d, cm.repository.as_str(), cm.sha.as_str()), (Especie::Github, "a/b", sha));
    assert!(c.parse_commit_url("https://github.com/a/b/commit/0a1b2c3", None).is_none());
    assert_eq!(
        Especie::Gitlab.commit_url(&EntradaUrl { host: "gitlab.com".into(), repository: "g/p".into(), sha: sha.into(), ..Default::default() }).as_deref(),
        Some(format!("https://gitlab.com/g/p/-/commit/{sha}").as_str())
    );
    assert_eq!(c.repository_url_from_page("https://github.com/o/r/tree/main/src").as_deref(), Some("https://github.com/o/r"));
    assert_eq!(c.repository_url_from_page("https://gitlab.com/g/s/p/-/blob/main/x").as_deref(), Some("https://gitlab.com/g/s/p"));
    assert_eq!(c.repository_url_from_page("https://example.test/o/r.git"), None);
}
