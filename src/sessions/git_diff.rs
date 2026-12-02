//! `git diff` do que o agente mudou na pasta (contra o último commit, mais os arquivos novos) para o painel de mudanças.

use std::{path::Path, time::Duration};

pub(super) const DIFF_LIMIT: usize = 1_500_000;
pub(super) const UNTRACKED_LIMIT: usize = 200;

pub(super) fn git(cwd: &Path, args: &[&str]) -> Option<(i32, String)> {
    // A porta única de git do núcleo (`gitops`): `core.quotepath=false`, sem prompt de credencial e com prazo.
    let args = [&crate::gitops::DIFF_SEM_REGRAVAR[..], args].concat();
    let (codigo, saida, _) = crate::gitops::executar_bruto("git", cwd, &args, None, Duration::from_secs(60)).ok()?;
    Some((codigo, saida))
}

/// `git diff` do que mudou (contra o último commit) mais os arquivos novos, ainda sem `git add`. `None` se a pasta não for
/// um repositório git ou o git não existir; texto vazio se não houver mudança.
pub fn git_diff(cwd: &Path) -> Option<String> {
    let (code, inside) = git(cwd, &["rev-parse", "--is-inside-work-tree"])?;
    if code != 0 || inside.trim() != "true" {
        return None;
    }
    let mut out = match git(cwd, &["diff", "HEAD", "--no-color", "--no-ext-diff"]) {
        Some((0, text)) => text,
        // repositório sem nenhum commit: não existe HEAD
        _ => {
            let staged = git(cwd, &["diff", "--cached", "--no-color", "--no-ext-diff"]).map(|(_, t)| t).unwrap_or_default();
            let working = git(cwd, &["diff", "--no-color", "--no-ext-diff"]).map(|(_, t)| t).unwrap_or_default();
            staged + &working
        }
    };
    if let Some((0, list)) = git(cwd, &["ls-files", "--others", "--exclude-standard", "-z"]) {
        for path in list.split('\0').filter(|p| !p.is_empty()).take(UNTRACKED_LIMIT) {
            if out.len() > DIFF_LIMIT {
                break;
            }
            // `--no-index` sai com 1 quando há diferença, que aqui é sempre
            if let Some((_, text)) = git(cwd, &["diff", "--no-index", "--no-color", "--", "/dev/null", path]) {
                out.push_str(&text);
            }
        }
    }
    Some(limit_diff(out))
}

pub(crate) fn limit_diff(mut diff: String) -> String {
    if diff.len() > DIFF_LIMIT {
        let cut = (0..=DIFF_LIMIT).rev().find(|i| diff.is_char_boundary(*i)).unwrap_or(0);
        diff.truncate(cut);
        diff.push_str("\n[diff cortado: passou do limite]\n");
    }
    diff
}
