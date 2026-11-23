//! Lado cliente do registro de controle de código: `sourceControlClients`, a entrada de link de
//! pedido de mudança (`pullRequestLinkInput`) e o alvo de um link de issue (`issueLinks`).
//!
//! Portions adapted from t3code (`packages/client-runtime/src/sourceControlClients.ts`,
//! `pullRequestLinkInput.ts` e `issueLinks.ts`), Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::issues::{parse_linear_url, LINEAR_HOST};
use crate::contratos::registro_controle::{
    canonicalize_gitcafe_pull_request_url, http_url, parse_git_remote_repository, registro_embutido, EntradaApp, EntradaUrl, Especie,
    Identidade, LinkIssue, Registro, Terminologia,
};
use std::sync::OnceLock;

/// `sourceControlClients`: o registro embutido, montado uma vez.
pub fn source_control_clients() -> &'static Registro {
    static REGISTRO: OnceLock<Registro> = OnceLock::new();
    REGISTRO.get_or_init(registro_embutido)
}

/// `capitalizeTerm`: o termo do host abrindo uma frase ("Merge request merged").
pub fn capitalize_term(term: &str) -> String {
    let mut c = term.chars();
    match c.next() {
        Some(p) => p.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// `SourceControlAppAccessInput`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcessoApp {
    pub provider: String,
    pub host: String,
    pub repository: String,
}

/// `appSignInTargetForRemote`: o repositório que o remoto nomeia, quando o host tem um app de
/// entrada registrado nele; a caixa do remoto vale quando nomeia o mesmo caminho.
pub fn app_sign_in_target_for_remote(remote_url: &str) -> Option<(Especie, EntradaApp, AcessoApp)> {
    let clients = source_control_clients();
    let (host, path) = parse_git_remote_repository(remote_url, false)?;
    let provider = clients.recognize_remote(remote_url)?;
    let definition = clients.find(&provider.kind)?;
    let app = definition.app_sign_in()?;
    if !app.hosts.contains(&host.as_str()) {
        return None;
    }
    let t = remote_url.trim();
    let sem_git = {
        let base = t.strip_suffix('/').unwrap_or(t);
        let tem_git = base.len() >= 4 && base.is_char_boundary(base.len() - 4) && base[base.len() - 4..].eq_ignore_ascii_case(".git");
        if tem_git { &base[..base.len() - 4] } else { t }
    };
    let partes: Vec<&str> = sem_git.split(['/', ':']).collect();
    let escrito = partes[partes.len().saturating_sub(2)..].join("/");
    let repository = if escrito.to_lowercase() == path { escrito } else { path };
    Some((definition, app, AcessoApp { provider: definition.kind().into(), host, repository }))
}

// ---------------------------------------------------------------------------------------------
// pullRequestLinkInput
// ---------------------------------------------------------------------------------------------

/// `parsePullRequestReference`: URL de pedido de um host conhecido, número (`#42`) ou o argumento
/// de um comando de checkout (`gh pr checkout 42`, `az repos pr checkout --id=42`).
pub fn parse_pull_request_reference(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let clients = source_control_clients();
    let normalizado = clients
        .definitions
        .iter()
        .find_map(|d| d.checkout_command_argument(trimmed))
        .unwrap_or_else(|| trimmed.to_string());
    if normalizado.is_empty() {
        return None;
    }
    if clients.definitions.iter().any(|d| d.is_change_request_reference(&normalizado)) {
        return Some(normalizado);
    }
    let numero = normalizado.strip_prefix('#').unwrap_or(&normalizado);
    (!numero.is_empty() && numero.bytes().all(|b| b.is_ascii_digit())).then(|| numero.to_string())
}

/// O repositório do projeto da conversa (`pullRequestLinkProject`).
#[derive(Clone, Debug)]
pub struct ProjetoLink {
    pub host: String,
    pub repository: String,
    pub terminology: Terminologia,
    pub definition: Especie,
    pub remote_url: Option<String>,
    pub web_url: Option<String>,
    /// Para testes e hosts sem rota: substitui a URL montada pela definição.
    pub url_fixa: Option<fn(u64) -> Option<String>>,
}

impl ProjetoLink {
    /// `webUrl(number)`.
    pub fn web_url_de(&self, number: u64) -> Option<String> {
        if let Some(f) = self.url_fixa {
            return f(number);
        }
        self.definition.change_request_url(&EntradaUrl {
            host: self.host.clone(),
            repository: self.repository.clone(),
            number,
            remote_url: self.remote_url.clone(),
            web_url: self.web_url.clone(),
            ..Default::default()
        })
    }
}

/// `pullRequestLinkProject`: o repositório da conversa, para um número virar um dos seus pedidos.
pub fn pull_request_link_project(identity: Option<&Identidade>) -> Option<ProjetoLink> {
    let identity = identity?;
    let repository = identity.display_name.clone().or_else(|| match (&identity.owner, &identity.name) {
        (Some(o), Some(n)) if !o.is_empty() && !n.is_empty() => Some(format!("{o}/{n}")),
        _ => None,
    })?;
    let clients = source_control_clients();
    let definition = clients.get(Some(identity.provider.as_deref().unwrap_or("unknown")));
    let host = clients.change_request_host(identity, Some(definition.kind())).unwrap_or_default();
    Some(ProjetoLink {
        host,
        repository,
        terminology: definition.change_request(),
        definition,
        remote_url: identity.remote_url.clone(),
        web_url: identity.web_url.clone(),
        url_fixa: None,
    })
}

/// O link resolvido (`ResolvedLink`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkResolvido {
    pub host: String,
    pub repository: String,
    pub number: u64,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResultadoLink {
    Link(LinkResolvido),
    Erro(String),
}

/// `resolveLinkPullRequestInput`: o que o campo "vincular pedido" faz com o texto colado.
/// `None` quando o texto não é referência nenhuma. As mensagens são as do T3 (inglês, `mFallback`).
pub fn resolve_link_pull_request_input(
    reference: &str,
    project: Option<&ProjetoLink>,
    has_project: &dyn Fn(&LinkResolvido) -> bool,
) -> Option<ResultadoLink> {
    let clients = source_control_clients();
    let aparado = reference.trim();
    let parsed = if clients.parse_change_request_url(aparado).is_some() {
        aparado.to_string()
    } else {
        parse_pull_request_reference(reference)?
    };
    if let Some(lido) = clients.parse_change_request_url(&parsed) {
        let url = lido.link;
        let candidato = LinkResolvido { host: url.host.clone(), repository: url.repository.clone(), number: url.number, url: parsed.clone() };
        if !has_project(&candidato) {
            return Some(ResultadoLink::Erro(format!("No project in this environment can read {}/{}.", url.host, url.repository)));
        }
        return Some(ResultadoLink::Link(LinkResolvido {
            host: url.host,
            repository: url.repository,
            number: url.number,
            url: canonicalize_gitcafe_pull_request_url(&parsed),
        }));
    }
    let number = numero_js(&parsed)?;
    let Some(project) = project else {
        return Some(ResultadoLink::Erro(
            "Paste the full pull request URL; this thread has no repository to resolve the number against.".into(),
        ));
    };
    let web = project.web_url_de(number);
    let lido = web.as_deref().and_then(|w| clients.parse_change_request_url(w));
    match (web, lido) {
        (Some(url), Some(l)) => Some(ResultadoLink::Link(LinkResolvido { host: l.link.host, repository: l.link.repository, number: l.link.number, url })),
        _ => Some(ResultadoLink::Erro(format!(
            "Paste a full URL; this project's host has no known {} URL.",
            project.terminology.singular
        ))),
    }
}

/// `Number(x)` com `Number.isSafeInteger(n) && n >= 1`, para uma referência já reduzida a dígitos.
fn numero_js(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let d = s.trim_start_matches('0');
    if d.len() > 16 {
        return None;
    }
    let n: u64 = if d.is_empty() { 0 } else { d.parse().ok()? };
    (n >= 1 && n <= 9_007_199_254_740_991).then_some(n)
}

// ---------------------------------------------------------------------------------------------
// issueLinks
// ---------------------------------------------------------------------------------------------

/// Um projeto do ambiente, como `issueLinks` o lê.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjetoIssue {
    pub id: String,
    pub repository_identity: Option<Identidade>,
}

/// `IssueRef`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefIssue {
    pub project_id: String,
    pub tracker: String,
    pub host: String,
    pub scope: String,
    pub key: String,
}

/// Uma conexão de rastreador avulso (`IssueTrackerConnection`, só o que a resolução lê).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConexaoRastreador {
    pub tracker: String,
    pub account: Option<String>,
    pub workspace: Option<String>,
}

/// `IssueTrackerConnectionList`: as conexões e o vínculo (rastreador, escopo) de cada projeto.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rastreadores {
    pub trackers: Vec<ConexaoRastreador>,
    pub bindings: Vec<(String, String, String)>,
}

impl Rastreadores {
    fn vinculo(&self, projeto: &str) -> Option<(&str, &str)> {
        self.bindings.iter().find(|(p, _, _)| p == projeto).map(|(_, t, s)| (t.as_str(), s.as_str()))
    }
}

fn vinculos_do_projeto(clients: &Registro, p: &ProjetoIssue) -> Vec<(String, String, String)> {
    clients
        .issue_bindings(p.repository_identity.as_ref())
        .into_iter()
        .map(|b| (b.tracker, b.host, b.scope.to_lowercase()))
        .collect()
}

fn autoridade_do_link(url: &str) -> Option<String> {
    crate::contratos::url::parse_url(url, None).map(|u| match u.porta {
        Some(p) => format!("{}:{p}", u.host).to_lowercase(),
        None => u.host.to_lowercase(),
    })
}

fn ler_link_issue(clients: &Registro, url: &str, autoridade: Option<&str>, projetos: &[ProjetoIssue]) -> Option<(Especie, LinkIssue)> {
    if let Some(p) = clients.parse_issue_url(url, None) {
        return Some(p);
    }
    let autoridade = autoridade?;
    let hostname = crate::contratos::url::parse_url(url, None)?.host.to_lowercase();
    for projeto in projetos {
        let vinculos = vinculos_do_projeto(clients, projeto);
        if !vinculos.iter().any(|(_, h, _)| *h == hostname || h == autoridade) {
            continue;
        }
        let provider = projeto.repository_identity.as_ref().and_then(|i| i.provider.as_deref());
        if let Some(k) = clients.parse_issue_url(url, provider) {
            return Some(k);
        }
    }
    None
}

/// `isStandaloneIssueLink`: um link de issue de rastreador avulso (Linear).
pub fn is_standalone_issue_link(url: &str) -> bool {
    parse_linear_url(url).is_some()
}

/// `mayContainStandaloneIssueLink`: pré-checagem barata antes de pedir os vínculos.
pub fn may_contain_standalone_issue_link(text: &str) -> bool {
    text.contains(&format!("{LINEAR_HOST}/"))
}

fn preferir<'a, T>(candidatos: &[(&'a ProjetoIssue, T)], preferido: Option<&str>) -> Option<usize> {
    candidatos.iter().position(|(p, _)| Some(p.id.as_str()) == preferido).or(if candidatos.is_empty() { None } else { Some(0) })
}

fn resolve_avulso<'a>(
    url: &str,
    projetos: &'a [ProjetoIssue],
    rastreadores: Option<&Rastreadores>,
    preferido: Option<&str>,
) -> Option<(&'a ProjetoIssue, RefIssue)> {
    let rastreadores = rastreadores?;
    let link = parse_linear_url(url)?;
    let tracker = "linear";
    let workspace = rastreadores.trackers.iter().find(|c| c.tracker == tracker && c.account.is_some())?.workspace.clone()?;
    if workspace.to_lowercase() != link.workspace.to_lowercase() {
        return None;
    }
    let no_rastreador: Vec<(&ProjetoIssue, String)> = projetos
        .iter()
        .filter_map(|p| match rastreadores.vinculo(&p.id) {
            Some((t, s)) if t == tracker => Some((p, s.to_string())),
            _ => None,
        })
        .collect();
    let escopo = link.scope.to_lowercase();
    let proprios: Vec<(&ProjetoIssue, String)> = no_rastreador.iter().filter(|(_, s)| s.to_lowercase() == escopo).cloned().collect();
    let proprio = preferir(&proprios, preferido).map(|i| proprios[i].clone());
    let emprestado = proprio.clone().or_else(|| preferir(&no_rastreador, preferido).map(|i| no_rastreador[i].clone()))?;
    Some((
        emprestado.0,
        RefIssue {
            project_id: emprestado.0.id.clone(),
            tracker: tracker.into(),
            host: link.host.clone(),
            scope: if proprio.is_none() { link.scope.clone() } else { emprestado.1.clone() },
            key: link.key.clone(),
        },
    ))
}

/// `resolveIssueLinkTarget`: a referência que um link de issue resolve e o projeto por onde é
/// lido — o vinculado àquele host e escopo, senão outro no mesmo rastreador e host emprestando a
/// credencial. Um host parecido não casa projeto nenhum e o link fica comum.
pub fn resolve_issue_link_target<'a>(
    url: &str,
    projetos: &'a [ProjetoIssue],
    preferido: Option<&str>,
    rastreadores: Option<&Rastreadores>,
) -> Option<(&'a ProjetoIssue, RefIssue)> {
    let clients = source_control_clients();
    let autoridade = autoridade_do_link(url);
    let Some((definition, link)) = ler_link_issue(clients, url, autoridade.as_deref(), projetos) else {
        return resolve_avulso(url, projetos, rastreadores, preferido);
    };
    let no_host: Vec<(&ProjetoIssue, (String, String, String))> = projetos
        .iter()
        .flat_map(|p| {
            vinculos_do_projeto(clients, p)
                .into_iter()
                .filter(|(t, h, _)| t == definition.kind() && (*h == link.host || Some(h.as_str()) == autoridade.as_deref()))
                .map(move |b| (p, b))
        })
        .collect();
    let na_autoridade: Vec<_> = no_host.iter().filter(|(_, (_, h, _))| Some(h.as_str()) == autoridade.as_deref()).cloned().collect();
    let vinculados = if na_autoridade.is_empty() { no_host } else { na_autoridade };
    let com_escopo = |escopo: Option<&str>| -> Vec<_> { vinculados.iter().filter(|(_, (_, _, s))| Some(s.as_str()) == escopo).cloned().collect() };
    let por_escopo = com_escopo(Some(&link.scope));
    let por_alias = com_escopo(link.scope_alias.as_deref());
    let proprio = preferir(&por_escopo, preferido).map(|i| por_escopo[i].clone()).or_else(|| preferir(&por_alias, preferido).map(|i| por_alias[i].clone()));
    let emprestado = proprio.clone().or_else(|| preferir(&vinculados, preferido).map(|i| vinculados[i].clone()))?;
    let (projeto, (tracker, host, escopo)) = emprestado;
    Some((
        projeto,
        RefIssue {
            project_id: projeto.id.clone(),
            tracker,
            host,
            scope: if proprio.is_none() { link.scope.clone() } else { escopo },
            key: link.key.clone(),
        },
    ))
}

/// Usado pelo teste de URL: o link HTTP aceito pelo registro.
pub fn eh_link_http(url: &str) -> bool {
    http_url(url).is_some()
}
