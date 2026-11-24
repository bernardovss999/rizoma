//! Pastas Git isoladas por conversa. A cópia de origem e seu índice ficam intactos.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (https://github.com/pingdotgg/t3code):
//! `apps/server/src/git/Layers/GitCore.ts` (`createWorktree` e `removeWorktree`).
use std::path::{Path, PathBuf};

fn git(cwd: &Path, args: &[&str]) -> Result<String, String> {
    // A porta única de git do núcleo: prazo, sem prompt de credencial, `core.quotepath=false`.
    // `worktree add` copia o repositório inteiro (numa pasta lenta, minutos).
    let prazo = if args.contains(&"add") { crate::gitops::PRAZO_LONGO } else { crate::gitops::PRAZO_PADRAO };
    crate::gitops::executar("git", cwd, args, None, prazo).map_err(|e| if e.contains("indisponível") { format!("Git indisponível: {e}") } else { e })
}

/// `%LOCALAPPDATA%\Rizoma\worktrees` no Windows; `$XDG_DATA_HOME` ou `~/.local/share` nos outros.
fn base_padrao() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(std::env::temp_dir)
        .join("Rizoma")
        .join("worktrees")
}

/// Onde ficam as worktrees do Rizoma: fora do Google Drive e de qualquer pasta sincronizada (uma worktree traz
/// `node_modules`, `target`, etc.). Uma subpasta por repositório, com um carimbo do caminho dele para dois
/// repositórios de mesmo nome não se misturarem. Nos testes, tudo vai para a pasta temporária.
fn raiz_das_worktrees(repo: &Path) -> PathBuf {
    let base = if cfg!(test) { std::env::temp_dir().join("rizoma-testes-worktrees") } else { base_padrao() };
    let canonico = repo.canonicalize().unwrap_or_else(|_| repo.to_path_buf());
    let nome = canonico.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "repo".into());
    let mut carimbo: u64 = 0xcbf2_9ce4_8422_2325;
    for b in canonico.to_string_lossy().to_lowercase().bytes() {
        carimbo = (carimbo ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    base.join(format!("{nome}-{:08x}", carimbo & 0xffff_ffff))
}

fn id_valido(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

pub fn create(cwd: &Path, id: &str) -> Result<PathBuf, String> {
    if !id_valido(id) {
        return Err("Identificador de conversa inválido.".into());
    }
    let root = PathBuf::from(
        git(cwd, &["rev-parse", "--show-toplevel"])
            .map_err(|error| format!("A worktree exige um repositório Git: {error}"))?,
    );
    let head = git(&root, &["rev-parse", "--verify", "HEAD"])
        .map_err(|_| "Faça um commit no repositório antes de criar uma worktree.")?;
    let relative = cwd.canonicalize().map_err(|e| e.to_string())?;
    let canonical_root = root.canonicalize().map_err(|e| e.to_string())?;
    let relative = relative
        .strip_prefix(&canonical_root)
        .map_err(|_| "Pasta fora do repositório.")?;
    let dir = raiz_das_worktrees(&root).join(id);
    if dir.exists() {
        return Err("O caminho da worktree já existe.".into());
    }
    if let Some(pasta) = dir.parent() {
        std::fs::create_dir_all(pasta).map_err(|e| format!("Não consegui criar a pasta das worktrees: {e}"))?;
    }
    let dest = dir.to_str().ok_or("Caminho da worktree inválido.")?;
    let branch = format!("rizoma/{id}");
    // Desliga hooks Git para a operação de criação. Os CLIs continuam usando as regras normais do projeto.
    let no_hooks = if cfg!(windows) {
        "core.hooksPath=NUL"
    } else {
        "core.hooksPath=/dev/null"
    };
    git(
        &root,
        &[
            "-c", no_hooks, "worktree", "add", "-b", &branch, dest, &head,
        ],
    )?;
    let child = dir.join(relative);
    Ok(if child.is_dir() { child } else { dir })
}

/// Remove a worktree da conversa e o ramo `rizoma/<id>` (o `removeWorktree` do t3code). `cwd` é qualquer pasta do
/// repositório de origem ou da própria worktree. O ramo só some se a worktree saiu; sem a pasta, não há erro.
#[allow(dead_code)]
pub fn remove(cwd: &Path, id: &str) -> Result<(), String> {
    if !id_valido(id) {
        return Err("Identificador de conversa inválido.".into());
    }
    // `--git-common-dir` é o `.git` do repositório principal, mesmo quando `cwd` está dentro de uma worktree.
    let comum = git(cwd, &["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .map_err(|error| format!("A worktree exige um repositório Git: {error}"))?;
    let comum = PathBuf::from(comum);
    let root = comum.parent().ok_or("Repositório sem pasta de origem.")?.to_path_buf();
    let mut dir = raiz_das_worktrees(&root).join(id);
    // Worktrees criadas até a v0.1.9 ficavam ao lado do repositório.
    if !dir.exists()
        && let (Some(pai), Some(nome)) = (root.parent(), root.file_name())
    {
        let antiga = pai.join(format!("{}-rizoma-worktrees", nome.to_string_lossy())).join(id);
        if antiga.exists() {
            dir = antiga;
        }
    }
    // Cada passo roda mesmo que o anterior falhe (no Windows o `worktree remove` recusa quando um processo ainda tem a
    // pasta como diretório de trabalho): o que sobra no fim é o único erro que importa.
    let mut erro = None;
    if dir.exists() {
        if let Some(dest) = dir.to_str() {
            if git(&root, &["worktree", "remove", "--force", dest]).is_err() {
                // Worktree travada ou com sobras: dois `--force` removem até a travada.
                let _ = git(&root, &["worktree", "remove", "--force", "--force", dest]);
            }
        }
        // Sobras que o Git não rastreia (pastas geradas por um CLI) não podem deixar a pasta para trás.
        if let Err(e) = std::fs::remove_dir_all(&dir) {
            if dir.exists() {
                erro = Some(format!("Não consegui apagar a pasta da worktree: {e}"));
            }
        }
    }
    let _ = git(&root, &["worktree", "prune"]);
    let branch = format!("rizoma/{id}");
    if git(&root, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok() {
        if let Err(e) = git(&root, &["branch", "-D", &branch]) {
            erro = erro.or(Some(e));
        }
    }
    match erro {
        None => Ok(()),
        Some(e) => Err(e),
    }
}

#[cfg(test)]
#[path = "../tests/regression/worktree_dentro_do_drive_e_remove_que_desiste.rs"]
mod worktree_dentro_do_drive_e_remove_que_desiste;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn remove_apaga_a_pasta_e_o_ramo_da_conversa_sem_tocar_na_origem() {
        let root = std::env::temp_dir().join(format!("rizoma-worktree-remove-{}-{}", std::process::id(), crate::threads::now_ms()));
        let repo = root.join("projeto");
        fs::create_dir_all(&repo).unwrap();
        for args in [&["init", "-q"][..], &["add", "-A"]] {
            git(&repo, args).unwrap();
        }
        fs::write(repo.join("app.txt"), "base").unwrap();
        git(&repo, &["add", "app.txt"]).unwrap();
        git(&repo, &["-c", "user.name=Fixture", "-c", "user.email=fixture@invalid", "commit", "-qm", "base"]).unwrap();
        let a = create(&repo, "t-a").unwrap();
        fs::write(a.join("lixo.tmp"), "sobra").unwrap();
        assert!(a.exists());
        // De dentro da própria worktree também acha o repositório de origem.
        remove(&a, "t-a").unwrap();
        assert!(!a.exists(), "a pasta da worktree devia ter sido apagada");
        assert!(git(&repo, &["rev-parse", "--verify", "--quiet", "refs/heads/rizoma/t-a"]).is_err(), "o ramo devia ter sumido");
        assert_eq!(fs::read_to_string(repo.join("app.txt")).unwrap(), "base");
        remove(&repo, "t-a").unwrap(); // idempotente
        assert!(remove(&repo, "../fora").is_err());
        crate::gitops::remove_tree(&root, std::time::Duration::from_secs(10)).unwrap();
    }
}
