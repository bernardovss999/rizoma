//! Registro dos hosts de controle de código do T3: o que cliente e servidor sabem de cada forja.
//!
//! Portions adapted from t3code (`packages/source-control-core/src/shared/definition.ts`,
//! `packages/source-control-definitions/src/registry.ts` e `packages/source-control-*/src/shared/definition.ts`),
//! Copyright (c) 2026 T3 Tools Inc., MIT.
//!
//! As sete definições embutidas (GitHub, Cursor Origin, GitLab, GitCafe, Forgejo, Bitbucket e
//! Azure DevOps) e o host desconhecido, com as mesmas rotas de URL, a mesma ordem de reivindicação
//! de links e a mesma ordem de reconhecimento de remotos. As regex do T3 viraram casadores manuais
//! (o projeto não tem crate de regex). Ficam de fora os ícones SVG, os esquemas de configuração do
//! servidor, os autolinks de referência e as URLs de mídia (precisam do servidor que busca a mídia).

use crate::contratos::ssh_remoto::userless_scp_remote_host;
use crate::contratos::url::{parse_url, Url};
use crate::controle_codigo::caminho_canonico;

pub use crate::controle_codigo::caminho_canonico as canonical_repository_path;

// ---------------------------------------------------------------------------------------------
// Tipos
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Especie {
    Github,
    CursorOrigin,
    Gitlab,
    Gitcafe,
    Forgejo,
    Bitbucket,
    AzureDevops,
    /// `UNKNOWN_SOURCE_CONTROL_CLIENT`.
    Desconhecido,
}

/// Um pedido de mudança como a URL o nomeia (`ParsedChangeRequestUrl`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkPedido {
    pub host: String,
    pub repository: String,
    pub number: u64,
    pub authority: Option<String>,
    /// URL do repositório no navegador, sem busca nem fragmento.
    pub repository_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkCommit {
    pub host: String,
    pub repository: String,
    pub sha: String,
    pub authority: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkIssue {
    pub host: String,
    pub scope: String,
    pub scope_alias: Option<String>,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terminologia {
    pub short_label: &'static str,
    pub short_label_with_article: &'static str,
    pub singular: &'static str,
    pub plural: &'static str,
}

/// `SourceControlProviderInfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfoProvedor {
    pub kind: String,
    pub name: String,
    pub base_url: String,
}

/// `GitRemoteHost`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRemoto {
    pub remote_url: String,
    pub host: String,
    pub hostname: String,
}

/// `SourceControlAppSignIn`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntradaApp {
    pub app_name: &'static str,
    pub hosts: &'static [&'static str],
    pub install_url: &'static str,
    pub revoke_url: &'static str,
}

/// `SourceControlHostCredentials` (sem `appSignIn`, que fica em [`Especie::entrada_app`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credenciais {
    pub cli_name: &'static str,
    pub cli_label: &'static str,
    pub login_command: &'static str,
    pub token_env_var: &'static str,
    pub token_access: &'static str,
}

/// `ChangeRequestUrlInput` / `CommitUrlInput`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntradaUrl {
    pub host: String,
    pub repository: String,
    pub number: u64,
    pub sha: String,
    pub remote_url: Option<String>,
    pub web_url: Option<String>,
}

/// `ChangeRequestCheckoutInput`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntradaCheckout {
    pub number: u64,
    pub head_branch: String,
    pub head_repository_name_with_owner: Option<String>,
    pub repository_url: Option<String>,
}

/// O `origin` de uma identidade de repositório.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrigemRepositorio {
    pub canonical_key: String,
    pub remote_url: Option<String>,
    pub display_name: Option<String>,
}

/// `RepositoryIdentity` com os campos que o registro lê (todos opcionais, como nos `Pick` do T3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identidade {
    pub canonical_key: Option<String>,
    /// `locator.remoteUrl`.
    pub remote_url: Option<String>,
    pub web_url: Option<String>,
    pub provider: Option<String>,
    pub display_name: Option<String>,
    pub owner: Option<String>,
    pub name: Option<String>,
    pub origin: Option<OrigemRepositorio>,
}

/// `IssueBinding`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VinculoIssue {
    pub tracker: String,
    pub host: String,
    pub scope: String,
}

/// Um link de pedido ou de commit, para as perguntas de pertença ao projeto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkAlvo {
    pub host: String,
    pub repository: String,
    pub authority: Option<String>,
}

impl From<&LinkPedido> for LinkAlvo {
    fn from(l: &LinkPedido) -> Self {
        Self { host: l.host.clone(), repository: l.repository.clone(), authority: l.authority.clone() }
    }
}

impl From<&LinkCommit> for LinkAlvo {
    fn from(l: &LinkCommit) -> Self {
        Self { host: l.host.clone(), repository: l.repository.clone(), authority: l.authority.clone() }
    }
}

const PR: Terminologia = Terminologia {
    short_label: "PR",
    short_label_with_article: "a PR",
    singular: "pull request",
    plural: "pull requests",
};

pub const CURSOR_ORIGIN_GIT_HOST: &str = "origin.cursor.com";
pub const CURSOR_ORIGIN_WEB_BASE_URL: &str = "https://cursor.com/codebase";

pub const GITHUB_APP_SIGN_IN: EntradaApp = EntradaApp {
    app_name: "T3 Code for GitHub",
    hosts: &["github.com"],
    install_url: "https://github.com/apps/t3-code-for-github/installations/new",
    revoke_url: "https://github.com/settings/apps/authorizations",
};

// ---------------------------------------------------------------------------------------------
// Ajudantes de URL (o `URL` do JS sobre `contratos::url`)
// ---------------------------------------------------------------------------------------------

fn host_porta(u: &Url) -> String {
    match u.porta {
        Some(p) => format!("{}:{p}", u.host),
        None => u.host.clone(),
    }
}

fn origem(u: &Url) -> String {
    format!("{}://{}", u.protocolo, host_porta(u))
}

fn eh_http(u: &Url) -> bool {
    u.protocolo == "http" || u.protocolo == "https"
}

/// `httpUrl`: a URL quando é http(s).
pub fn http_url(valor: &str) -> Option<Url> {
    parse_url(valor, None).filter(eh_http)
}

/// `Number(x)` + `Number.isSafeInteger(n) && n > 0` sobre uma sequência de dígitos.
fn numero_seguro(digitos: &str) -> Option<u64> {
    if digitos.is_empty() || !digitos.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let d = digitos.trim_start_matches('0');
    if d.len() > 16 {
        return None;
    }
    let n: u64 = if d.is_empty() { 0 } else { d.parse().ok()? };
    (n > 0 && n <= 9_007_199_254_740_991).then_some(n)
}

fn digitos(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn sha_completo(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && hex(s)
}

/// `decodeURIComponent`, `None` quando lançaria.
pub fn decode_uri_component(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = b.get(i + 1).and_then(|c| (*c as char).to_digit(16))?;
            let l = b.get(i + 2).and_then(|c| (*c as char).to_digit(16))?;
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn decodifica_segmento(s: &str) -> String {
    decode_uri_component(s).unwrap_or_else(|| s.to_string())
}

/// `encodeURIComponent`.
pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Uma rota `^/(repositório)/marca.../(valor)` das definições, casada por segmentos.
struct Rota {
    /// Os segmentos do repositório (já sabidamente não vazios) servem?
    repo: fn(&[&str]) -> bool,
    marca: &'static [&'static str],
    valor: fn(&str) -> bool,
    /// `(?:\/|$)` depois do valor; `false` é `\/?$`.
    fim_livre: bool,
    /// Quantificador guloso (o repositório mais longo) ou preguiçoso.
    guloso: bool,
    /// Bandeira `i`.
    ci: bool,
}

fn casa(caminho: &str, r: &Rota) -> Option<(String, String)> {
    let p = caminho.strip_prefix('/')?;
    let partes: Vec<&str> = p.split('/').collect();
    let m = r.marca.len();
    let mut tamanhos: Vec<usize> = (1..partes.len()).collect();
    if r.guloso {
        tamanhos.reverse();
    }
    for i in tamanhos {
        if i + m >= partes.len() {
            continue;
        }
        let repo = &partes[..i];
        if repo.iter().any(|s| s.is_empty()) || !(r.repo)(repo) {
            continue;
        }
        let marca_ok = r.marca.iter().enumerate().all(|(k, mk)| {
            if r.ci { partes[i + k].eq_ignore_ascii_case(mk) } else { partes[i + k] == *mk }
        });
        if !marca_ok {
            continue;
        }
        let v = partes[i + m];
        if !(r.valor)(v) {
            continue;
        }
        let resto = &partes[i + m + 1..];
        if !r.fim_livre && !(resto.is_empty() || resto == [""]) {
            continue;
        }
        return Some((repo.join("/"), v.to_string()));
    }
    None
}

fn dois(repo: &[&str]) -> bool {
    repo.len() == 2
}

fn um(repo: &[&str]) -> bool {
    repo.len() == 1
}

fn dois_ou_mais(repo: &[&str]) -> bool {
    repo.len() >= 2
}

fn azure_repo(repo: &[&str]) -> bool {
    repo.len() >= 2 && repo[repo.len() - 2] == "_git"
}

fn azure_repo_ci(repo: &[&str]) -> bool {
    repo.len() >= 2 && repo[repo.len() - 2].eq_ignore_ascii_case("_git")
}

fn github_repo(repo: &[&str]) -> bool {
    repo.len() == 2 && repo.iter().all(|s| *s != "." && *s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-'))
}

macro_rules! rota {
    ($repo:expr, [$($m:expr),*], $valor:expr, $livre:expr, $guloso:expr, $ci:expr) => {
        Rota { repo: $repo, marca: &[$($m),*], valor: $valor, fim_livre: $livre, guloso: $guloso, ci: $ci }
    };
}

/// `parseChangeRequestPath`.
fn ler_pedido(url: &Url, rota: &Rota) -> Option<LinkPedido> {
    if !eh_http(url) {
        return None;
    }
    let (repo, n) = casa(&url.caminho, rota)?;
    let number = numero_seguro(&n)?;
    Some(LinkPedido {
        host: url.host.to_lowercase(),
        repository: caminho_canonico(&repo),
        number,
        authority: None,
        repository_url: format!("{}/{}", origem(url), repo),
    })
}

/// `parseIssuePath`.
fn ler_issue(url: &Url, rota: &Rota) -> Option<LinkIssue> {
    if !eh_http(url) {
        return None;
    }
    let (scope, n) = casa(&url.caminho, rota)?;
    let number = numero_seguro(&n)?;
    Some(LinkIssue { host: url.host.to_lowercase(), scope: scope.to_lowercase(), scope_alias: None, key: number.to_string() })
}

/// `parseCommitPath`.
fn ler_commit(url: &Url, rota: &Rota) -> Option<LinkCommit> {
    if !eh_http(url) {
        return None;
    }
    let (repo, sha) = casa(&url.caminho, rota)?;
    if !sha_completo(&sha) {
        return None;
    }
    Some(LinkCommit {
        host: url.host.to_lowercase(),
        repository: caminho_canonico(&repo),
        sha: sha.to_lowercase(),
        authority: url.porta.map(|_| host_porta(url).to_lowercase()),
    })
}

/// `repositoryUrlFromPagePath`, com o casamento preguiçoso das rotas de página.
fn url_da_pagina(url: &Url, exato_dois: bool, depois: fn(&[&str]) -> bool) -> Option<String> {
    let p = url.caminho.strip_prefix('/')?;
    let partes: Vec<&str> = p.split('/').collect();
    for i in 2..partes.len() {
        if exato_dois && i != 2 {
            break;
        }
        if partes[..i].iter().any(|s| s.is_empty()) {
            break;
        }
        if depois(&partes[i..]) {
            let mut u = url.clone();
            u.caminho = format!("/{}", partes[..i].join("/"));
            u.busca.clear();
            u.fragmento.clear();
            return Some(u.href());
        }
    }
    None
}

/// `changeRequestUrlBelow`.
pub fn change_request_url_below(web_url: &str, rota: &str) -> String {
    format!("{}/{}", web_url.trim_end_matches('/'), rota)
}

/// `remoteWebOrigin`: um remoto HTTP no `host` nomeia a origem web, com porta; o SSH não.
pub fn remote_web_origin(host: &str, remote_url: Option<&str>) -> String {
    if let Some(remote) = remote_url.and_then(|r| parse_url(r, None)) {
        let h = host.to_lowercase();
        if eh_http(&remote) && (remote.host.to_lowercase() == h || host_porta(&remote).to_lowercase() == h) {
            return origem(&remote);
        }
    }
    format!("https://{host}")
}

/// `buildCommitUrl`.
fn monta_url_commit(e: &EntradaUrl, rota: &str) -> Option<String> {
    if e.repository.is_empty() || !sha_completo(&e.sha) {
        return None;
    }
    let base = match e.web_url.as_deref().filter(|w| !w.is_empty()) {
        Some(w) => w.to_string(),
        None => format!("{}/{}", remote_web_origin(&e.host, e.remote_url.as_deref()), e.repository),
    };
    let mut url = parse_url(&base, None).filter(eh_http)?;
    url.caminho = change_request_url_below(&url.caminho, &format!("{rota}/{}", e.sha.to_lowercase()));
    url.busca.clear();
    url.fragmento.clear();
    Some(url.href())
}

/// `projectChangeRequestHost`: o host da chave do repositório, ou `kind` sem chave.
pub fn project_change_request_host(canonical_key: Option<&str>, kind: Option<&str>) -> Option<String> {
    let host = canonical_key.and_then(|k| k.split('/').next()).map(str::trim).unwrap_or("");
    if host.is_empty() { kind.map(str::to_string) } else { Some(host.to_lowercase()) }
}

/// `isChangeRequestAuthorityOfProject`.
pub fn is_change_request_authority_of_project(identity: &Identidade, link: &LinkAlvo) -> bool {
    let Some(authority) = &link.authority else { return true };
    if let Some(remote) = identity.remote_url.as_deref().and_then(|r| parse_url(r, None)) {
        if eh_http(&remote) {
            return host_porta(&remote).to_lowercase() == *authority;
        }
    }
    true
}

/// `isChangeRequestOnProjectHost`.
pub fn is_change_request_on_project_host(project_host: &str, identity: &Identidade, link: &LinkAlvo) -> bool {
    if !is_change_request_authority_of_project(identity, link) {
        return false;
    }
    project_host == link.host.to_lowercase() || Some(project_host) == link.authority.as_deref()
}

fn project_repository_path(identity: &Identidade) -> Option<String> {
    identity.display_name.clone().or_else(|| match (&identity.owner, &identity.name) {
        (Some(o), Some(n)) if !o.is_empty() && !n.is_empty() => Some(format!("{o}/{n}")),
        _ => None,
    })
}

/// `isChangeRequestInProjectRepository`.
pub fn is_change_request_in_project_repository(project_host: &str, identity: &Identidade, link: &LinkAlvo) -> bool {
    match project_repository_path(identity) {
        Some(repo) => caminho_canonico(&repo) == caminho_canonico(&link.repository) && is_change_request_on_project_host(project_host, identity, link),
        None => false,
    }
}

/// `parseGitRemoteHost`: `None` quando o remoto não nomeia host (caminho local).
pub fn parse_git_remote_host(remote_url: &str) -> Option<HostRemoto> {
    let trimmed = remote_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let host = match scp_com_usuario(trimmed).or_else(|| userless_scp_remote_host(trimmed)) {
        Some(h) => h.to_lowercase(),
        None => {
            let url = parse_url(trimmed, None)?;
            if url.protocolo == "ssh" { url.host.to_lowercase() } else { host_porta(&url).to_lowercase() }
        }
    };
    if host.is_empty() {
        return None;
    }
    let hostname = match parse_url(&format!("https://{host}"), None) {
        Some(u) => u.host.to_lowercase(),
        None => tira_porta(&host),
    };
    Some(HostRemoto { remote_url: trimmed.to_string(), host, hostname })
}

fn tira_porta(host: &str) -> String {
    match host.rsplit_once(':') {
        Some((h, p)) if digitos(p) => h.to_lowercase(),
        _ => host.to_lowercase(),
    }
}

/// `^[a-zA-Z0-9._-]+@([^:/]+):`.
fn scp_com_usuario(s: &str) -> Option<String> {
    let at = s.find('@')?;
    let user = &s[..at];
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
        return None;
    }
    let rest = &s[at + 1..];
    let fim = rest.find([':', '/'])?;
    if fim == 0 || rest.as_bytes()[fim] != b':' {
        return None;
    }
    Some(rest[..fim].to_string())
}

/// `unknownRemoteProvider`.
pub fn unknown_remote_provider(remote: &HostRemoto) -> InfoProvedor {
    InfoProvedor { kind: "unknown".into(), name: remote.host.clone(), base_url: format!("https://{}", remote.host) }
}

// ---------------------------------------------------------------------------------------------
// shared/git: chave do remoto
// ---------------------------------------------------------------------------------------------

fn tira_git(s: &str) -> &str {
    if s.len() >= 4 && s[s.len() - 4..].eq_ignore_ascii_case(".git") { &s[..s.len() - 4] } else { s }
}

fn remoto_minusculo(valor: &str, manter_git: bool) -> String {
    let t = valor.trim().trim_end_matches('/');
    let t = if manter_git { t } else { tira_git(t) };
    t.to_lowercase()
}

/// `parseGitRemoteRepository`: host e caminho do repositório, minúsculos e sem porta.
pub fn parse_git_remote_repository(valor: &str, manter_git: bool) -> Option<(String, String)> {
    let normalizado = remoto_minusculo(valor, manter_git);
    let esquema = ["ssh://", "http://", "https://", "git://"].iter().any(|p| normalizado.starts_with(p));
    if esquema {
        let url = parse_url(&valor.trim().to_lowercase(), None)?;
        let caminho = url.caminho.trim_end_matches('/');
        let caminho = if manter_git { caminho } else { tira_git(caminho) };
        let segs: Vec<&str> = caminho.split('/').filter(|s| !s.is_empty()).collect();
        if !url.host.is_empty() && segs.len() > 1 {
            return Some((url.host.clone(), caminho_canonico(&segs.join("/"))));
        }
    }
    let b = normalizado.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return None;
    }
    let mut resto = normalizado.as_str();
    if let Some(at) = resto.find('@') {
        let user = &resto[..at];
        if !user.is_empty() && user.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
            resto = &resto[at + 1..];
        }
    }
    let (host, depois) = if let Some(r) = resto.strip_prefix('[') {
        let fim = r.find(']')?;
        let dentro = &r[..fim];
        if dentro.is_empty() || !dentro.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.') {
            return None;
        }
        (format!("[{dentro}]"), r[fim + 1..].strip_prefix(':')?)
    } else {
        let fim = resto.find(':')?;
        let h = &resto[..fim];
        if h.is_empty() || h.chars().any(|c| matches!(c, '@' | '/' | '\\' | '[' | ']') || c.is_whitespace()) {
            return None;
        }
        (h.to_string(), &resto[fim + 1..])
    };
    let caminho = depois.strip_prefix('/').unwrap_or(depois);
    let segs: Vec<&str> = caminho.split('/').collect();
    if segs.len() < 2 || segs.iter().any(|s| s.is_empty() || s.chars().any(char::is_whitespace)) {
        return None;
    }
    Some((host, caminho_canonico(caminho)))
}

/// `normalizeGitRemoteUrl`.
pub fn normalize_git_remote_url(valor: &str) -> String {
    match parse_git_remote_repository(valor, false) {
        Some((h, p)) => format!("{h}/{p}"),
        None => remoto_minusculo(valor, false),
    }
}

// ---------------------------------------------------------------------------------------------
// Casadores das referências de pedido (as regex `CHANGE_REQUEST_REFERENCE`)
// ---------------------------------------------------------------------------------------------

/// `^https?://HOST/PREFIXO.../MARCA/(\d+)(?:[/?#].*)?$`, sem diferença de caixa.
fn referencia(url: &str, so_https: bool, host_ok: fn(&str) -> bool, prefixo_ok: fn(&[&str]) -> bool, marca: &str) -> bool {
    if url.contains(['\n', '\r']) {
        return false;
    }
    let baixo = url.to_ascii_lowercase();
    let corpo = if baixo.starts_with("https://") {
        &url[8..]
    } else if !so_https && baixo.starts_with("http://") {
        &url[7..]
    } else {
        return false;
    };
    let Some(barra) = corpo.find('/') else { return false };
    let host = &corpo[..barra];
    if host.is_empty() || host.chars().any(char::is_whitespace) || !host_ok(host) {
        return false;
    }
    let caminho = &corpo[barra..];
    let agulha = format!("/{marca}/");
    let baixo = caminho.to_ascii_lowercase();
    let mut inicio = 0;
    while let Some(pos) = baixo[inicio..].find(&agulha) {
        let pos = inicio + pos;
        let prefixo = &caminho[1.min(pos)..pos];
        let depois = &caminho[pos + agulha.len()..];
        let n = depois.bytes().take_while(u8::is_ascii_digit).count();
        let cauda = &depois[n..];
        let segs: Vec<&str> = prefixo.split('/').collect();
        if pos > 0
            && n > 0
            && (cauda.is_empty() || cauda.starts_with(['/', '?', '#']))
            && segs.iter().all(|s| !s.is_empty() && !s.chars().any(char::is_whitespace))
            && prefixo_ok(&segs)
        {
            return true;
        }
        inicio = pos + 1;
    }
    false
}

/// `^comando\s+palavra\s+...\s+(.+)$` (bandeira `i`); devolve o grupo aparado.
fn argumento_comando(entrada: &str, palavras: &[&[&str]]) -> Option<String> {
    let mut resto = entrada;
    for alternativas in palavras {
        let fim = resto.find(char::is_whitespace).unwrap_or(resto.len());
        let palavra = &resto[..fim];
        if !alternativas.iter().any(|a| a.eq_ignore_ascii_case(palavra)) {
            return None;
        }
        let depois = &resto[fim..];
        let aparado = depois.trim_start();
        if aparado.len() == depois.len() {
            return None;
        }
        resto = aparado;
    }
    if resto.is_empty() || resto.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    Some(resto.trim().to_string())
}

// ---------------------------------------------------------------------------------------------
// Hosts
// ---------------------------------------------------------------------------------------------

fn rotulos(hostname: &str) -> Vec<String> {
    hostname.to_lowercase().split('.').map(str::to_string).collect()
}

fn eh_github(hostname: &str) -> bool {
    let h = hostname.to_lowercase();
    h == "github.com" || h.ends_with(".ghe.com") || rotulos(&h).iter().any(|r| r == "github")
}

fn eh_forgejo(hostname: &str) -> bool {
    let h = hostname.to_lowercase();
    h == "codeberg.org" || rotulos(&h).iter().any(|r| r == "forgejo" || r == "gitea")
}

fn eh_bitbucket(hostname: &str) -> bool {
    let h = hostname.to_lowercase();
    h == "bitbucket.org" || h.ends_with(".bitbucket.org") || rotulos(&h).iter().any(|r| r == "bitbucket")
}

fn eh_azure(hostname: &str) -> bool {
    hostname == "dev.azure.com" || hostname.ends_with(".dev.azure.com") || hostname.ends_with(".visualstudio.com")
}

fn eh_gitcafe(hostname: &str) -> bool {
    matches!(hostname.to_lowercase().as_str(), "git.cafe" | "staging.git.cafe")
}

/// `^(ssh.dev.azure.com|vs-ssh.visualstudio.com)/v3/o/p/r$`.
fn azure_v3(key: &str) -> Option<(&str, &str, &str, &str)> {
    let mut it = key.split('/');
    let host = it.next()?;
    if host != "ssh.dev.azure.com" && host != "vs-ssh.visualstudio.com" {
        return None;
    }
    if it.next()? != "v3" {
        return None;
    }
    let (o, p, r) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() || o.is_empty() || p.is_empty() || r.is_empty() {
        return None;
    }
    Some((host, o, p, r))
}

fn azure_chave_do_remoto(key: &str) -> Option<String> {
    match azure_v3(key) {
        Some(("ssh.dev.azure.com", o, p, r)) => Some(format!("dev.azure.com/{o}/{p}/_git/{r}")),
        Some((_, o, p, r)) => Some(format!("{o}.visualstudio.com/{p}/_git/{r}")),
        None => eh_azure(key.split('/').next().unwrap_or("")).then(|| key.to_string()),
    }
}

fn azure_chave_canonica(key: &str) -> Option<String> {
    let passo1 = match azure_v3(key) {
        Some((_, o, p, r)) => format!("dev.azure.com/{o}/{p}/_git/{r}"),
        None => key.to_string(),
    };
    let passo2 = (|| {
        let ponto = passo1.find('.')?;
        let org = &passo1[..ponto];
        if org.is_empty() {
            return None;
        }
        let resto = passo1[ponto + 1..].strip_prefix("visualstudio.com/")?;
        let s: Vec<&str> = resto.split('/').collect();
        if s.iter().any(|x| x.is_empty()) {
            return None;
        }
        match s.as_slice() {
            ["defaultcollection", p, "_git", r] => Some(format!("dev.azure.com/{org}/{p}/_git/{r}")),
            [p, "_git", r] => Some(format!("dev.azure.com/{org}/{p}/_git/{r}")),
            _ => None,
        }
    })()
    .unwrap_or(passo1);
    passo2.starts_with("dev.azure.com/").then_some(passo2)
}

fn azure_id_checkout(args: &str) -> Option<String> {
    let partes: Vec<&str> = args.split_whitespace().collect();
    for (i, p) in partes.iter().enumerate() {
        if *p == "--id" || *p == "-i" {
            return partes.get(i + 1).map(|s| s.to_string());
        }
        if let Some(v) = p.strip_prefix("--id=") {
            return (!v.is_empty()).then(|| v.to_string());
        }
    }
    partes.iter().find(|p| !p.starts_with('-')).map(|s| s.to_string())
}

fn forgejo_web(identity: &Identidade) -> Option<Url> {
    identity.web_url.as_deref().filter(|w| !w.is_empty()).and_then(http_url)
}

fn forgejo_host_pedido(identity: &Identidade) -> String {
    if let Some(web) = forgejo_web(identity) {
        return host_porta(&web).to_lowercase();
    }
    if let Some(remote) = http_url(identity.remote_url.as_deref().unwrap_or("")) {
        return host_porta(&remote).to_lowercase();
    }
    project_change_request_host(identity.canonical_key.as_deref(), Some("forgejo")).unwrap_or_default()
}

fn caminho_web_aparado(web: &Url) -> String {
    web.caminho.trim_matches('/').to_string()
}

const GH_PEDIDO: Rota = rota!(dois, ["pull"], digitos, true, true, false);
const GH_ISSUE: Rota = rota!(dois, ["issues"], digitos, true, true, false);
const GH_COMMIT: Rota = rota!(dois, ["commit"], hex, false, true, true);
const CURSOR_PEDIDO: Rota = rota!(dois, ["pull"], digitos, true, true, false);
const GL_PEDIDO: Rota = rota!(dois_ou_mais, ["-", "merge_requests"], digitos, true, true, false);
const GL_ISSUE: Rota = rota!(dois_ou_mais, ["-", "issues"], digitos, true, true, false);
const GL_ITEM: Rota = rota!(dois_ou_mais, ["-", "work_items"], digitos, true, true, false);
const GL_COMMIT: Rota = rota!(dois_ou_mais, ["-", "commit"], hex, false, true, true);
const CAFE_PEDIDO: Rota = rota!(dois, ["pull"], digitos, true, true, false);
const CAFE_PEDIDOS: Rota = rota!(dois, ["pulls"], digitos, true, true, false);
const CAFE_COMMIT: Rota = rota!(dois, ["commit"], hex, false, true, true);
const FJ_PEDIDO: Rota = rota!(dois_ou_mais, ["pulls"], digitos, true, true, false);
const FJ_ISSUE: Rota = rota!(dois_ou_mais, ["issues"], digitos, true, true, false);
const FJ_COMMIT: Rota = rota!(dois_ou_mais, ["commit"], hex, false, true, true);
const BB_PEDIDO: Rota = rota!(dois, ["pull-requests"], digitos, true, true, false);
const BB_COMMIT: Rota = rota!(dois, ["commits"], hex, false, true, true);
const AZ_PEDIDO: Rota = rota!(azure_repo, ["pullrequest"], digitos, true, true, false);
const AZ_COMMIT: Rota = rota!(azure_repo_ci, ["commit"], hex, false, true, true);
const AZ_ITEM: Rota = rota!(dois, ["_workitems", "edit"], digitos, true, true, false);
const AZ_ITEM_LEGADO: Rota = rota!(um, ["_workitems", "edit"], digitos, true, true, false);

fn cafe_pedido(url: &Url) -> Option<LinkPedido> {
    if !eh_gitcafe(&url.host) {
        return None;
    }
    // `pulls?` casa o primeiro ponto que serve: `/pull/` ou `/pulls/` logo depois do repositório.
    ler_pedido(url, &CAFE_PEDIDO).or_else(|| ler_pedido(url, &CAFE_PEDIDOS))
}

fn cursor_pedido(url: &Url) -> Option<LinkPedido> {
    if !eh_http(url) {
        return None;
    }
    let h = url.host.to_lowercase();
    if h != "cursor.com" && h != "www.cursor.com" {
        return None;
    }
    let resto = url.caminho.strip_prefix("/codebase")?;
    if !resto.starts_with('/') {
        return None;
    }
    let (repo, n) = casa(resto, &CURSOR_PEDIDO)?;
    let number = numero_seguro(&n)?;
    Some(LinkPedido {
        host: CURSOR_ORIGIN_GIT_HOST.into(),
        repository: repo.to_lowercase(),
        number,
        authority: None,
        repository_url: format!("{CURSOR_ORIGIN_WEB_BASE_URL}/{repo}"),
    })
}

/// `parsePullRequestUrl` do GitCafe.
pub fn gitcafe_parse_pull_request_url(valor: &str) -> Option<LinkPedido> {
    parse_url(valor, None).and_then(|u| cafe_pedido(&u))
}

/// `canonicalizePullRequestUrl` do GitCafe: a rota `/pulls/` canônica.
pub fn canonicalize_gitcafe_pull_request_url(valor: &str) -> String {
    match gitcafe_parse_pull_request_url(valor) {
        Some(l) => format!("https://{}/{}/pulls/{}", l.host, l.repository, l.number),
        None => valor.to_string(),
    }
}

pub const TODAS: [Especie; 7] = [
    Especie::Github,
    Especie::CursorOrigin,
    Especie::Gitlab,
    Especie::Gitcafe,
    Especie::Forgejo,
    Especie::Bitbucket,
    Especie::AzureDevops,
];

impl Especie {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::CursorOrigin => "cursor-origin",
            Self::Gitlab => "gitlab",
            Self::Gitcafe => "gitcafe",
            Self::Forgejo => "forgejo",
            Self::Bitbucket => "bitbucket",
            Self::AzureDevops => "azure-devops",
            Self::Desconhecido => "unknown",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Github => "GitHub",
            Self::CursorOrigin => "Cursor Origin",
            Self::Gitlab => "GitLab",
            Self::Gitcafe => "GitCafe",
            Self::Forgejo => "Forgejo",
            Self::Bitbucket => "Bitbucket",
            Self::AzureDevops => "Azure DevOps",
            Self::Desconhecido => "source control",
        }
    }

    pub fn picker_label(self) -> &'static str {
        match self {
            Self::Forgejo => "Forgejo / Gitea",
            outro => outro.label(),
        }
    }

    pub fn search_keywords(self) -> &'static [&'static str] {
        match self {
            Self::Github => &["ghes", "enterprise"],
            Self::CursorOrigin => &["cursor", "origin"],
            Self::Forgejo => &["gitea", "tea", "codeberg"],
            _ => &[],
        }
    }

    pub fn change_request(self) -> Terminologia {
        match self {
            Self::Gitlab => Terminologia { short_label: "MR", short_label_with_article: "an MR", singular: "merge request", plural: "merge requests" },
            Self::Desconhecido => Terminologia { short_label: "change request", short_label_with_article: "a change request", singular: "change request", plural: "change requests" },
            _ => PR,
        }
    }

    pub fn repository_path_hint(self) -> &'static str {
        match self {
            Self::Gitlab => "group/project",
            Self::Bitbucket => "workspace/repository",
            Self::AzureDevops => "project/repository",
            Self::Desconhecido => "URL",
            _ => "owner/repo",
        }
    }

    pub fn public_host(self) -> Option<&'static str> {
        match self {
            Self::Github => Some("github.com"),
            Self::CursorOrigin => Some(CURSOR_ORIGIN_GIT_HOST),
            Self::Gitlab => Some("gitlab.com"),
            Self::Gitcafe => Some("git.cafe"),
            Self::Forgejo => Some("codeberg.org"),
            Self::Bitbucket => Some("bitbucket.org"),
            Self::AzureDevops | Self::Desconhecido => None,
        }
    }

    pub fn publish_description(self) -> &'static str {
        match self {
            Self::Forgejo | Self::Desconhecido => "Your signed-in server",
            Self::AzureDevops => "dev.azure.com",
            outro => outro.public_host().unwrap_or(""),
        }
    }

    pub fn publish_host(self, signed_in_host: Option<&str>) -> String {
        match self {
            Self::Forgejo | Self::Desconhecido => signed_in_host.unwrap_or("your server").to_string(),
            outro => outro.publish_description().to_string(),
        }
    }

    /// `newRepositoryOwner`: `None` quando o host não cria repositório em nome de uma conta.
    pub fn new_repository_owner(self, account: Option<&str>) -> Option<Option<String>> {
        match self {
            Self::Github | Self::CursorOrigin | Self::Gitlab => Some(account.map(str::to_string)),
            Self::Gitcafe | Self::Forgejo => account.filter(|a| !a.is_empty()).map(|a| Some(a.to_string())),
            _ => None,
        }
    }

    pub fn default_clone_transport(self) -> &'static str {
        match self {
            Self::Github | Self::CursorOrigin | Self::Forgejo => "https",
            _ => "ssh",
        }
    }

    pub fn credentials(self) -> Option<Credenciais> {
        (self == Self::Github).then_some(Credenciais {
            cli_name: "gh",
            cli_label: "GitHub CLI",
            login_command: "gh auth login",
            token_env_var: "GH_TOKEN",
            token_access: "read and write access to pull requests and contents",
        })
    }

    pub fn new_token_url(self, host: &str) -> Option<String> {
        (self == Self::Github).then(|| format!("https://{host}/settings/personal-access-tokens/new"))
    }

    pub fn app_sign_in(self) -> Option<EntradaApp> {
        (self == Self::Github).then_some(GITHUB_APP_SIGN_IN)
    }

    /// `changeRequestUrl`.
    pub fn change_request_url(self, e: &EntradaUrl) -> Option<String> {
        let web = e.web_url.as_deref().filter(|w| !w.is_empty());
        let n = e.number;
        let origem_remota = || remote_web_origin(&e.host, e.remote_url.as_deref());
        match self {
            Self::Github => {
                if n < 1 || n > 9_007_199_254_740_991 {
                    return None;
                }
                if let Some(w) = web {
                    return Some(change_request_url_below(w, &format!("pull/{n}")));
                }
                let segs: Vec<&str> = e.repository.split('/').collect();
                if !github_repo(&segs) {
                    return None;
                }
                parse_url(&format!("{}/{}/pull/{n}", origem_remota(), e.repository), None).map(|u| u.href())
            }
            Self::CursorOrigin => Some(format!("{CURSOR_ORIGIN_WEB_BASE_URL}/{}/pull/{n}", e.repository)),
            Self::Gitlab => Some(match web {
                Some(w) => change_request_url_below(w, &format!("-/merge_requests/{n}")),
                None => format!("{}/{}/-/merge_requests/{n}", origem_remota(), e.repository),
            }),
            Self::Gitcafe => Some(match web {
                Some(w) => change_request_url_below(w, &format!("pulls/{n}")),
                None => format!("https://{}/{}/pulls/{n}", e.host, e.repository),
            }),
            Self::Forgejo => Some(match web {
                Some(w) => change_request_url_below(w, &format!("pulls/{n}")),
                None => format!("{}/{}/pulls/{n}", origem_remota(), e.repository),
            }),
            Self::Bitbucket => Some(match web {
                Some(w) => change_request_url_below(w, &format!("pull-requests/{n}")),
                None => format!("https://{}/{}/pull-requests/{n}", e.host, e.repository),
            }),
            Self::AzureDevops => {
                if let Some(w) = web {
                    return Some(change_request_url_below(w, &format!("pullrequest/{n}")));
                }
                let key = format!("{}/{}", e.host, e.repository).to_lowercase();
                let canon = azure_chave_canonica(&key).unwrap_or(key);
                let mut partes = canon.split('/');
                let host = partes.next().filter(|h| !h.is_empty()).unwrap_or(&e.host).to_string();
                let caminho: Vec<&str> = partes.collect();
                Some(format!("{}/{}/pullrequest/{n}", remote_web_origin(&host, e.remote_url.as_deref()), caminho.join("/")))
            }
            Self::Desconhecido => None,
        }
    }

    /// `commitUrl`.
    pub fn commit_url(self, e: &EntradaUrl) -> Option<String> {
        match self {
            Self::Github => github_repo(&e.repository.split('/').collect::<Vec<_>>()).then(|| monta_url_commit(e, "commit")).flatten(),
            Self::Gitlab => monta_url_commit(e, "-/commit"),
            Self::Gitcafe | Self::Forgejo => monta_url_commit(e, "commit"),
            Self::Bitbucket => monta_url_commit(e, "commits"),
            Self::AzureDevops => {
                let key = format!("{}/{}", e.host, e.repository).to_lowercase();
                let canon = azure_chave_canonica(&key).unwrap_or(key);
                let mut partes = canon.split('/');
                let host = partes.next().filter(|h| !h.is_empty()).unwrap_or(&e.host).to_string();
                let repository = partes.collect::<Vec<_>>().join("/");
                monta_url_commit(&EntradaUrl { host, repository, ..e.clone() }, "commit")
            }
            Self::CursorOrigin | Self::Desconhecido => None,
        }
    }

    /// `parseChangeRequestUrl`.
    pub fn parse_change_request_url(self, url: &Url) -> Option<LinkPedido> {
        match self {
            Self::Github => ler_pedido(url, &GH_PEDIDO),
            Self::CursorOrigin => cursor_pedido(url),
            Self::Gitlab => ler_pedido(url, &GL_PEDIDO),
            Self::Gitcafe => cafe_pedido(url),
            Self::Forgejo => ler_pedido(url, &FJ_PEDIDO).map(|l| LinkPedido { authority: Some(host_porta(url).to_lowercase()), ..l }),
            Self::Bitbucket => eh_bitbucket(&url.host).then(|| ler_pedido(url, &BB_PEDIDO)).flatten(),
            Self::AzureDevops => ler_pedido(url, &AZ_PEDIDO).map(|l| match url.porta {
                None => l,
                Some(_) => LinkPedido { authority: Some(host_porta(url).to_lowercase()), ..l },
            }),
            Self::Desconhecido => None,
        }
    }

    /// `parseIssueUrl`; `known` diz que o chamador já sabe que este host serve o repositório.
    pub fn parse_issue_url(self, url: &Url, known: bool) -> Option<LinkIssue> {
        match self {
            Self::Github => (known || eh_github(&url.host)).then(|| ler_issue(url, &GH_ISSUE)).flatten(),
            Self::Gitlab => ler_issue(url, &GL_ISSUE).or_else(|| ler_issue(url, &GL_ITEM)),
            Self::Forgejo => eh_forgejo(&url.host).then(|| ler_issue(url, &FJ_ISSUE)).flatten(),
            Self::AzureDevops => {
                let legado = url.host.to_lowercase().ends_with(".visualstudio.com");
                let link = ler_issue(url, &AZ_ITEM).or_else(|| legado.then(|| ler_issue(url, &AZ_ITEM_LEGADO)).flatten())?;
                let scope = link.scope.split('/').map(decodifica_segmento).collect::<Vec<_>>().join("/").to_lowercase();
                if !legado {
                    return Some(LinkIssue { scope, ..link });
                }
                let alias = match scope.strip_prefix("defaultcollection/") {
                    Some(p) if !p.is_empty() && !p.contains('/') => Some(p.to_string()),
                    _ => (!scope.contains('/')).then(|| format!("defaultcollection/{scope}")),
                };
                Some(LinkIssue { scope, scope_alias: alias, ..link })
            }
            _ => None,
        }
    }

    pub fn has_issues(self) -> bool {
        matches!(self, Self::Github | Self::Gitlab | Self::Forgejo | Self::AzureDevops)
    }

    /// `parseCommitUrl`.
    pub fn parse_commit_url(self, url: &Url, known: bool) -> Option<LinkCommit> {
        match self {
            Self::Github => {
                if !(known || eh_github(&url.host)) {
                    return None;
                }
                ler_commit(url, &GH_COMMIT).or_else(|| {
                    // `/(owner/repo)/pull/\d+/commits/(sha)/?$`
                    let p: Vec<&str> = url.caminho.strip_prefix('/')?.split('/').collect();
                    let tamanho_ok = p.len() == 6 || (p.len() == 7 && p[6].is_empty());
                    if !tamanho_ok || p[0].is_empty() || p[1].is_empty() || !p[2].eq_ignore_ascii_case("pull") || !digitos(p[3]) || !p[4].eq_ignore_ascii_case("commits") {
                        return None;
                    }
                    let sha = p[5];
                    sha_completo(sha).then(|| LinkCommit {
                        host: url.host.to_lowercase(),
                        repository: caminho_canonico(&format!("{}/{}", p[0], p[1])),
                        sha: sha.to_lowercase(),
                        authority: url.porta.map(|_| host_porta(url).to_lowercase()),
                    })
                })
            }
            Self::Gitlab => ler_commit(url, &GL_COMMIT),
            Self::Gitcafe => eh_gitcafe(&url.host).then(|| ler_commit(url, &CAFE_COMMIT)).flatten(),
            Self::Forgejo => ler_commit(url, &FJ_COMMIT),
            Self::Bitbucket => eh_bitbucket(&url.host).then(|| ler_commit(url, &BB_COMMIT)).flatten(),
            Self::AzureDevops => ler_commit(url, &AZ_COMMIT),
            _ => None,
        }
    }

    /// `repositoryUrlFromPage`.
    pub fn repository_url_from_page(self, url: &Url, known: bool) -> Option<String> {
        let arvore = |p: &[&str]| p.len() >= 2 && (p[0] == "tree" || p[0] == "blob") && !p[1].is_empty();
        match self {
            Self::Github => eh_github(&url.host).then(|| url_da_pagina(url, true, arvore)).flatten(),
            Self::Gitcafe => eh_gitcafe(&url.host).then(|| url_da_pagina(url, true, arvore)).flatten(),
            Self::Gitlab => url_da_pagina(url, false, |p| p.len() >= 2 && p[0] == "-"),
            Self::Bitbucket => eh_bitbucket(&url.host).then(|| url_da_pagina(url, true, |p| p.len() >= 2 && p[0] == "src" && !p[1].is_empty())).flatten(),
            Self::Forgejo => {
                if url.caminho.trim_end_matches('/').ends_with(".git") {
                    return None;
                }
                let r = url_da_pagina(url, false, |p| p.len() >= 3 && p[0] == "src" && matches!(p[1], "branch" | "tag" | "commit") && !p[2].is_empty());
                if r.is_none() || known { r } else { Some(url.href()) }
            }
            _ => None,
        }
    }

    /// `changeRequestUrlFromReferenceAutolink`.
    pub fn change_request_url_from_reference_autolink(self, url: &Url) -> Option<String> {
        match self {
            Self::Github => {
                if !eh_github(&url.host) {
                    return None;
                }
                let (repo, n) = casa(&url.caminho, &GH_ISSUE)?;
                let mut c = url.clone();
                c.caminho = format!("/{repo}/pull/{n}");
                Some(c.href())
            }
            Self::Gitlab => casa(&url.caminho, &GL_PEDIDO).map(|_| url.href()),
            _ => None,
        }
    }

    /// `changeRequestActions`.
    pub fn change_request_actions(self) -> &'static [&'static str] {
        match self {
            Self::Github => &["merge", "ready", "draft", "close", "reopen", "delete-branch", "update-branch", "enable-auto-merge", "disable-auto-merge", "revert", "approve-workflows"],
            Self::Gitlab => &["merge", "ready", "draft", "close", "reopen", "update-branch", "enable-auto-merge", "disable-auto-merge", "revert", "delete-branch"],
            Self::CursorOrigin => &["merge", "ready", "draft", "close", "reopen"],
            Self::Gitcafe => &["ready", "draft", "close", "reopen", "merge", "update-branch"],
            Self::Forgejo => &["merge", "close", "reopen", "update-branch"],
            Self::Bitbucket => &["merge", "close"],
            Self::AzureDevops => &["merge", "ready", "draft", "close", "reopen", "enable-auto-merge", "disable-auto-merge"],
            Self::Desconhecido => &[],
        }
    }

    /// `changeRequestActionsWhenUnreported`.
    pub fn change_request_actions_when_unreported(self) -> &'static [&'static str] {
        if self == Self::Github { &["close", "merge", "ready", "reopen"] } else { &[] }
    }

    /// `changeRequestListScope`.
    pub fn change_request_list_scope(self) -> Option<&'static str> {
        (self == Self::Github).then_some("host")
    }

    pub fn hard_line_breaks(self) -> bool {
        matches!(self, Self::Github | Self::Forgejo | Self::AzureDevops)
    }

    pub fn review_summary_required(self, verdict: &str) -> bool {
        self == Self::Forgejo && verdict == "request-changes"
    }

    pub fn change_request_checks_url(self, change_request_url: &str) -> String {
        if self == Self::Github { format!("{}/checks", change_request_url.trim_end_matches('/')) } else { change_request_url.to_string() }
    }

    /// `changeRequestHeadRef`.
    pub fn change_request_head_ref(self, number: u64) -> Option<String> {
        match self {
            Self::Github | Self::Forgejo => Some(format!("refs/pull/{number}/head")),
            Self::Gitlab => Some(format!("refs/merge-requests/{number}/head")),
            _ => None,
        }
    }

    /// `checkoutCommand`.
    pub fn checkout_command(self, c: &EntradaCheckout) -> Option<String> {
        let n = c.number;
        match self {
            Self::Github => Some(format!("gh pr checkout {n}")),
            Self::Gitlab => Some(format!("glab mr checkout {n}")),
            Self::CursorOrigin => Some(format!("origin pr checkout {n}")),
            Self::Gitcafe => Some(format!("cafe pr checkout {n}")),
            Self::AzureDevops => Some(format!("az repos pr checkout --id {n}")),
            Self::Forgejo => c.repository_url.as_deref().filter(|r| !r.is_empty()).map(|r| {
                format!("git fetch '{}' refs/pull/{n}/head && git checkout -B pulls/{n} FETCH_HEAD", r.replace('\'', "'\\''"))
            }),
            Self::Bitbucket => {
                let seguro = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._/@+=,-".contains(c));
                let nome = |s: &str| {
                    let p: Vec<&str> = s.split('/').collect();
                    p.len() == 2 && p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)))
                };
                match c.head_repository_name_with_owner.as_deref() {
                    Some(repo) if nome(repo) && seguro(&c.head_branch) => Some(format!(
                        "git clone --single-branch --branch {} https://bitbucket.org/{repo}.git t3code-pr-{n}",
                        c.head_branch
                    )),
                    _ => None,
                }
            }
            Self::Desconhecido => None,
        }
    }

    /// `authorProfileUrl`.
    pub fn author_profile_url(self, login: &str, repository_url: &str) -> Option<String> {
        match self {
            Self::Github if login.ends_with("[bot]") => None,
            Self::Github | Self::Gitlab => parse_url(&format!("/{}", encode_uri_component(login)), Some(repository_url)).map(|u| u.href()),
            _ => None,
        }
    }

    /// `checkoutCommandArgument`.
    pub fn checkout_command_argument(self, entrada: &str) -> Option<String> {
        match self {
            Self::Github => argumento_comando(entrada, &[&["gh"], &["pr"], &["checkout"]]),
            Self::Gitlab => argumento_comando(entrada, &[&["glab"], &["mr"], &["checkout"]]),
            Self::CursorOrigin => argumento_comando(entrada, &[&["origin"], &["pr"], &["checkout"]]),
            Self::Forgejo => argumento_comando(entrada, &[&["tea"], &["pr", "pull", "pulls"], &["checkout", "co"]]),
            Self::AzureDevops => argumento_comando(entrada, &[&["az"], &["repos"], &["pr"], &["checkout"]]).and_then(|a| azure_id_checkout(&a)),
            _ => None,
        }
    }

    /// `isChangeRequestReference`.
    pub fn is_change_request_reference(self, url: &str) -> bool {
        let sem_reservados = |h: &str| !h.contains(['?', '#']);
        match self {
            Self::Github => referencia(url, false, sem_reservados, |s| s.len() == 2, "pull"),
            Self::Gitlab => referencia(url, false, sem_reservados, |s| s.len() >= 2 && s.iter().all(|x| !x.contains(['?', '#'])), "-/merge_requests"),
            Self::Forgejo => referencia(url, false, |_| true, |s| s.len() >= 2, "pulls"),
            Self::AzureDevops => {
                let dev = |h: &str| h.eq_ignore_ascii_case("dev.azure.com");
                let vs = |h: &str| h.len() > ".visualstudio.com".len() && h.to_ascii_lowercase().ends_with(".visualstudio.com");
                referencia(url, true, dev, |s| s.len() == 4 && s[2].eq_ignore_ascii_case("_git"), "pullrequest")
                    || referencia(url, true, vs, |s| {
                        (s.len() == 3 && s[1].eq_ignore_ascii_case("_git"))
                            || (s.len() == 4 && s[0].eq_ignore_ascii_case("DefaultCollection") && s[2].eq_ignore_ascii_case("_git"))
                    }, "pullrequest")
            }
            Self::CursorOrigin => parse_url(url, None).and_then(|u| cursor_pedido(&u)).is_some(),
            Self::Gitcafe => gitcafe_parse_pull_request_url(url).is_some(),
            Self::Bitbucket => parse_url(url, None).is_some_and(|u| eh_bitbucket(&u.host) && ler_pedido(&u, &BB_PEDIDO).is_some()),
            Self::Desconhecido => false,
        }
    }

    /// `recognizeRemote`.
    pub fn recognize_remote(self, r: &HostRemoto) -> Option<InfoProvedor> {
        let info = |name: &str, base: String| Some(InfoProvedor { kind: self.kind().into(), name: name.into(), base_url: base });
        match self {
            Self::Github if eh_github(&r.hostname) => info(if r.hostname == "github.com" { "GitHub" } else { "GitHub Self-Hosted" }, format!("https://{}", r.host)),
            Self::Gitlab if r.hostname == "gitlab.com" || rotulos(&r.hostname).iter().any(|x| x == "gitlab") => {
                info(if r.hostname == "gitlab.com" { "GitLab" } else { "GitLab Self-Hosted" }, format!("https://{}", r.host))
            }
            Self::CursorOrigin if r.hostname == CURSOR_ORIGIN_GIT_HOST => info("Cursor Origin", CURSOR_ORIGIN_WEB_BASE_URL.into()),
            Self::Gitcafe if eh_gitcafe(&r.hostname) => info("GitCafe", format!("https://{}", r.hostname)),
            Self::Forgejo if eh_forgejo(&r.hostname) => {
                let baixo = r.remote_url.to_ascii_lowercase();
                let base = if baixo.starts_with("http:") || baixo.starts_with("https:") {
                    parse_url(&r.remote_url, None).map(|u| origem(&u)).unwrap_or_else(|| format!("https://{}", r.host))
                } else {
                    format!("https://{}", r.host)
                };
                info("Forgejo", base)
            }
            Self::Bitbucket if r.hostname == "bitbucket.org" || r.hostname.ends_with(".bitbucket.org") => info("Bitbucket", "https://bitbucket.org".into()),
            Self::Bitbucket if rotulos(&r.hostname).iter().any(|x| x == "bitbucket") => info("Bitbucket Self-Hosted", format!("https://{}", r.host)),
            Self::AzureDevops if eh_azure(&r.hostname) => info("Azure DevOps", format!("https://{}", r.host)),
            _ => None,
        }
    }

    /// `changeRequestHost` próprio do host (só o Forgejo tem).
    pub fn own_change_request_host(self, identity: &Identidade) -> Option<String> {
        (self == Self::Forgejo).then(|| forgejo_host_pedido(identity))
    }

    /// `checkoutChangeRequestHost`.
    pub fn checkout_change_request_host(self, identity: &Identidade) -> Option<String> {
        match self {
            Self::Github | Self::CursorOrigin => project_change_request_host(identity.canonical_key.as_deref(), Some(self.kind())),
            _ => None,
        }
    }

    /// `repositorySelector` próprio do host (só o Azure DevOps tem).
    fn own_repository_selector(self, identity: &Identidade) -> Option<Option<String>> {
        if self != Self::AzureDevops {
            return None;
        }
        let dn = identity.display_name.clone().unwrap_or_default();
        let segs: Vec<&str> = dn.split('/').filter(|p| *p != "_git").collect();
        let nome = identity.name.as_deref().filter(|n| !n.is_empty()).or_else(|| segs.last().copied()).filter(|n| !n.is_empty());
        Some(nome.map(decodifica_segmento))
    }

    /// `issueScope` próprio do host (só o Azure DevOps tem).
    fn own_issue_scope(self, identity: &Identidade) -> Option<Option<String>> {
        if self != Self::AzureDevops {
            return None;
        }
        let dn = identity.display_name.clone().unwrap_or_default();
        let segs: Vec<String> = dn.split('/').filter(|p| !p.is_empty()).map(decodifica_segmento).collect();
        let at = segs.iter().position(|s| s == "_git");
        Some((|| {
            let at = at?;
            if at == 2 {
                return Some(segs[..at].join("/"));
            }
            let repository = segs.get(at + 1)?;
            if at != 0 && at != 1 {
                return None;
            }
            let host = identity.canonical_key.as_deref().and_then(|k| k.split('/').next()).unwrap_or("").to_lowercase();
            let legado = host.ends_with(".visualstudio.com");
            let first = segs.first().cloned().unwrap_or_default();
            if at == 0 {
                return legado.then(|| repository.clone());
            }
            if host == "dev.azure.com" {
                return Some(format!("{first}/{repository}"));
            }
            if !legado {
                return None;
            }
            Some(if first.to_lowercase() == "defaultcollection" { repository.clone() } else { first })
        })())
    }

    /// `repositoryKeyFromRemote` próprio do host (só o Azure DevOps tem).
    pub fn own_repository_key_from_remote(self, key: &str) -> Option<String> {
        (self == Self::AzureDevops).then(|| azure_chave_do_remoto(key)).flatten()
    }

    /// `canonicalRepositoryKey` próprio do host (só o Azure DevOps tem).
    pub fn own_canonical_repository_key(self, key: &str) -> Option<String> {
        (self == Self::AzureDevops).then(|| azure_chave_canonica(key)).flatten()
    }

    /// `isChangeRequestInRepository`.
    pub fn is_change_request_in_repository(self, identity: &Identidade, link: &LinkAlvo) -> bool {
        match self {
            Self::Forgejo => {
                if !is_change_request_authority_of_project(identity, link) {
                    return false;
                }
                match forgejo_web(identity) {
                    None => is_change_request_in_project_repository(&forgejo_host_pedido(identity), identity, link),
                    Some(web) => {
                        host_porta(&web).to_lowercase() == link.authority.as_deref().unwrap_or(&link.host).to_lowercase()
                            && caminho_canonico(&caminho_web_aparado(&web)) == caminho_canonico(&link.repository)
                    }
                }
            }
            Self::AzureDevops => {
                if !is_change_request_authority_of_project(identity, link) {
                    return false;
                }
                let projeto = caminho_canonico(identity.canonical_key.as_deref().unwrap_or(""));
                let do_link = caminho_canonico(&format!("{}/{}", link.host, link.repository));
                azure_chave_canonica(&projeto).unwrap_or(projeto) == azure_chave_canonica(&do_link).unwrap_or(do_link)
            }
            outro => {
                let host = project_change_request_host(identity.canonical_key.as_deref(), Some(outro.kind())).unwrap_or_default();
                is_change_request_in_project_repository(&host, identity, link)
            }
        }
    }

    /// `canReadChangeRequestOnHost`.
    pub fn can_read_change_request_on_host(self, identity: &Identidade, link: &LinkAlvo) -> bool {
        match self {
            Self::AzureDevops => false,
            Self::Forgejo => match forgejo_web(identity) {
                None => is_change_request_on_project_host(&forgejo_host_pedido(identity), identity, link),
                Some(web) => {
                    let caminho = caminho_web_aparado(&web);
                    let segs: Vec<&str> = caminho.split('/').collect();
                    let mount = segs[..segs.len().saturating_sub(2)].join("/");
                    host_porta(&web).to_lowercase() == link.authority.as_deref().unwrap_or(&link.host).to_lowercase()
                        && (mount.is_empty() || link.repository.to_lowercase().starts_with(&format!("{}/", mount.to_lowercase())))
                }
            },
            outro => {
                let host = project_change_request_host(identity.canonical_key.as_deref(), Some(outro.kind())).unwrap_or_default();
                is_change_request_on_project_host(&host, identity, link)
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Registro
// ---------------------------------------------------------------------------------------------

/// `SourceControlDefinitionRegistry`.
#[derive(Clone, Debug)]
pub struct Registro {
    pub definitions: Vec<Especie>,
    ordem_reivindicacao: Vec<Especie>,
    ordem_reconhecimento: Vec<Especie>,
}

fn em_ordem(defs: &[Especie], primeiro: &[Especie]) -> Vec<Especie> {
    let primeiros: Vec<Especie> = primeiro.iter().copied().filter(|k| defs.contains(k)).collect();
    primeiros.iter().copied().chain(defs.iter().copied().filter(|d| !primeiros.contains(d))).collect()
}

fn seletor_padrao(identity: Option<&Identidade>) -> Option<String> {
    let identity = identity?;
    if let Some(dn) = identity.display_name.as_deref().filter(|d| !d.is_empty()) {
        return Some(dn.to_string());
    }
    match (&identity.owner, &identity.name) {
        (Some(o), Some(n)) if !o.is_empty() && !n.is_empty() => Some(format!("{o}/{n}")),
        _ => None,
    }
}

/// O que `parseChangeRequestUrl` do registro devolve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PedidoLido {
    pub definition: Especie,
    pub link: LinkPedido,
}

impl Registro {
    /// `makeSourceControlDefinitionRegistry`; erro quando um host aparece duas vezes.
    pub fn novo(definitions: &[Especie], primeiro_pedidos: &[Especie], reconhecer_em: &[Especie]) -> Result<Self, String> {
        for (i, d) in definitions.iter().enumerate() {
            if definitions[..i].contains(d) {
                return Err(format!("Source control host '{}' is defined more than once.", d.kind()));
            }
        }
        Ok(Self {
            definitions: definitions.to_vec(),
            ordem_reivindicacao: em_ordem(definitions, primeiro_pedidos),
            ordem_reconhecimento: em_ordem(definitions, reconhecer_em),
        })
    }

    pub fn find(&self, kind: &str) -> Option<Especie> {
        self.definitions.iter().copied().find(|d| d.kind() == kind)
    }

    /// `get`: sem espécie, o primeiro host; espécie desconhecida, o host desconhecido.
    pub fn get(&self, kind: Option<&str>) -> Especie {
        match kind {
            None => self.definitions.first().copied(),
            Some(k) => self.find(k),
        }
        .unwrap_or(Especie::Desconhecido)
    }

    pub fn find_by_public_host(&self, hostname: &str) -> Option<Especie> {
        let h = hostname.to_lowercase();
        self.definitions.iter().copied().find(|d| d.public_host() == Some(h.as_str()))
    }

    pub fn find_by_public_domain(&self, hostname: &str) -> Option<Especie> {
        let h = hostname.to_lowercase();
        self.definitions.iter().copied().find(|d| match d.public_host() {
            Some(p) => h == p || h.ends_with(&format!(".{p}")),
            None => false,
        })
    }

    pub fn parse_change_request_url(&self, valor: &str) -> Option<PedidoLido> {
        let url = http_url(valor)?;
        self.ordem_reivindicacao.iter().find_map(|d| d.parse_change_request_url(&url).map(|link| PedidoLido { definition: *d, link }))
    }

    pub fn parse_issue_url(&self, valor: &str, kind: Option<&str>) -> Option<(Especie, LinkIssue)> {
        let url = http_url(valor)?;
        let preferido = kind.and_then(|k| self.find(k));
        let lista: Vec<Especie> = match (kind, preferido) {
            (None, _) => self.ordem_reivindicacao.clone(),
            (Some(_), Some(p)) => vec![p],
            (Some(_), None) => vec![],
        };
        lista.into_iter().find_map(|d| d.parse_issue_url(&url, preferido.is_some()).map(|l| (d, l)))
    }

    pub fn parse_commit_url(&self, valor: &str, kind: Option<&str>) -> Option<(Especie, LinkCommit)> {
        let url = http_url(valor)?;
        let preferido = kind.and_then(|k| self.find(k));
        let lista: Vec<Especie> = match (kind, preferido) {
            (None, _) => self.ordem_reivindicacao.clone(),
            (Some(_), Some(p)) => vec![p],
            (Some(_), None) => vec![],
        };
        lista.into_iter().find_map(|d| d.parse_commit_url(&url, preferido.is_some()).map(|l| (d, l)))
    }

    pub fn find_by_change_request_url(&self, url: &str) -> Option<Especie> {
        self.parse_change_request_url(url).map(|p| p.definition)
    }

    pub fn host_label_for_change_request_url(&self, url: &str) -> &'static str {
        self.find_by_change_request_url(url).map(Especie::label).unwrap_or("the host")
    }

    pub fn is_same_change_request(&self, left: &str, right: &str) -> bool {
        match (self.parse_change_request_url(left), self.parse_change_request_url(right)) {
            (Some(a), Some(b)) => {
                let (a, b) = (a.link, b.link);
                a.host == b.host && a.repository == b.repository && a.number == b.number && a.authority == b.authority
            }
            _ => false,
        }
    }

    pub fn change_request_url_from_reference_autolink(&self, valor: &str) -> Option<String> {
        let url = http_url(valor)?;
        self.ordem_reivindicacao.iter().find_map(|d| d.change_request_url_from_reference_autolink(&url))
    }

    pub fn repository_url_from_page(&self, valor: &str) -> Option<String> {
        let url = http_url(valor)?;
        if let Some(remoto) = parse_git_remote_host(valor) {
            if let Some(dono) = self.ordem_reconhecimento.iter().find(|d| d.recognize_remote(&remoto).is_some()) {
                return dono.repository_url_from_page(&url, true);
            }
        }
        if url.caminho.trim_end_matches('/').ends_with(".git") {
            return None;
        }
        let mut achados: Vec<String> = Vec::new();
        for d in &self.ordem_reivindicacao {
            if let Some(r) = d.repository_url_from_page(&url, false) {
                if !achados.contains(&r) {
                    achados.push(r);
                }
            }
        }
        match achados.as_slice() {
            [unico] if *unico != url.href() => Some(unico.clone()),
            _ => None,
        }
    }

    pub fn recognize_remote(&self, remote_url: &str) -> Option<InfoProvedor> {
        let remoto = parse_git_remote_host(remote_url)?;
        Some(self.ordem_reconhecimento.iter().find_map(|d| d.recognize_remote(&remoto)).unwrap_or_else(|| unknown_remote_provider(&remoto)))
    }

    pub fn repository_key_from_remote(&self, remote_url: &str) -> String {
        let key = normalize_git_remote_url(remote_url);
        let Some((host, caminho)) = parse_git_remote_repository(remote_url, true) else { return key };
        let escrito = format!("{host}/{caminho}");
        self.definitions.iter().find_map(|d| d.own_repository_key_from_remote(&escrito)).unwrap_or(key)
    }

    fn caminho_da_chave(key: &str) -> String {
        match key.find('/') {
            None => key.to_string(),
            Some(i) => format!("{}/{}", &key[..i], caminho_canonico(&key[i + 1..])),
        }
    }

    fn dono_da_chave(&self, escrito: &str) -> Option<(Especie, String)> {
        let key = Self::caminho_da_chave(escrito);
        self.definitions.iter().find_map(|d| d.own_canonical_repository_key(&key).map(|c| (*d, c)))
    }

    pub fn canonical_repository_key(&self, key: &str) -> String {
        self.dono_da_chave(key).map(|(_, c)| c).unwrap_or_else(|| Self::caminho_da_chave(key))
    }

    pub fn find_by_repository_key(&self, key: &str) -> Option<Especie> {
        self.dono_da_chave(key).map(|(d, _)| d)
    }

    pub fn repository_selector(&self, identity: Option<&Identidade>) -> Option<String> {
        match identity.and_then(|i| i.provider.as_deref()) {
            None => seletor_padrao(identity),
            Some(p) => match self.find(p).and_then(|d| d.own_repository_selector(identity?)) {
                Some(s) => s,
                None => seletor_padrao(identity),
            },
        }
    }

    pub fn issue_scope(&self, identity: Option<&Identidade>) -> Option<String> {
        let proprio = identity.and_then(|i| i.provider.as_deref()).and_then(|p| self.find(p)).and_then(|d| d.own_issue_scope(identity?));
        match proprio {
            Some(s) => s,
            None => self.repository_selector(identity),
        }
    }

    /// `changeRequestHost`: o host do próprio host, senão o da chave, senão `kind`.
    pub fn change_request_host(&self, identity: &Identidade, kind: Option<&str>) -> Option<String> {
        kind.and_then(|k| self.find(k)).and_then(|d| d.own_change_request_host(identity))
            .or_else(|| project_change_request_host(identity.canonical_key.as_deref(), kind))
    }

    /// `issueBindings`: o repositório primário e, quando no mesmo servidor, o fork do `origin`.
    pub fn issue_bindings(&self, identity: Option<&Identidade>) -> Vec<VinculoIssue> {
        let Some(identity) = identity else { return vec![] };
        let Some(tracker) = identity.provider.clone().filter(|t| t != "unknown") else { return vec![] };
        let Some(scope) = self.issue_scope(Some(identity)) else { return vec![] };
        let host = self.change_request_host(identity, Some(&tracker)).unwrap_or_default();
        let primario = VinculoIssue { tracker: tracker.clone(), host: host.clone(), scope: scope.clone() };
        let Some(origin) = &identity.origin else { return vec![primario] };
        let url_origem = origin.remote_url.as_deref().and_then(http_url);
        let url_primaria = identity.remote_url.as_deref().and_then(http_url).or_else(|| identity.web_url.as_deref().and_then(http_url));
        let outro_servidor = match (&url_origem, &url_primaria) {
            (None, _) => false,
            (Some(o), None) => host_porta(o) != host,
            (Some(o), Some(p)) => origem(o) != origem(p),
        };
        if project_change_request_host(Some(&origin.canonical_key), None) != project_change_request_host(identity.canonical_key.as_deref(), None) || outro_servidor {
            return vec![primario];
        }
        let display = origin.display_name.clone().unwrap_or_else(|| origin.canonical_key.split('/').skip(1).collect::<Vec<_>>().join("/"));
        let id_origem = Identidade {
            provider: Some(tracker.clone()),
            canonical_key: Some(origin.canonical_key.clone()),
            display_name: Some(display),
            ..Default::default()
        };
        match self.issue_scope(Some(&id_origem)) {
            Some(s) if s.to_lowercase() != scope.to_lowercase() => vec![primario, VinculoIssue { tracker, host, scope: s }],
            _ => vec![primario],
        }
    }
}

/// `builtInSourceControlDefinitions`: GitHub primeiro (padrão do cliente para host desconhecido);
/// GitCafe, Cursor Origin e Azure reivindicam links antes, porque GitHub e Forgejo aceitam as
/// mesmas rotas em qualquer host; o reconhecimento de remotos tem ordem própria.
pub fn registro_embutido() -> Registro {
    use Especie::*;
    Registro::novo(
        &TODAS,
        &[Gitcafe, CursorOrigin, AzureDevops],
        &[Gitcafe, CursorOrigin, Forgejo, Github, Gitlab, AzureDevops, Bitbucket],
    )
    .expect("registro embutido sem duplicatas")
}

/// `isMonochromeSourceControlIcon` sobre o desenho como dados (preenchimento e traço por caminho).
pub fn is_monochrome_icon(paths: &[(Option<&str>, Option<&str>)]) -> bool {
    paths.iter().all(|(fill, stroke)| fill.is_none_or(|f| f == "currentColor") && stroke.is_none_or(|s| s == "currentColor"))
}
