//! Onde um link de pedido de mudança (PR/MR) abre dentro do app: o projeto cujo próprio repositório tem o pedido,
//! ou, para telas que mostram qualquer repositório do host, um projeto emprestado do mesmo host. Um host parecido
//! (`github.com-evil.test`) não casa com nada, e o link continua sendo só um link. Também monta a URL do pedido e
//! do commit a partir da identidade do repositório do projeto.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/client-runtime/src/changeRequestLinks.ts`
//! e as definições de `packages/source-control-*` (`isChangeRequestInRepository`, `canReadChangeRequestOnHost`).

use crate::controle_codigo::{self, Provedor};

/// `RepositoryIdentity` no recorte que os links leem.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identidade {
    /// `host/caminho/do/repositorio`.
    pub canonical_key: String,
    /// `github`, `gitlab`, `bitbucket`, `azure-devops`, `forgejo` ou outro (desconhecido: não casa nada).
    pub provider: Option<String>,
    pub remote_url: String,
    pub web_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Projeto {
    pub id: String,
    pub ambiente: String,
    pub identidade: Option<Identidade>,
}

/// `ChangeRequestLink`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub host: String,
    pub authority: Option<String>,
    pub repositorio: String,
    pub numero: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alvo {
    pub projeto: Projeto,
    pub repositorio: String,
    pub numero: u64,
    pub host: String,
}

fn provedor(kind: &str) -> Option<Provedor> {
    match kind {
        "gitlab" => Some(Provedor::Gitlab),
        "bitbucket" => Some(Provedor::Bitbucket),
        "azure-devops" => Some(Provedor::AzureDevops),
        "forgejo" => Some(Provedor::Forgejo),
        _ => None,
    }
}

const CONHECIDOS: [&str; 5] = ["github", "gitlab", "bitbucket", "azure-devops", "forgejo"];

/// `parseChangeRequestUrl` de todos os clientes: GitHub (`/dono/repo/pull/N`) e os de `controle_codigo`.
pub fn ler_link(url: &str) -> Option<Link> {
    if let Some(l) = controle_codigo::link_pedido(url) {
        return Some(Link { host: l.host, authority: l.authority, repositorio: l.repositorio, numero: l.numero });
    }
    let resto = url.trim().strip_prefix("https://").or_else(|| url.trim().strip_prefix("http://"))?;
    let resto = resto.split(['?', '#']).next()?;
    let mut partes = resto.split('/');
    let authority = partes.next()?.to_ascii_lowercase();
    let (dono, repo, pull, numero) = (partes.next()?, partes.next()?, partes.next()?, partes.next()?);
    if pull != "pull" || dono.is_empty() || repo.is_empty() || authority.is_empty() {
        return None;
    }
    let numero: u64 = numero.parse().ok().filter(|n| *n > 0)?;
    let host = authority.split(':').next().unwrap_or(&authority).to_owned();
    Some(Link {
        authority: (host != authority).then_some(authority),
        host,
        repositorio: format!("{dono}/{}", repo.trim_end_matches(".git")),
        numero,
    })
}

/// O host (com porta, se houver) e o caminho do repositório da identidade, em minúsculas.
fn host_e_caminho(identidade: &Identidade) -> Option<(String, String)> {
    let chave = identidade.canonical_key.trim().to_ascii_lowercase();
    let (host, caminho) = chave.split_once('/')?;
    (!host.is_empty() && !caminho.is_empty()).then(|| (host.to_owned(), caminho.trim_end_matches('/').to_owned()))
}

fn mesmo_host(identidade: &Identidade, link: &Link) -> bool {
    let Some((host, _)) = host_e_caminho(identidade) else { return false };
    let do_link = link.authority.as_deref().unwrap_or(&link.host).to_ascii_lowercase();
    host == do_link || host == link.host.to_ascii_lowercase()
}

/// `isChangeRequestInRepository`: o pedido mora no repositório do projeto (grupo aninhado do GitLab incluso).
pub fn no_repositorio(identidade: &Identidade, link: &Link) -> bool {
    let Some(kind) = identidade.provider.as_deref().filter(|k| CONHECIDOS.contains(k)) else { return false };
    if !mesmo_host(identidade, link) {
        return false;
    }
    let Some((host, caminho)) = host_e_caminho(identidade) else { return false };
    let repo = link.repositorio.trim_matches('/').to_ascii_lowercase();
    if kind == "azure-devops" {
        let canon = |k: String| controle_codigo::caminho_canonico(&k);
        return canon(format!("{host}/{caminho}")) == canon(format!("{}/{repo}", link.host.to_ascii_lowercase()));
    }
    caminho == repo
}

/// `canReadChangeRequestOnHost`: o projeto lê pedidos de outro repositório do mesmo host (o Azure, não).
pub fn le_no_host(identidade: &Identidade, link: &Link) -> bool {
    match identidade.provider.as_deref() {
        Some("azure-devops") | None => false,
        Some(kind) if CONHECIDOS.contains(&kind) => mesmo_host(identidade, link),
        Some(_) => false,
    }
}

/// `findProjectForChangeRequest`.
pub fn projeto_do_pedido<'a>(projetos: &[&'a Projeto], link: &Link) -> Option<&'a Projeto> {
    projetos.iter().copied().find(|p| p.identidade.as_ref().is_some_and(|i| no_repositorio(i, link)))
}

/// `findProjectOnChangeRequestHost`: prefere o projeto do próprio repositório; senão empresta um do host.
pub fn projeto_no_host<'a>(projetos: &[&'a Projeto], link: &Link) -> Option<&'a Projeto> {
    projeto_do_pedido(projetos, link).or_else(|| projetos.iter().copied().find(|p| p.identidade.as_ref().is_some_and(|i| le_no_host(i, link))))
}

pub struct Pedido<'a> {
    pub url: &'a str,
    pub projetos: &'a [Projeto],
    pub config_carregada: &'a dyn Fn(&str) -> bool,
    /// O ambiente do próprio link; sem ele, qualquer ambiente que leia pedidos.
    pub ambiente: Option<&'a str>,
    /// O projeto de onde o link veio, tentado primeiro.
    pub projeto: Option<&'a str>,
    pub ambiente_principal: Option<&'a str>,
    pub emprestar_do_host: bool,
}

/// `resolveChangeRequestLinkTarget`: onde o link abre no app, ou `None` para o navegador.
pub fn resolver(p: Pedido) -> Option<Alvo> {
    let link = ler_link(p.url)?;
    let mut candidatos: Vec<&Projeto> = match p.ambiente {
        None => p.projetos.iter().filter(|x| (p.config_carregada)(&x.ambiente)).collect(),
        Some(amb) => p.projetos.iter().filter(|x| x.ambiente == amb).collect(),
    };
    // Estável: o projeto de origem primeiro, depois os do ambiente principal.
    candidatos.sort_by_key(|x| (p.projeto != Some(x.id.as_str()), p.ambiente_principal != Some(x.ambiente.as_str())));
    let projeto = projeto_do_pedido(&candidatos, &link).or_else(|| if p.emprestar_do_host { projeto_no_host(&candidatos, &link) } else { None })?;
    if !(p.config_carregada)(&projeto.ambiente) {
        return None;
    }
    Some(Alvo { projeto: projeto.clone(), repositorio: link.repositorio, numero: link.numero, host: link.authority.unwrap_or(link.host) })
}

/// O seletor de repositório que a API usa: o caminho abaixo do host (no Azure, só o nome depois de `_git`).
pub fn seletor(identidade: &Identidade) -> Option<String> {
    let (_, caminho) = host_e_caminho(identidade)?;
    let original = identidade.canonical_key.trim().split_once('/')?.1.trim_end_matches('/').to_owned();
    if identidade.provider.as_deref() == Some("azure-devops") {
        return caminho.rsplit_once("/_git/").map(|_| original.rsplit('/').next().unwrap_or_default().to_owned());
    }
    Some(original)
}

/// `resolvePullRequestPreviewTarget`: a prévia do PR só sob o projeto que tem o repositório dele.
pub fn alvo_da_previa(ambiente: Option<&str>, projetos: &[Projeto], prs_ligados: bool, url: &str) -> Option<(String, String, String, String, u64)> {
    let ambiente = ambiente.filter(|_| prs_ligados)?;
    let link = ler_link(url)?;
    let candidatos: Vec<&Projeto> = projetos.iter().filter(|x| x.ambiente == ambiente).collect();
    let projeto = projeto_do_pedido(&candidatos, &link)?;
    let repositorio = projeto.identidade.as_ref().and_then(seletor).unwrap_or_else(|| link.repositorio.clone());
    Some((ambiente.to_owned(), projeto.id.clone(), link.authority.unwrap_or(link.host), repositorio, link.numero))
}

/// `projectChangeRequestUrl`: a URL do pedido no host do projeto, antes do detalhe carregar.
pub fn url_do_pedido(identidade: Option<&Identidade>, repositorio: &str, numero: u64) -> Option<String> {
    let identidade = identidade?;
    let kind = identidade.provider.as_deref()?;
    let (host, caminho) = identidade.canonical_key.trim().split_once('/')?;
    if host.is_empty() {
        return None;
    }
    // O seletor da API pode ser mais curto que o caminho no navegador (o `web` de `org/project/_git/web`).
    let proprio = seletor(identidade).as_deref() == Some(repositorio);
    let repo = if proprio { caminho } else { repositorio };
    let web = if proprio { identidade.web_url.as_deref() } else { None };
    let remoto = Some(identidade.remote_url.trim()).filter(|r| !r.is_empty());
    match kind {
        "github" => Some(match web {
            Some(web) => format!("{}/pull/{numero}", web.trim_end_matches('/')),
            None => format!("https://{host}/{repo}/pull/{numero}"),
        }),
        outro => controle_codigo::url_pedido(provedor(outro)?, host, repo, numero, remoto, web),
    }
}

/// `projectCommitUrl`.
pub fn url_do_commit(identidade: Option<&Identidade>, sha: &str) -> Option<String> {
    let identidade = identidade?;
    let kind = identidade.provider.as_deref()?;
    let (host, caminho) = identidade.canonical_key.trim().split_once('/')?;
    if host.is_empty() {
        return None;
    }
    let remoto = Some(identidade.remote_url.trim()).filter(|r| !r.is_empty());
    match kind {
        "github" => Some(match identidade.web_url.as_deref() {
            Some(web) => format!("{}/commit/{sha}", web.trim_end_matches('/')),
            None => format!("https://{host}/{caminho}/commit/{sha}"),
        }),
        outro => controle_codigo::url_commit(provedor(outro)?, host, caminho, sha, remoto, identidade.web_url.as_deref()),
    }
}
