//! Pasta do worktree no cartão da conversa. Origem: apps/web/src/worktreeCleanup.ts `formatWorktreePathForDisplay` e
//! SidebarThreadRow.tsx (T3 #40736): a linha da conversa mostra o ambiente em vez do ramo, e a pasta do worktree passa
//! para o cartão que abre ao parar o mouse.

/// `formatWorktreePathForDisplay`: só o último trecho do caminho (aceita `\` e `/`, ignora a barra final).
pub fn nome_do_worktree(caminho: &str) -> String {
    let limpo = caminho.trim();
    if limpo.is_empty() {
        return caminho.to_owned();
    }
    let normal = limpo.replace('\\', "/");
    let normal = normal.trim_end_matches('/');
    match normal.rsplit('/').next().map(str::trim) {
        Some(ultimo) if !ultimo.is_empty() => ultimo.to_owned(),
        _ => limpo.to_owned(),
    }
}

/// Linha do cartão: a pasta do worktree, quando a conversa roda num worktree próprio.
pub fn linha_do_cartao(cwd: &str, worktree_de: &str) -> Option<String> {
    (!worktree_de.trim().is_empty() && !cwd.trim().is_empty()).then(|| nome_do_worktree(cwd))
}
