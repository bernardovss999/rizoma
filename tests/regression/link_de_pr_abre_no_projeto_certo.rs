// Porte de changeRequestLinks.test.ts do T3: link de PR abre no projeto do próprio repositório, empresta projeto do host só quando a tela pede, e host parecido não casa.
use crate::contratos::links_pedido::*;

fn id(key: &str, provider: &str) -> Identidade {
    Identidade { canonical_key: key.into(), provider: Some(provider.into()), remote_url: format!("https://{key}"), web_url: None }
}

fn proj(id_: &str, amb: &str, key: &str) -> Projeto {
    let provider = if key.starts_with("git.cafe") { "gitcafe" } else { "github" };
    Projeto { id: id_.into(), ambiente: amb.into(), identidade: Some(id(key, provider)) }
}

fn link(host: &str, repo: &str, n: u64) -> Link {
    Link { host: host.into(), authority: None, repositorio: repo.into(), numero: n }
}

#[test]
fn grupo_aninhado_do_gitlab_casa_pelo_caminho_inteiro() {
    let p = Projeto { id: "p1".into(), ambiente: "local".into(), identidade: Some(id("gitlab.com/t3tools/platform/t3code", "gitlab")) };
    assert_eq!(projeto_do_pedido(&[&p], &link("gitlab.com", "t3tools/platform/t3code", 42)), Some(&p));
}

#[test]
fn host_parecido_nao_casa_nada() {
    let p = Projeto { id: "p1".into(), ambiente: "local".into(), identidade: Some(id("github.com/pingdotgg/t3code", "github")) };
    assert_eq!(projeto_do_pedido(&[&p], &link("github.com-evil.test", "pingdotgg/t3code", 1)), None);
    assert_eq!(projeto_no_host(&[&p], &link("github.com-evil.test", "pingdotgg/t3code", 1)), None);
}

#[test]
fn prefere_o_repositorio_e_empresta_do_host_quando_ninguem_tem() {
    let frontend = proj("frontend", "local", "github.com/acme/frontend");
    let backend = proj("backend", "local", "github.com/acme/backend");
    assert_eq!(projeto_no_host(&[&frontend, &backend], &link("github.com", "acme/backend", 7)), Some(&backend));
    assert_eq!(projeto_no_host(&[&frontend], &link("github.com", "acme/backend", 7)), Some(&frontend));
}

#[test]
fn resolver_o_alvo_do_link() {
    let mirrored = proj("mirrored", "local", "git.cafe/acme/app");
    let sibling = proj("sibling", "local", "github.com/acme/tools");
    let elsewhere = proj("elsewhere", "remote", "github.com/acme/app");
    let projetos = vec![mirrored, sibling.clone(), elsewhere.clone()];
    let tudo = |_: &str| true;
    let url = "https://github.com/acme/app/pull/7";
    fn pedido<'a>(url: &'a str, projetos: &'a [Projeto], ambiente: Option<&'a str>, projeto: Option<&'a str>, principal: Option<&'a str>, emprestar: bool, carregada: &'a dyn Fn(&str) -> bool) -> Pedido<'a> {
        Pedido { url, projetos, config_carregada: carregada, ambiente, projeto, ambiente_principal: principal, emprestar_do_host: emprestar }
    }
    // Espelho: abre no próprio ambiente sob um projeto do host do link.
    assert_eq!(
        resolver(pedido(url, &projetos, Some("local"), Some("mirrored"), None, true, &tudo)),
        Some(Alvo { projeto: sibling, host: "github.com".into(), repositorio: "acme/app".into(), numero: 7 })
    );
    // Só empresta para telas que mostram qualquer repositório do host.
    assert_eq!(resolver(pedido(url, &projetos, Some("local"), None, None, false, &tudo)), None);
    // Sem ambiente do link: acha o repositório em qualquer ambiente que leia pedidos.
    assert_eq!(resolver(pedido(url, &projetos, None, None, Some("local"), false, &tudo)).map(|a| a.projeto), Some(elsewhere));
    assert_eq!(resolver(pedido(url, &projetos, None, None, None, false, &|a: &str| a != "remote")), None);
}

#[test]
fn previa_do_pr_so_sob_o_projeto_do_repositorio() {
    let p = Projeto { id: "project-1".into(), ambiente: "env-1".into(), identidade: Some(Identidade { remote_url: "git@github.com:acme/web".into(), ..id("github.com/acme/web", "github") }) };
    let projetos = [p];
    assert_eq!(
        alvo_da_previa(Some("env-1"), &projetos, true, "https://github.com/acme/web/pull/7"),
        Some(("env-1".into(), "project-1".into(), "github.com".into(), "acme/web".into(), 7))
    );
    assert_eq!(alvo_da_previa(Some("env-1"), &projetos, true, "https://github.com/acme/other/pull/7"), None);
    assert_eq!(alvo_da_previa(Some("env-1"), &projetos, false, "https://github.com/acme/web/pull/7"), None);
}

#[test]
fn url_do_pedido_no_host_do_projeto() {
    let gh = Identidade { remote_url: "git@github.com:acme/default".into(), ..id("github.com/acme/default", "github") };
    assert_eq!(url_do_pedido(Some(&gh), "acme/other", 42).as_deref(), Some("https://github.com/acme/other/pull/42"));
    let azure = Identidade { remote_url: "https://dev.azure.com/org/project/_git/web".into(), ..id("dev.azure.com/org/project/_git/web", "azure-devops") };
    assert_eq!(url_do_pedido(Some(&azure), "web", 42).as_deref(), Some("https://dev.azure.com/org/project/_git/web/pullrequest/42"));
    assert_eq!(url_do_pedido(None, "acme/repository", 1), None);
    assert_eq!(url_do_pedido(Some(&id("github.com/acme/default", "unknown")), "acme/repository", 1), None);
    assert_eq!(url_do_pedido(Some(&Identidade { provider: None, ..gh.clone() }), "acme/repository", 1), None);
    assert_eq!(url_do_commit(Some(&gh), "abc").as_deref(), Some("https://github.com/acme/default/commit/abc"));
}
