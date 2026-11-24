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

}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remoto {
    pub provedor: Provedor,
    pub nome: String,
    pub base_url: String,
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
    let autoridade = match antes.find('/') {
        Some(i) => &antes[..i],
        None => antes,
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
    Some(HttpUrl { scheme, host, hostname, origin })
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
    fn extrai_url_de_texto_e_de_json() {
        assert_eq!(
            extrair_url("created https://gitlab.com/g/p/-/merge_requests/3").as_deref(),
            Some("https://gitlab.com/g/p/-/merge_requests/3")
        );
        assert_eq!(extrair_url(r#"{"webUrl":"https://dev.azure.com/o/p/_git/r/pullrequest/2"}"#).as_deref(), Some("https://dev.azure.com/o/p/_git/r/pullrequest/2"));
    }
}
