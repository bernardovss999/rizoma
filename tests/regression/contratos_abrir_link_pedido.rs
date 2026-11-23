// Clique em link de PR ou de commit: painel ao lado da conversa, página de Pull requests, diff do commit do workspace ou navegador (lógica de openPullRequestLink do T3).
use crate::contratos::abrir_link_pedido::*;
use crate::contratos::links_pedido::{Identidade as IdLink, Projeto};
use crate::contratos::registro_controle::Identidade;
use crate::contratos::web_logica::Mods;

fn projetos() -> Vec<Projeto> {
    vec![Projeto {
        id: "proj".into(),
        ambiente: "env".into(),
        identidade: Some(IdLink {
            canonical_key: "github.com/o/r".into(),
            provider: Some("github".into()),
            remote_url: "https://github.com/o/r.git".into(),
            web_url: Some("https://github.com/o/r".into()),
        }),
    }]
}

fn id_conversa() -> Identidade {
    Identidade {
        canonical_key: Some("github.com/o/r".into()),
        remote_url: Some("https://github.com/o/r.git".into()),
        web_url: Some("https://github.com/o/r".into()),
        provider: Some("github".into()),
        display_name: None,
        owner: Some("o".into()),
        name: Some("r".into()),
        origin: None,
    }
}

fn rc(env: &str, t: &str) -> RefConversa {
    RefConversa { environment_id: env.into(), thread_id: t.into() }
}

fn ctx<'a>(p: &'a [Projeto], carregada: &'a dyn Fn(&str) -> bool, thread: Option<RefConversa>) -> ContextoLinkPedido<'a> {
    ContextoLinkPedido {
        open_in_app: true,
        projeto_da_conversa: thread.as_ref().map(|t| ProjetoDaConversa { environment_id: t.environment_id.clone(), identidade: id_conversa(), cwd: "C:/repo".into() }),
        thread_ref: thread,
        panel_ref: None,
        target_environment_id: None,
        primary_environment_id: Some("env".into()),
        projetos: p,
        config_carregada: carregada,
    }
}

const PR: &str = "https://github.com/o/r/pull/5";
const COMMIT: &str = "https://github.com/o/r/commit/0123456789abcdef0123456789abcdef01234567";

fn clique() -> CliqueLink {
    CliqueLink::default()
}

#[test]
fn ctrl_meta_botao_do_meio_e_ajuste_desligado_vao_para_o_navegador() {
    let p = projetos();
    let sim = |_: &str| true;
    let c = ctx(&p, &sim, Some(rc("env", "t1")));
    for m in [Mods { ctrl: true, ..Default::default() }, Mods { meta: true, ..Default::default() }] {
        assert_eq!(decidir_link_pedido(CliqueLink { mods: m, button: 0 }, PR, &c), DecisaoLinkPedido::Navegador);
    }
    assert_eq!(decidir_link_pedido(CliqueLink { mods: Mods::default(), button: 1 }, PR, &c), DecisaoLinkPedido::Navegador);
    let desligado = ContextoLinkPedido { open_in_app: false, ..ctx(&p, &sim, Some(rc("env", "t1"))) };
    assert_eq!(decidir_link_pedido(clique(), PR, &desligado), DecisaoLinkPedido::Navegador);
}

#[test]
fn pr_do_projeto_abre_no_painel_da_conversa() {
    let p = projetos();
    let sim = |_: &str| true;
    let d = decidir_link_pedido(clique(), PR, &ctx(&p, &sim, Some(rc("env", "t1"))));
    match d {
        DecisaoLinkPedido::Abrir(AberturaPedido::Painel { painel, environment_id, project_id, repository, number, reveal_url, busca_da_pagina, host, .. }) => {
            assert_eq!(painel, rc("env", "t1"));
            assert_eq!(environment_id, None, "mesmo ambiente do painel");
            assert_eq!((project_id.as_str(), repository.as_str(), number, host.as_str()), ("proj", "o/r", 5, "github.com"));
            assert_eq!(reveal_url, None);
            assert_eq!(busca_da_pagina, None);
        }
        outro => panic!("{outro:?}"),
    }
}

#[test]
fn sem_conversa_nem_painel_navega_para_a_pagina_com_a_ancora() {
    let p = projetos();
    let sim = |_: &str| true;
    let url = "https://github.com/o/r/pull/5/commits";
    let d = decidir_link_pedido(clique(), url, &ctx(&p, &sim, None));
    assert_eq!(
        d,
        DecisaoLinkPedido::Abrir(AberturaPedido::Pagina(BuscaPedidos {
            repository: "o/r".into(),
            number: 5,
            selected_host: "github.com".into(),
            selected_project_id: "proj".into(),
            selected_environment_id: "env".into(),
            selected_url: Some(url.into()),
        }))
    );
}

#[test]
fn painel_avulso_tambem_troca_a_busca_da_pagina_e_marca_o_ambiente() {
    let p = projetos();
    let sim = |_: &str| true;
    let c = ContextoLinkPedido { panel_ref: Some(rc("sintetico", "pr")), ..ctx(&p, &sim, None) };
    match decidir_link_pedido(clique(), PR, &c) {
        DecisaoLinkPedido::Abrir(AberturaPedido::Painel { environment_id, busca_da_pagina, .. }) => {
            assert_eq!(environment_id.as_deref(), Some("env"));
            assert!(busca_da_pagina.is_some());
        }
        outro => panic!("{outro:?}"),
    }
}

#[test]
fn pr_de_outro_repositorio_ou_ambiente_sem_configuracao_fica_no_navegador() {
    let p = projetos();
    let sim = |_: &str| true;
    assert_eq!(decidir_link_pedido(clique(), "https://github.com/x/y/pull/1", &ctx(&p, &sim, None)), DecisaoLinkPedido::Navegador);
    let nao = |_: &str| false;
    assert_eq!(decidir_link_pedido(clique(), PR, &ctx(&p, &nao, Some(rc("env", "t1")))), DecisaoLinkPedido::Navegador);
}

#[test]
fn commit_do_repositorio_da_conversa_pede_a_previa_e_shift_alt_deixam_o_navegador() {
    let p = projetos();
    let sim = |_: &str| true;
    let c = ctx(&p, &sim, Some(rc("env", "t1")));
    assert_eq!(
        decidir_link_pedido(clique(), COMMIT, &c),
        DecisaoLinkPedido::PreviaCommit { conversa: rc("env", "t1"), cwd: "C:/repo".into(), commit_sha: "0123456789abcdef0123456789abcdef01234567".into() }
    );
    for m in [Mods { shift: true, ..Default::default() }, Mods { alt: true, ..Default::default() }] {
        assert_eq!(decidir_link_pedido(CliqueLink { mods: m, button: 0 }, COMMIT, &c), DecisaoLinkPedido::Navegador);
    }
    // Shift num link de PR não é link de commit: abre no app.
    assert!(matches!(decidir_link_pedido(CliqueLink { mods: Mods { shift: true, ..Default::default() }, button: 0 }, PR, &c), DecisaoLinkPedido::Abrir(_)));
    // Commit de outro repositório: não é do workspace.
    let outro = "https://github.com/x/y/commit/0123456789abcdef0123456789abcdef01234567";
    assert_eq!(decidir_link_pedido(clique(), outro, &c), DecisaoLinkPedido::Navegador);
}

#[test]
fn continuacao_da_previa_do_commit() {
    let p = projetos();
    let sim = |_: &str| true;
    let c = ctx(&p, &sim, Some(rc("env", "t1")));
    let sha = "abc";
    let fontes = vec!["abc".to_string()];
    assert_eq!(continuar_apos_previa_commit(COMMIT, sha, &c, true, Some(&fontes), false, false, false), ContinuacaoCommit::Ignorar);
    assert_eq!(continuar_apos_previa_commit(COMMIT, sha, &c, false, Some(&fontes), false, false, false), ContinuacaoCommit::AbrirDiffDoCommit("abc".into()));
    assert_eq!(continuar_apos_previa_commit(COMMIT, sha, &c, false, None, true, false, false), ContinuacaoCommit::AvisarQuemChamou);
    assert_eq!(
        continuar_apos_previa_commit(COMMIT, sha, &c, false, Some(&[]), false, false, false),
        ContinuacaoCommit::AvisoForaDoWorkspace { titulo: AVISO_COMMIT_FORA, acao: ACAO_ABRIR_LINK, url: COMMIT.into() }
    );
    assert_eq!(continuar_apos_previa_commit(COMMIT, sha, &c, false, None, false, true, false), ContinuacaoCommit::AbrirLink(COMMIT.into()));
    assert_eq!(continuar_apos_previa_commit(COMMIT, sha, &c, false, None, false, false, true), ContinuacaoCommit::AbrirLink(COMMIT.into()));
    assert!(matches!(continuar_apos_previa_commit(PR, sha, &c, false, None, false, false, false), ContinuacaoCommit::AbrirPedido(_)));
}

#[test]
fn clique_no_link_de_pr() {
    let p = projetos();
    let sim = |_: &str| true;
    let c = ctx(&p, &sim, Some(rc("env", "t1")));
    assert_eq!(clique_link_pr(CliqueLink { mods: Mods::default(), button: 2 }, true, PR, &c), CliquePr::Ignorar);
    let ctrl = CliqueLink { mods: Mods { ctrl: true, ..Default::default() }, button: 0 };
    assert_eq!(clique_link_pr(ctrl, true, PR, &c), CliquePr::Nativo);
    assert_eq!(clique_link_pr(ctrl, false, PR, &c), CliquePr::AbrirLink, "botão sem href abre por fora");
    assert!(matches!(clique_link_pr(clique(), true, PR, &c), CliquePr::App(DecisaoLinkPedido::Abrir(_))));
    assert_eq!(clique_link_pr(clique(), true, "https://example.org/x", &c), CliquePr::AbrirLink);
}
