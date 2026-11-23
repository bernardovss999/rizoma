//! Controle de código além do GitHub: GitLab, Bitbucket, Azure DevOps e Forgejo/Gitea.
//!
//! Portions adapted from t3code (`packages/source-control-*`), Copyright (c) 2026 T3 Tools Inc., MIT.
//! Reconhece o remoto, monta e lê links de pedido de mudança e de commit, e monta o comando do CLI
//! (`glab`, `az`, `tea`) que abre o pedido quando o programa está instalado. O Bitbucket do T3 fala
//! com a API, sem CLI de abertura.

use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provedor {
    Gitlab,
    Bitbucket,
    AzureDevops,
    Forgejo,
}

impl Provedor {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Gitlab => "gitlab",
            Self::Bitbucket => "bitbucket",
            Self::AzureDevops => "azure-devops",
            Self::Forgejo => "forgejo",
        }
    }

    /// Programa que abre o pedido. O Bitbucket não tem CLI no T3.
    pub fn cli(self) -> Option<&'static str> {
        match self {
            Self::Gitlab => Some("glab"),
            Self::AzureDevops => Some("az"),
            Self::Forgejo => Some("tea"),
            Self::Bitbucket => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remoto {
    pub provedor: Provedor,
    pub nome: String,
    pub base_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkPedido {
    pub host: String,
    /// `host:porta` quando o servidor se distingue pela porta.
    pub authority: Option<String>,
    pub repositorio: String,
    pub numero: u64,
    pub url_repositorio: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkCommit {
    pub host: String,
    pub authority: Option<String>,
    pub repositorio: String,
    pub sha: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComandoAbertura {
    pub programa: &'static str,
    pub args: Vec<String>,
    /// A descrição vai no stdin (`glab api --field description=@-`).
    pub descricao_no_stdin: bool,
}

pub fn reconhecer_remoto(url: &str) -> Option<Remoto> {
    let remoto = parse_git_remote_host(url)?;
    if let Some(r) = gitlab(url, &remoto) {
        return Some(r);
    }
    if let Some(r) = bitbucket(&remoto) {
        return Some(r);
    }
    if let Some(r) = azure(&remoto) {
        return Some(r);
    }
    forgejo(url, &remoto)
}

pub fn link_pedido(url: &str) -> Option<LinkPedido> {
    let parsed = parse_http_url(url)?;
    if parsed.scheme != "http" && parsed.scheme != "https" {
        return None;
    }
    gitlab_pedido(&parsed)
        .or_else(|| bitbucket_pedido(&parsed))
        .or_else(|| azure_pedido(&parsed))
        .or_else(|| forgejo_pedido(&parsed))
}

pub fn link_commit(url: &str) -> Option<LinkCommit> {
    let parsed = parse_http_url(url)?;
    if parsed.scheme != "http" && parsed.scheme != "https" {
        return None;
    }
    gitlab_commit(&parsed)
        .or_else(|| bitbucket_commit(&parsed))
        .or_else(|| azure_commit(&parsed))
        .or_else(|| forgejo_commit(&parsed))
}

pub fn url_pedido(provedor: Provedor, host: &str, repositorio: &str, numero: u64, remoto: Option<&str>, web: Option<&str>) -> Option<String> {
    let embaixo = |rota: String| Some(match web {
        Some(web) => format!("{}/{}", web.trim_end_matches('/'), rota),
        None => rota,
    });
    match provedor {
        Provedor::Gitlab => embaixo(match web {
            Some(_) => format!("-/merge_requests/{numero}"),
            None => format!("{}/{repositorio}/-/merge_requests/{numero}", origem_web(host, remoto)),
        }),
        Provedor::Bitbucket => embaixo(match web {
            Some(_) => format!("pull-requests/{numero}"),
            None => format!("https://{host}/{repositorio}/pull-requests/{numero}"),
        }),
        Provedor::AzureDevops => {
            if web.is_some() {
                return embaixo(format!("pullrequest/{numero}"));
            }
            let key = format!("{host}/{repositorio}").to_ascii_lowercase();
            let canon = chave_azure(&key).unwrap_or(key);
            let mut parts = canon.splitn(2, '/');
            let host = parts.next().unwrap_or(host);
            let path = parts.next().unwrap_or("");
            Some(format!("{}/{path}/pullrequest/{numero}", origem_web(host, remoto)))
        }
        Provedor::Forgejo => embaixo(match web {
            Some(_) => format!("pulls/{numero}"),
            None => format!("{}/{repositorio}/pulls/{numero}", origem_web(host, remoto)),
        }),
    }
}

pub fn url_commit(provedor: Provedor, host: &str, repositorio: &str, sha: &str, remoto: Option<&str>, web: Option<&str>) -> Option<String> {
    if !sha_completo(sha) {
        return None;
    }
    let sha = sha.to_ascii_lowercase();
    let (host, repositorio, rota) = match provedor {
        Provedor::Gitlab => (host.to_owned(), repositorio.to_owned(), "-/commit"),
        Provedor::Bitbucket => (host.to_owned(), repositorio.to_owned(), "commits"),
        Provedor::Forgejo => (host.to_owned(), repositorio.to_owned(), "commit"),
        Provedor::AzureDevops => {
            let key = format!("{host}/{repositorio}").to_ascii_lowercase();
            let canon = chave_azure(&key).unwrap_or(key);
            let mut parts = canon.splitn(2, '/');
            (parts.next().unwrap_or(host).to_owned(), parts.next().unwrap_or("").to_owned(), "commit")
        }
    };
    if let Some(web) = web {
        return Some(format!("{}/{rota}/{sha}", web.trim_end_matches('/')));
    }
    Some(format!("{}/{repositorio}/{rota}/{sha}", origem_web(&host, remoto)))
}

/// Argumentos para abrir o pedido no CLI do provedor. A descrição do GitLab vai no stdin.
pub fn comando_abertura(provedor: Provedor, base: &str, origem: &str, titulo: &str) -> Result<ComandoAbertura, String> {
    let titulo = titulo.trim();
    if titulo.is_empty() {
        return Err("Escreva o título do pedido.".into());
    }
    match provedor {
        Provedor::Gitlab => Ok(ComandoAbertura {
            programa: "glab",
            args: vec![
                "api".into(),
                "--method".into(),
                "POST".into(),
                "projects/:fullpath/merge_requests".into(),
                "--raw-field".into(),
                format!("source_branch={origem}"),
                "--raw-field".into(),
                format!("target_branch={base}"),
                "--raw-field".into(),
                format!("title={titulo}"),
                "--field".into(),
                "description=@-".into(),
            ],
            descricao_no_stdin: true,
        }),
        Provedor::AzureDevops => Ok(ComandoAbertura {
            programa: "az",
            args: vec![
                "repos".into(),
                "pr".into(),
                "create".into(),
                "--title".into(),
                titulo.into(),
                "--description".into(),
                "-".into(),
                "--source-branch".into(),
                origem.into(),
                "--target-branch".into(),
                base.into(),
                "--output".into(),
                "json".into(),
            ],
            descricao_no_stdin: true,
        }),
        Provedor::Forgejo => Ok(ComandoAbertura {
            programa: "tea",
            args: vec![
                "pulls".into(),
                "create".into(),
                "--base".into(),
                base.into(),
                "--head".into(),
                origem.into(),
                "--title".into(),
                titulo.into(),
                "--description".into(),
                "-".into(),
            ],
            descricao_no_stdin: true,
        }),
        Provedor::Bitbucket => Err("O Bitbucket abre o pedido pela API, sem CLI.".into()),
    }
}

pub fn cli_no_path(programa: &str) -> bool {
    let mut cmd = std::process::Command::new(programa);
    cmd.arg("--version").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    crate::local::hidden(&mut cmd).status().is_ok_and(|s| s.success())
}

/// Abre o pedido no provedor do `origin`, se o CLI estiver instalado.
pub fn abrir_pedido(cwd: &Path, base: &str, titulo: &str, corpo: &str) -> Result<String, String> {
    let remoto = crate::gitops::git_output(cwd, &["remote", "get-url", "origin"])?;
    let reconhecido = reconhecer_remoto(remoto.trim()).ok_or_else(|| "Este remoto não tem CLI de pedido de mudança.".to_owned())?;
    let origem = crate::gitops::git_output(cwd, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let cmd = comando_abertura(reconhecido.provedor, base, crate::gitops::trim_ascii_whitespace(&origem), titulo)?;
    if !cli_no_path(cmd.programa) {
        return Err(format!("O {} não está instalado.", cmd.programa));
    }
    let args: Vec<&str> = cmd.args.iter().map(String::as_str).collect();
    let stdin = cmd.descricao_no_stdin.then_some(corpo);
    let saida = crate::gitops::run_program(cmd.programa, cwd, &args, stdin)?;
    extrair_url(&saida).ok_or_else(|| format!("O {} não devolveu o endereço do pedido: {saida}", cmd.programa))
}

pub fn extrair_url(saida: &str) -> Option<String> {
    saida.split_whitespace().find_map(|w| {
        let w = w.trim_matches(|c: char| c == '"' || c == '\'' || c == ',' || c == '.' || c == ')');
        (w.starts_with("http://") || w.starts_with("https://")).then(|| w.to_owned())
    }).or_else(|| {
        serde_json::from_str::<serde_json::Value>(saida).ok().and_then(|v| {
            ["url", "webUrl", "html_url"].iter().find_map(|k| v.get(k).and_then(|x| x.as_str()).map(str::to_owned))
        })
    })
}

// --- núcleo de URL e remoto (source-control-core) ---

struct HttpUrl {
    scheme: String,
    host: String,
    hostname: String,
    port: String,
    path: String,
    origin: String,
}

struct RemoteHost {
    host: String,
    hostname: String,
}

fn gitlab(url: &str, remoto: &RemoteHost) -> Option<Remoto> {
    let ok = remoto.hostname == "gitlab.com" || rotulo(&remoto.hostname, "gitlab");
    if !ok {
        return None;
    }
    Some(Remoto {
        provedor: Provedor::Gitlab,
        nome: if remoto.hostname == "gitlab.com" { "GitLab" } else { "GitLab Self-Hosted" }.into(),
        base_url: format!("https://{}", remoto.host),
    })
        .filter(|_| url_nao_vazio(url))
}

fn bitbucket(remoto: &RemoteHost) -> Option<Remoto> {
    if remoto.hostname == "bitbucket.org" || remoto.hostname.ends_with(".bitbucket.org") {
        Some(Remoto { provedor: Provedor::Bitbucket, nome: "Bitbucket".into(), base_url: "https://bitbucket.org".into() })
    } else if rotulo(&remoto.hostname, "bitbucket") {
        Some(Remoto { provedor: Provedor::Bitbucket, nome: "Bitbucket Self-Hosted".into(), base_url: format!("https://{}", remoto.host) })
    } else {
        None
    }
}

fn azure(remoto: &RemoteHost) -> Option<Remoto> {
    let h = &remoto.hostname;
    let ok = h == "dev.azure.com" || h.ends_with(".dev.azure.com") || h.ends_with(".visualstudio.com");
    ok.then(|| Remoto { provedor: Provedor::AzureDevops, nome: "Azure DevOps".into(), base_url: format!("https://{}", remoto.host) })
}

fn forgejo(url: &str, remoto: &RemoteHost) -> Option<Remoto> {
    let h = &remoto.hostname;
    let ok = h == "codeberg.org" || rotulo(h, "forgejo") || rotulo(h, "gitea");
    if !ok {
        return None;
    }
    let base = if url.trim().to_ascii_lowercase().starts_with("http://") || url.trim().to_ascii_lowercase().starts_with("https://") {
        parse_http_url(url.trim())?.origin
    } else {
        format!("https://{}", remoto.host)
    };
    Some(Remoto { provedor: Provedor::Forgejo, nome: "Forgejo".into(), base_url: base })
}

fn url_nao_vazio(url: &str) -> bool {
    !url.trim().is_empty()
}

fn rotulo(hostname: &str, nome: &str) -> bool {
    hostname.split('.').any(|p| p == nome)
}

fn gitlab_pedido(url: &HttpUrl) -> Option<LinkPedido> {
    let (repo, n) = repo_e_numero(&url.path, "/-/merge_requests/", 2)?;
    Some(pedido(url, repo, n, false))
}

fn bitbucket_pedido(url: &HttpUrl) -> Option<LinkPedido> {
    if !host_bitbucket(&url.hostname) {
        return None;
    }
    let (repo, n) = par_exato(&url.path, "/pull-requests/")?;
    Some(pedido(url, repo, n, false))
}

fn azure_pedido(url: &HttpUrl) -> Option<LinkPedido> {
    let (repo, n) = repo_git(&url.path, "/pullrequest/")?;
    let mut link = pedido(url, repo, n, false);
    if !url.port.is_empty() {
        link.authority = Some(url.host.clone());
    }
    Some(link)
}

fn forgejo_pedido(url: &HttpUrl) -> Option<LinkPedido> {
    let (repo, n) = repo_e_numero(&url.path, "/pulls/", 2)?;
    let mut link = pedido(url, repo, n, false);
    link.authority = Some(url.host.clone());
    Some(link)
}

fn gitlab_commit(url: &HttpUrl) -> Option<LinkCommit> {
    commit_de(url, "/-/commit/", 2, false)
}

fn bitbucket_commit(url: &HttpUrl) -> Option<LinkCommit> {
    if !host_bitbucket(&url.hostname) {
        return None;
    }
    let (repo, sha) = par_sha(&url.path, "/commits/")?;
    Some(commit(url, repo, sha))
}

fn azure_commit(url: &HttpUrl) -> Option<LinkCommit> {
    let path = url.path.trim_end_matches('/');
    let (repo, sha) = path.rsplit_once("/commit/")?;
    if !repo.contains("/_git/") || !sha_completo(sha) {
        return None;
    }
    let mut link = commit(url, repo.trim_start_matches('/'), sha);
    if !url.port.is_empty() {
        link.authority = Some(url.host.clone());
    }
    Some(link)
}

fn forgejo_commit(url: &HttpUrl) -> Option<LinkCommit> {
    commit_de(url, "/commit/", 2, true)
}

fn commit_de(url: &HttpUrl, marca: &str, min_partes: usize, authority: bool) -> Option<LinkCommit> {
    let path = url.path.trim_end_matches('/');
    let (repo, sha) = path.rsplit_once(marca)?;
    let repo = repo.trim_start_matches('/');
    if repo.split('/').filter(|s| !s.is_empty()).count() < min_partes || !sha_completo(sha) || sha.contains('/') {
        return None;
    }
    let mut link = commit(url, repo, sha);
    if authority {
        link.authority = Some(url.host.clone());
    }
    Some(link)
}

fn host_bitbucket(hostname: &str) -> bool {
    hostname == "bitbucket.org" || hostname.ends_with(".bitbucket.org") || rotulo(hostname, "bitbucket")
}

fn pedido(url: &HttpUrl, repo_cru: impl AsRef<str>, numero: u64, _authority: bool) -> LinkPedido {
    let repo_cru = repo_cru.as_ref();
    LinkPedido {
        host: url.hostname.clone(),
        authority: None,
        repositorio: caminho_canonico(repo_cru),
        numero,
        url_repositorio: format!("{}/{}", url.origin, repo_cru),
    }
}

fn commit(url: &HttpUrl, repo_cru: impl AsRef<str>, sha: impl AsRef<str>) -> LinkCommit {
    let repo_cru = repo_cru.as_ref();
    LinkCommit {
        host: url.hostname.clone(),
        authority: None,
        repositorio: caminho_canonico(repo_cru),
        sha: sha.as_ref().to_ascii_lowercase(),
    }
}

fn repo_e_numero(path: &str, marca: &str, min_partes: usize) -> Option<(String, u64)> {
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let (repo, resto) = path.split_once(marca)?;
    let repo = repo.trim_start_matches('/');
    if repo.split('/').filter(|s| !s.is_empty()).count() < min_partes || repo.split('/').any(|s| s.is_empty()) {
        return None;
    }
    let numero = resto.split(['/', '?', '#']).next()?.parse().ok()?;
    if numero == 0 {
        return None;
    }
    // Depois do número só pode acabar ou continuar com `/`.
    let depois = resto.split_once('/').map(|(_, d)| d).unwrap_or("");
    if resto.contains('?') || resto.contains('#') {
        return None;
    }
    let _ = depois;
    Some((repo.to_owned(), numero))
}

fn par_exato(path: &str, marca: &str) -> Option<(String, u64)> {
    let (repo, n) = repo_e_numero(path, marca, 2)?;
    if repo.split('/').count() != 2 {
        return None;
    }
    Some((repo, n))
}

fn par_sha(path: &str, marca: &str) -> Option<(String, String)> {
    let path = path.trim_end_matches('/');
    let (repo, sha) = path.rsplit_once(marca)?;
    let repo = repo.trim_start_matches('/');
    if repo.split('/').count() != 2 || !sha_completo(sha) {
        return None;
    }
    Some((repo.to_owned(), sha.to_owned()))
}

fn repo_git(path: &str, marca: &str) -> Option<(String, u64)> {
    let (repo, n) = repo_e_numero(path, marca, 1)?;
    if !repo.split('/').any(|s| s == "_git") {
        return None;
    }
    Some((repo, n))
}

fn sha_completo(sha: &str) -> bool {
    (sha.len() == 40 || sha.len() == 64) && sha.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn caminho_canonico(path: &str) -> String {
    path.split('/').map(segmento_canonico).collect::<Vec<_>>().join("/")
}

fn segmento_canonico(segmento: &str) -> String {
    match percent_decode(segmento) {
        Some(texto) => encode_uri_component(&texto.to_lowercase()),
        None => segmento.to_lowercase(),
    }
}

fn percent_decode(segmento: &str) -> Option<String> {
    let bytes = segmento.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let h = hex(bytes[i + 1])?;
            let l = hex(bytes[i + 2])?;
            out.push((h << 4) | l);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_uri_component(texto: &str) -> String {
    let mut out = String::new();
    for b in texto.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02x}")),
        }
    }
    out
}

fn chave_azure(key: &str) -> Option<String> {
    let canon = key
        .trim()
        .to_ascii_lowercase();
    if let Some(rest) = canon.strip_prefix("ssh.dev.azure.com/v3/").or_else(|| canon.strip_prefix("vs-ssh.visualstudio.com/v3/")) {
        let mut p = rest.split('/');
        let org = p.next()?;
        let proj = p.next()?;
        let repo = p.next()?;
        if p.next().is_some() {
            return None;
        }
        return Some(format!("dev.azure.com/{org}/{proj}/_git/{repo}"));
    }
    if let Some((org, rest)) = canon.split_once(".visualstudio.com/") {
        let rest = rest.strip_prefix("defaultcollection/").unwrap_or(rest);
        let mut p = rest.split('/');
        let proj = p.next()?;
        if p.next()? != "_git" {
            return None;
        }
        let repo = p.next()?;
        return Some(format!("dev.azure.com/{org}/{proj}/_git/{repo}"));
    }
    canon.starts_with("dev.azure.com/").then(|| canon)
}

fn origem_web(host: &str, remoto: Option<&str>) -> String {
    if let Some(remoto) = remoto {
        if let Some(url) = parse_http_url(remoto.trim()) {
            if (url.scheme == "http" || url.scheme == "https") && (url.hostname.eq_ignore_ascii_case(host) || url.host.eq_ignore_ascii_case(host)) {
                return url.origin;
            }
        }
    }
    format!("https://{host}")
}

fn parse_git_remote_host(remote_url: &str) -> Option<RemoteHost> {
    let trimmed = remote_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let host = if let Some(h) = scp_com_usuario(trimmed).or_else(|| scp_sem_usuario(trimmed)) {
        h.to_ascii_lowercase()
    } else {
        let url = parse_http_url(trimmed)?;
        if url.scheme == "ssh" { url.hostname } else { url.host }
    };
    if host.is_empty() {
        return None;
    }
    let hostname = host.split(':').next().unwrap_or(&host).to_ascii_lowercase();
    Some(RemoteHost { host, hostname })
}

fn scp_com_usuario(url: &str) -> Option<&str> {
    let (user, rest) = url.split_once('@')?;
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
        return None;
    }
    let host = rest.split_once(':')?.0;
    if host.is_empty() || host.contains('/') {
        return None;
    }
    Some(host)
}

fn scp_sem_usuario(url: &str) -> Option<&str> {
    if url.contains('@') || url.contains("://") || url.contains('\\') || url.contains("::") {
        return None;
    }
    let (host, path) = url.split_once(':')?;
    if host.len() < 2 || host.chars().any(|c| c.is_whitespace() || c == '/') {
        return None;
    }
    let path = path.trim_start_matches('/');
    if path.is_empty() || path.split('/').any(|s| s.is_empty() || s.chars().any(|c| c.is_whitespace())) {
        return None;
    }
    Some(host)
}

fn parse_http_url(raw: &str) -> Option<HttpUrl> {
    let (scheme, rest) = raw.trim().split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https" | "ssh") {
        return None;
    }
    let (antes, query) = rest.split_once(['?', '#']).map(|(a, _)| (a, true)).unwrap_or((rest, false));
    let _ = query;
    let (autoridade, path) = match antes.find('/') {
        Some(i) => (&antes[..i], antes[i..].to_owned()),
        None => (antes, String::new()),
    };
    let hostport = autoridade.rsplit('@').next()?.to_owned();
    if hostport.is_empty() {
        return None;
    }
    let (hostname, port) = partir_porta(&hostport);
    let host = if port.is_empty() { hostname.clone() } else { format!("{hostname}:{port}") };
    let host = host.to_ascii_lowercase();
    let hostname = hostname.to_ascii_lowercase();
    let origin = format!("{scheme}://{host}");
    Some(HttpUrl { scheme, host, hostname, port, path, origin })
}

fn partir_porta(hostport: &str) -> (String, String) {
    if let Some(dentro) = hostport.strip_prefix('[') {
        if let Some((host, porta)) = dentro.split_once("]:") {
            return (format!("[{host}]"), porta.to_owned());
        }
        return (hostport.trim_end_matches(']').to_owned(), String::new());
    }
    if let Some((host, porta)) = hostport.rsplit_once(':') {
        if !porta.is_empty() && porta.chars().all(|c| c.is_ascii_digit()) {
            return (host.to_owned(), porta.to_owned());
        }
    }
    (hostport.to_owned(), String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gitlab_le_mr_aninhado_e_recusa_um_segmento() {
        let link = link_pedido("https://gitlab.com/t3tools/platform/t3code/-/merge_requests/42").unwrap();
        assert_eq!(link.repositorio, "t3tools/platform/t3code");
        assert_eq!(link.numero, 42);
        assert_eq!(link.url_repositorio, "https://gitlab.com/t3tools/platform/t3code");
        assert!(link_pedido("https://gitlab.com/t3code/-/merge_requests/12").is_none());
        assert!(link_pedido("https://gitlab.com/t3tools/t3code/-/issues/12").is_none());
        let aninhado = link_pedido("https://gitlab.example.test/group/pull/123/repo/-/merge_requests/42").unwrap();
        assert_eq!(aninhado.url_repositorio, "https://gitlab.example.test/group/pull/123/repo");
    }

    #[test]
    fn gitlab_remoto_guarda_porta_http_e_larga_a_ssh() {
        let http = reconhecer_remoto("https://gitlab.com:8443/group/repo.git").unwrap();
        assert_eq!(http.base_url, "https://gitlab.com:8443");
        assert_eq!(http.provedor.kind(), "gitlab");
        assert_eq!(http.nome, "GitLab");
        let ssh = reconhecer_remoto("ssh://git@gitlab.example.test:24/group/repo.git").unwrap();
        assert_eq!(ssh.base_url, "https://gitlab.example.test");
        assert_eq!(ssh.nome, "GitLab Self-Hosted");
        assert!(reconhecer_remoto("https://notgitlab.example.com/group/repo.git").is_none());
        assert_eq!(
            url_pedido(Provedor::Gitlab, "gitlab.internal", "team/app", 5, Some("http://gitlab.internal:8080/team/app.git"), None).unwrap(),
            "http://gitlab.internal:8080/team/app/-/merge_requests/5"
        );
    }

    #[test]
    fn bitbucket_so_no_host_dele() {
        let link = link_pedido("https://bitbucket.org/workspace/repo/pull-requests/5/diff").unwrap();
        assert_eq!(link.repositorio, "workspace/repo");
        assert_eq!(link.numero, 5);
        assert!(link_pedido("https://scm.example.test/workspace/repo/pull-requests/5").is_none());
        let nuvem = reconhecer_remoto("ssh://git@ssh.bitbucket.org:workspace/repo.git").unwrap();
        assert_eq!(nuvem.base_url, "https://bitbucket.org");
        assert!(comando_abertura(Provedor::Bitbucket, "main", "feat", "t").is_err());
    }

    #[test]
    fn azure_duas_formas_e_chave_ssh() {
        let link = link_pedido("https://dev.azure.com/acme/platform/_git/t3code/pullrequest/17").unwrap();
        assert_eq!(link.repositorio, "acme/platform/_git/t3code");
        let porta = link_pedido("https://GIT.CAFE:8443/tfs/Collection/Project/_git/Repo/pullrequest/123").unwrap();
        assert_eq!(porta.authority.as_deref(), Some("git.cafe:8443"));
        assert_eq!(porta.repositorio, "tfs/collection/project/_git/repo");
        assert_eq!(porta.url_repositorio, "https://git.cafe:8443/tfs/Collection/Project/_git/Repo");
        assert!(link_pedido("https://scm.example.test/tfs/c/p/_git/r/pullrequest/0").is_none());
        assert_eq!(
            url_pedido(Provedor::AzureDevops, "ssh.dev.azure.com", "v3/org/project/web", 42, None, None).unwrap(),
            "https://dev.azure.com/org/project/_git/web/pullrequest/42"
        );
        let remoto = reconhecer_remoto("git@ssh.dev.azure.com:v3/org/project/web").unwrap();
        assert_eq!(remoto.provedor, Provedor::AzureDevops);
    }

    #[test]
    fn forgejo_guarda_porta_e_codeberg() {
        let link = link_pedido("http://git.example.test:3000/Team/Repo/pulls/42/files").unwrap();
        assert_eq!(link.authority.as_deref(), Some("git.example.test:3000"));
        assert_eq!(link.repositorio, "team/repo");
        assert!(link_pedido("https://forge.example/repo/pulls/7").is_none());
        let codeberg = reconhecer_remoto("https://codeberg.org/alguem/repo.git").unwrap();
        assert_eq!(codeberg.provedor, Provedor::Forgejo);
        assert_eq!(codeberg.base_url, "https://codeberg.org");
        assert_eq!(
            url_pedido(Provedor::Forgejo, "forge.example", "git/owner/repo", 42, Some("git@forge.example:git/owner/repo.git"), None).unwrap(),
            "https://forge.example/git/owner/repo/pulls/42"
        );
    }

    #[test]
    fn commit_exige_sha_completo() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        let link = link_commit(&format!("https://gitlab.com/g/p/-/commit/{sha}")).unwrap();
        assert_eq!(link.sha, sha);
        assert!(link_commit("https://gitlab.com/g/p/-/commit/abc").is_none());
        assert!(url_commit(Provedor::Gitlab, "gitlab.com", "g/p", "abc", None, None).is_none());
    }

    #[test]
    fn comandos_de_abertura_batem_com_os_clis() {
        let glab = comando_abertura(Provedor::Gitlab, "main", "feat", "Título").unwrap();
        assert_eq!(Provedor::Gitlab.cli(), Some("glab"));
        assert_eq!(glab.programa, "glab");
        assert!(glab.args.iter().any(|a| a == "projects/:fullpath/merge_requests"));
        assert!(glab.descricao_no_stdin);
        let az = comando_abertura(Provedor::AzureDevops, "main", "feat", "Título").unwrap();
        assert_eq!(az.args[..3], ["repos", "pr", "create"]);
        let tea = comando_abertura(Provedor::Forgejo, "main", "feat", "Título").unwrap();
        assert_eq!(tea.args[..2], ["pulls", "create"]);
    }

    #[test]
    fn extrai_url_de_texto_e_de_json() {
        assert_eq!(
            extrair_url("created https://gitlab.com/g/p/-/merge_requests/3").as_deref(),
            Some("https://gitlab.com/g/p/-/merge_requests/3")
        );
        assert_eq!(extrair_url(r#"{"webUrl":"https://dev.azure.com/o/p/_git/r/pullrequest/2"}"#).as_deref(), Some("https://dev.azure.com/o/p/_git/r/pullrequest/2"));
    }
}
