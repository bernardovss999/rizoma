//! O clique num link de pedido de mudança (PR/MR) ou de commit: abre no painel de PR ao lado da
//! conversa, na página de Pull requests, no diff do commit do workspace, ou deixa o navegador
//! cuidar. Cmd/Ctrl e o botão do meio sempre vão para o navegador; Shift e Alt mantêm o sentido do
//! navegador nos links de commit.
//!
//! Portions adapted from t3code (`apps/web/src/lib/openPullRequestLink.ts`), Copyright (c) 2026
//! T3 Tools Inc., MIT. A busca da prévia do diff do commit é assíncrona no T3; aqui ela vira um
//! pedido (`DecisaoLinkPedido::PreviaCommit`) e a continuação (`continuar_apos_previa_commit`).

use crate::contratos::ancora_pr::{parse_pull_request_anchor, PullRequestAnchor};
use crate::contratos::clientes_controle::source_control_clients;
use crate::contratos::links_pedido::{resolver, Pedido, Projeto};
use crate::contratos::registro_controle::{Identidade, LinkAlvo};
use crate::contratos::web_logica::Mods;

/// O clique: teclas e botão (0 principal, 1 do meio).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CliqueLink {
    pub mods: Mods,
    pub button: u8,
}

/// `shouldOpenPullRequestExternally`.
pub fn should_open_pull_request_externally(c: CliqueLink) -> bool {
    c.mods.meta || c.mods.ctrl || c.button == 1
}

/// Uma referência de conversa (ambiente e conversa).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefConversa {
    pub environment_id: String,
    pub thread_id: String,
}

/// O projeto da conversa, para reconhecer links de commit do próprio repositório.
#[derive(Clone, Debug)]
pub struct ProjetoDaConversa {
    pub environment_id: String,
    pub identidade: Identidade,
    /// `worktreePath ?? workspaceRoot`.
    pub cwd: String,
}

/// O que o app sabe na hora do clique.
pub struct ContextoLinkPedido<'a> {
    /// `pullRequestLinksOpenInApp`.
    pub open_in_app: bool,
    pub thread_ref: Option<RefConversa>,
    /// O painel onde abrir (`panelRef`); sem ele, o da conversa.
    pub panel_ref: Option<RefConversa>,
    pub target_environment_id: Option<String>,
    pub primary_environment_id: Option<String>,
    pub projetos: &'a [Projeto],
    pub config_carregada: &'a dyn Fn(&str) -> bool,
    pub projeto_da_conversa: Option<ProjetoDaConversa>,
}

/// A busca da página de Pull requests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuscaPedidos {
    pub repository: String,
    pub number: u64,
    pub selected_host: String,
    pub selected_project_id: String,
    pub selected_environment_id: String,
    /// `involvement` e `state` ficam `all` (ou os que já estavam, quando é a lista ao lado do painel).
    pub selected_url: Option<String>,
}

/// Abrir o pedido no app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AberturaPedido {
    /// `openPullRequest` no painel direito; `environment_id` só quando difere do painel.
    Painel {
        painel: RefConversa,
        environment_id: Option<String>,
        project_id: String,
        host: String,
        repository: String,
        url: String,
        reveal_url: Option<String>,
        number: u64,
        /// O painel avulso de PR (sem conversa) também troca a busca da página, sem empilhar histórico.
        busca_da_pagina: Option<BuscaPedidos>,
    },
    /// Navega para `/pull-requests` com a busca.
    Pagina(BuscaPedidos),
}

/// A decisão do clique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisaoLinkPedido {
    /// O link segue para o navegador (o `false` do T3).
    Navegador,
    /// Abre no app (e consome o clique).
    Abrir(AberturaPedido),
    /// Link de commit do repositório da conversa: pede a prévia do diff do commit; a resposta vai
    /// para `continuar_apos_previa_commit`.
    PreviaCommit { conversa: RefConversa, cwd: String, commit_sha: String },
}

fn abrir_pedido(url: &str, ctx: &ContextoLinkPedido) -> Option<AberturaPedido> {
    let thread = ctx.thread_ref.as_ref();
    let painel = ctx.panel_ref.clone().or_else(|| thread.cloned());
    let ambiente = thread.map(|t| t.environment_id.clone()).or_else(|| ctx.target_environment_id.clone());
    let alvo = resolver(Pedido {
        url,
        projetos: ctx.projetos,
        config_carregada: ctx.config_carregada,
        ambiente: ambiente.as_deref(),
        projeto: None,
        ambiente_principal: ctx.primary_environment_id.as_deref(),
        emprestar_do_host: painel.is_some(),
    })?;
    let reveal_url = parse_pull_request_anchor(Some(url)).map(|_| url.to_string());
    let busca = BuscaPedidos {
        repository: alvo.repositorio.clone(),
        number: alvo.numero,
        selected_host: alvo.host.clone(),
        selected_project_id: alvo.projeto.id.clone(),
        selected_environment_id: alvo.projeto.ambiente.clone(),
        selected_url: None,
    };
    Some(match painel {
        Some(p) => AberturaPedido::Painel {
            environment_id: (p.environment_id != alvo.projeto.ambiente).then(|| alvo.projeto.ambiente.clone()),
            project_id: alvo.projeto.id.clone(),
            host: alvo.host.clone(),
            repository: alvo.repositorio.clone(),
            url: url.to_string(),
            reveal_url,
            number: alvo.numero,
            busca_da_pagina: thread.is_none().then_some(busca),
            painel: p,
        },
        None => AberturaPedido::Pagina(BuscaPedidos { selected_url: reveal_url, ..busca }),
    })
}

/// `useOpenChangeRequestLink`: o que o clique faz.
pub fn decidir_link_pedido(clique: CliqueLink, url: &str, ctx: &ContextoLinkPedido) -> DecisaoLinkPedido {
    if !ctx.open_in_app || should_open_pull_request_externally(clique) {
        return DecisaoLinkPedido::Navegador;
    }
    let projeto = ctx.thread_ref.as_ref().and(ctx.projeto_da_conversa.as_ref());
    let provider = projeto.and_then(|p| p.identidade.provider.as_deref());
    let commit = source_control_clients().parse_commit_url(url, provider);
    // Shift e Alt mantêm o sentido do navegador (janela nova, baixar) nos links de commit.
    if commit.is_some() && (clique.mods.shift || clique.mods.alt) {
        return DecisaoLinkPedido::Navegador;
    }
    // Commit puro fica commit do workspace; um que nomeia arquivo ou linha abre o diff do PR.
    if let Some(a) = parse_pull_request_anchor(Some(url)) {
        if a != PullRequestAnchor::Code {
            if let Some(ab) = abrir_pedido(url, ctx) {
                return DecisaoLinkPedido::Abrir(ab);
            }
        }
    }
    if let (Some((especie, link)), Some(thread), Some(p)) = (commit, ctx.thread_ref.as_ref(), projeto) {
        if p.environment_id == thread.environment_id
            && p.identidade.provider.as_deref() == Some(especie.kind())
            && especie.is_change_request_in_repository(&p.identidade, &LinkAlvo::from(&link))
        {
            return DecisaoLinkPedido::PreviaCommit { conversa: thread.clone(), cwd: p.cwd.clone(), commit_sha: link.sha };
        }
    }
    match abrir_pedido(url, ctx) {
        Some(ab) => DecisaoLinkPedido::Abrir(ab),
        None => DecisaoLinkPedido::Navegador,
    }
}

/// O que fazer quando a prévia do commit volta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContinuacaoCommit {
    /// O usuário mexeu no painel ou na seleção do diff enquanto a prévia carregava.
    Ignorar,
    /// `selectCommit` + abrir o painel de diff.
    AbrirDiffDoCommit(String),
    AbrirPedido(AberturaPedido),
    /// `onCommitUnavailable` de quem chamou.
    AvisarQuemChamou,
    /// Aviso "Este commit não está no workspace da conversa" com a ação "Abrir link".
    AvisoForaDoWorkspace { titulo: &'static str, acao: &'static str, url: String },
    /// `openLink` comum.
    AbrirLink(String),
}

pub const AVISO_COMMIT_FORA: &str = "Este commit não está no workspace da conversa";
pub const ACAO_ABRIR_LINK: &str = "Abrir link";

/// A continuação depois da prévia: o commit está entre as fontes → diff do commit; senão o pedido;
/// senão quem chamou; senão (sem app desktop e fora do navegador interno) o aviso; senão o link.
#[allow(clippy::too_many_arguments)]
pub fn continuar_apos_previa_commit(
    url: &str,
    sha: &str,
    ctx: &ContextoLinkPedido,
    escolha_mudou: bool,
    fontes_commit: Option<&[String]>,
    tem_aviso_de_quem_chamou: bool,
    app_desktop: bool,
    links_abrem_no_app: bool,
) -> ContinuacaoCommit {
    if escolha_mudou {
        return ContinuacaoCommit::Ignorar;
    }
    if fontes_commit.is_some_and(|f| f.iter().any(|s| s == sha)) {
        return ContinuacaoCommit::AbrirDiffDoCommit(sha.into());
    }
    if let Some(ab) = abrir_pedido(url, ctx) {
        return ContinuacaoCommit::AbrirPedido(ab);
    }
    if tem_aviso_de_quem_chamou {
        return ContinuacaoCommit::AvisarQuemChamou;
    }
    if !app_desktop && !links_abrem_no_app {
        return ContinuacaoCommit::AvisoForaDoWorkspace { titulo: AVISO_COMMIT_FORA, acao: ACAO_ABRIR_LINK, url: url.into() };
    }
    ContinuacaoCommit::AbrirLink(url.into())
}

/// `useOpenPrLink`: o botão direito e outros não fazem nada; com Cmd/Ctrl/meio num link nativo o
/// navegador cuida; senão tenta abrir no app e, se não der, abre o link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliquePr {
    Ignorar,
    Nativo,
    App(DecisaoLinkPedido),
    AbrirLink,
}

pub fn clique_link_pr(clique: CliqueLink, eh_ancora: bool, url: &str, ctx: &ContextoLinkPedido) -> CliquePr {
    if clique.button > 1 {
        return CliquePr::Ignorar;
    }
    let navegador = should_open_pull_request_externally(clique);
    if navegador && eh_ancora {
        return CliquePr::Nativo;
    }
    if !navegador {
        let d = decidir_link_pedido(clique, url, ctx);
        if d != DecisaoLinkPedido::Navegador {
            return CliquePr::App(d);
        }
    }
    CliquePr::AbrirLink
}

/// Mensagem do erro ao abrir o link de pull request.
pub const ERRO_ABRIR_LINK_PR: &str = "Não foi possível abrir o link do pull request";
