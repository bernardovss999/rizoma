//! Link de arquivo na descrição de um PR (`ChatMarkdown.tsx` `openFileInPanel`, T3 #41073): a aba Arquivos lê caminhos
//! relativos a partir da pasta da conversa, mas o texto do PR fala da raiz do repositório do PR, que pode ser outra
//! pasta (conversa sem projeto, ou aberta numa subpasta). Quando as duas diferem, o caminho vai resolvido na raiz do PR.

use std::path::Path;

/// Endereço da web (abre no navegador) em vez de arquivo.
pub fn e_endereco_web(href: &str) -> bool {
    let h = href.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"].iter().any(|p| h.starts_with(p))
}

fn normalizar(pasta: &str) -> String {
    let p = pasta.trim().replace('\\', "/");
    let p = p.trim_end_matches('/');
    if cfg!(windows) { p.to_lowercase() } else { p.to_owned() }
}

/// As duas pastas são a mesma (barras e maiúsculas do Windows à parte)?
pub fn mesma_pasta(a: &str, b: &str) -> bool {
    normalizar(a) == normalizar(b)
}

/// `resolveWorkspaceFilePath(path, cwd)` só quando a raiz do PR não é a do painel; senão o link segue como veio.
/// O sufixo `:linha` ou `:linha:coluna` fica no fim.
pub fn caminho_no_painel(link: &str, raiz_do_pr: &str, raiz_do_painel: &str) -> String {
    let link = link.trim();
    let link = link.strip_prefix("file://").unwrap_or(link);
    let rel = link.strip_prefix("./").unwrap_or(link);
    if raiz_do_pr.trim().is_empty() || mesma_pasta(raiz_do_pr, raiz_do_painel) || Path::new(rel).is_absolute() || rel.starts_with('/') {
        return link.to_owned();
    }
    format!("{}/{}", raiz_do_pr.trim().replace('\\', "/").trim_end_matches('/'), rel)
}
