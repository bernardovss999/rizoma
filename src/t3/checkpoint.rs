//! Pontos de restauração por turno, no git, sem tocar no índice nem nos commits da pessoa.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Arquivos de origem: `apps/server/src/orchestration-v2/CheckpointService.ts` (refs próprias que o `gc` não apaga) e
//! `apps/server/src/vcs/GitVcsDriver.ts` (captura com um `GIT_INDEX_FILE` temporário: `read-tree HEAD`, `add -A`,
//! `write-tree`, `commit-tree`, `update-ref`; a restauração volta a pasta à árvore do ponto e tira o que surgiu depois).
//!
//! Diferença do t3code: a restauração aqui não usa `--staged` nem `git clean -fd` na pasta inteira. Ela volta os
//! arquivos do ponto e apaga só os arquivos novos que **não** estavam no ponto, então o índice da pessoa fica como
//! estava e um arquivo ignorado pelo `.gitignore` nunca é apagado.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const REF_PREFIX: &str = "refs/rizoma/checkpoints";

fn git(cwd: &Path, args: &[&str], index: Option<&Path>) -> Result<String, String> {
    git_output(cwd, args, index).map(|output| output.trim().to_owned())
}

fn git_output(cwd: &Path, args: &[&str], index: Option<&Path>) -> Result<String, String> {
    git_com_prazo(cwd, args, index, None)
}

fn git_com_prazo(cwd: &Path, args: &[&str], index: Option<&Path>, prazo_fixo: Option<Duration>) -> Result<String, String> {
    let mut command = Command::new("git");
    command.args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // identidade fixa: o commit do ponto não pode falhar numa máquina sem user.name
    for (k, v) in [("GIT_AUTHOR_NAME", "Rizoma"), ("GIT_AUTHOR_EMAIL", "rizoma@local"), ("GIT_COMMITTER_NAME", "Rizoma"), ("GIT_COMMITTER_EMAIL", "rizoma@local")] {
        command.env(k, v);
    }
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let prazo = prazo_fixo.unwrap_or_else(|| prazo_de(args));
    let (codigo, output, error) = crate::gitops::rodar_com_prazo(command, "git", None, prazo)?;
    if codigo == 0 {
        Ok(output)
    } else {
        Err([error.trim(), output.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"))
    }
}

/// `git add -A` numa pasta do Drive pode não voltar: sem prazo o turno Criar fica mudo. Escrever a pasta de volta
/// (desfazer) ganha o prazo longo, para não parar no meio.
fn prazo_de(args: &[&str]) -> Duration {
    match args.first() {
        Some(&"checkout-index") => crate::gitops::PRAZO_LONGO,
        Some(&("add" | "diff")) => crate::gitops::PRAZO_PADRAO,
        _ => Duration::from_secs(30),
    }
}

fn temp_index() -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    std::env::temp_dir().join(format!("rizoma-index-{}-{nanos}", std::process::id()))
}

/// O nome da ref do ponto: `refs/rizoma/checkpoints/<thread>/<turno>`, só com letras, números e `-`.
pub fn ref_name(thread: &str, turn: usize) -> String {
    let clean: String = thread.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    format!("{REF_PREFIX}/{clean}/{turn}")
}

/// Guarda a pasta como está (arquivos rastreados e novos não ignorados) e devolve o commit do ponto. `None` quando a
/// pasta não é um repositório git.
pub fn capture(cwd: &Path, reference: &str) -> Result<Option<String>, String> {
    capturar(cwd, reference, None)
}

/// `capture` com um prazo próprio para a primeira pergunta ao git (os testes usam um prazo curto).
pub(crate) fn capturar(cwd: &Path, reference: &str, prazo: Option<Duration>) -> Result<Option<String>, String> {
    match git_com_prazo(cwd, &["rev-parse", "--is-inside-work-tree"], None, prazo) {
        Ok(dentro) if dentro.trim() == "true" => {}
        // O git que não respondeu não é o mesmo que uma pasta sem git: a conversa precisa dizer.
        Err(error) if error.contains("demorou demais") => return Err(error),
        _ => return Ok(None),
    }
    let top = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"], None)?);
    let head = git(&top, &["rev-parse", "--verify", "-q", "HEAD"], None).ok().filter(|h| !h.is_empty());
    with_working_index(&top, head.as_deref(), |index| {
        let tree = git(&top, &["write-tree"], Some(index))?;
        let mut args = vec!["commit-tree", tree.as_str(), "-m", "Rizoma: ponto antes do turno"];
        if let Some(h) = &head {
            args.extend(["-p", h.as_str()]);
        }
        let commit = git(&top, &args, None)?;
        git(&top, &["update-ref", reference, &commit], None)?;
        Ok(Some(commit))
    })
}

fn with_working_index<T>(
    top: &Path,
    baseline: Option<&str>,
    action: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let index = temp_index();
    let result = (|| {
        git(top, &["read-tree", baseline.unwrap_or("--empty")], Some(&index))?;
        git(top, &["add", "-A", "--", "."], Some(&index))?;
        action(&index)
    })();
    let _ = std::fs::remove_file(&index);
    result
}

/// Compara a pasta com o ponto anterior ao turno e preserva o índice real.
#[cfg(test)]
pub(crate) fn diff_since(cwd: &Path, checkpoint: &str) -> Option<String> {
    let top = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"], None).ok()?);
    with_working_index(&top, Some(checkpoint), |index| {
        git_output(&top, &["diff", "--cached", "--no-color", "--no-ext-diff", "--no-textconv", checkpoint, "--"], Some(index))
    }).ok().map(crate::sessions::limit_diff)
}

/// Produz o diff e, se necessário, verifica conflitos e espaços no mesmo índice privado.
pub(crate) fn inspect_since(cwd: &Path, checkpoint: &str, check: bool) -> Result<(String, Option<Result<(), String>>), String> {
    let top = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"], None)?);
    with_working_index(&top, Some(checkpoint), |index| {
        let diff = git_output(&top, &["diff", "--cached", "--no-color", "--no-ext-diff", "--no-textconv", checkpoint, "--"], Some(index))?;
        let status = check.then(|| git_output(&top, &["diff", "--cached", "--check", "--no-ext-diff", "--no-textconv", checkpoint, "--"], Some(index)).map(|_| ()));
        Ok((crate::sessions::limit_diff(diff), status))
    })
}

/// Volta a pasta ao ponto: os arquivos do ponto voltam como eram e os arquivos novos que não estavam no ponto saem.
/// Devolve quantos arquivos novos foram apagados. Arquivos ignorados pelo `.gitignore` não são tocados.
pub fn restore(cwd: &Path, commit: &str) -> Result<usize, String> {
    let top = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"], None)?);
    git(&top, &["cat-file", "-e", &format!("{commit}^{{commit}}")], None).map_err(|_| "O ponto de restauração não existe mais neste repositório.".to_string())?;
    let in_point: std::collections::HashSet<String> = git(&top, &["ls-tree", "-r", "--name-only", commit], None)?.lines().map(str::to_string).collect();
    let untracked = git(&top, &["ls-files", "--others", "--exclude-standard"], None)?;
    let mut removed = 0;
    for file in untracked.lines().filter(|f| !f.is_empty() && !in_point.contains(*f)) {
        if std::fs::remove_file(top.join(file)).is_ok() {
            removed += 1;
        }
    }
    // Arquivos rastreados que não estavam no ponto (o agente rodou `git add`) também saem do disco.
    let tracked = git(&top, &["ls-files"], None)?;
    for file in tracked.lines().filter(|f| !f.is_empty() && !in_point.contains(*f)) {
        if std::fs::remove_file(top.join(file)).is_ok() {
            removed += 1;
        }
    }
    // Escreve cada arquivo do ponto na pasta, sem passar pelo índice da pessoa.
    let index = temp_index();
    let result = (|| {
        git(&top, &["read-tree", commit], Some(&index))?;
        git(&top, &["checkout-index", "-a", "-f"], Some(&index))?;
        Ok(removed)
    })();
    let _ = std::fs::remove_file(&index);
    result
}

#[cfg(test)]
#[path = "../../tests/regression/ponto_de_restauracao_sem_resposta_do_git.rs"]
mod ponto_de_restauracao_sem_resposta_do_git;

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("rizoma-ponto-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"], None).unwrap();
        std::fs::write(dir.join("a.txt"), "original\n").unwrap();
        std::fs::write(dir.join(".gitignore"), "ignorado.log\n").unwrap();
        git(&dir, &["add", "."], None).unwrap();
        git(&dir, &["commit", "-q", "-m", "base"], None).unwrap();
        dir
    }

    #[test]
    fn desfazer_o_turno_volta_a_pasta_sem_mexer_no_indice_da_pessoa() {
        let dir = repo();
        std::fs::write(dir.join("rascunho.txt"), "da pessoa, não rastreado\n").unwrap();
        std::fs::write(dir.join("ignorado.log"), "log\n").unwrap();
        std::fs::write(dir.join("a.txt"), "original\nmudança da pessoa já em stage\n").unwrap();
        git(&dir, &["add", "a.txt"], None).unwrap();
        let staged_before = git(&dir, &["diff", "--cached", "--stat"], None).unwrap();

        let point = capture(&dir, &ref_name("t20261118-0", 1)).unwrap().expect("é repositório");
        assert_eq!(git(&dir, &["rev-parse", &ref_name("t20261118-0", 1)], None).unwrap(), point, "a ref guarda o ponto");
        assert_eq!(git(&dir, &["diff", "--cached", "--stat"], None).unwrap(), staged_before, "capturar não muda o índice");

        // o turno do agente
        std::fs::write(dir.join("a.txt"), "o agente reescreveu\n").unwrap();
        std::fs::write(dir.join("novo.rs"), "fn main() {}\n").unwrap();
        std::fs::remove_file(dir.join("rascunho.txt")).unwrap();
        std::fs::write(dir.join("ignorado.log"), "log novo\n").unwrap();

        let removed = restore(&dir, &point).unwrap();
        assert_eq!(removed, 1, "só o arquivo novo do agente sai");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap().replace("\r\n", "\n"), "original\nmudança da pessoa já em stage\n");
        assert!(!dir.join("novo.rs").exists());
        assert_eq!(std::fs::read_to_string(dir.join("rascunho.txt")).unwrap().replace("\r\n", "\n"), "da pessoa, não rastreado\n", "o arquivo da pessoa volta");
        assert_eq!(std::fs::read_to_string(dir.join("ignorado.log")).unwrap(), "log novo\n", "ignorado não é tocado");
        assert_eq!(git(&dir, &["diff", "--cached", "--stat"], None).unwrap(), staged_before, "restaurar não muda o índice");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pasta_sem_git_nao_tem_ponto_e_ponto_inexistente_avisa() {
        let dir = std::env::temp_dir().join(format!("rizoma-sem-git-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // pode estar dentro de outro repositório em alguma máquina; aqui o temp não está
        if git(&dir, &["rev-parse", "--is-inside-work-tree"], None).is_err() {
            assert_eq!(capture(&dir, &ref_name("x", 1)).unwrap(), None);
        }
        let repo = repo();
        assert!(restore(&repo, "0123456789abcdef0123456789abcdef01234567").is_err());
        let _ = std::fs::remove_dir_all(&repo);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repositorio_sem_commit_tambem_tem_ponto() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("rizoma-ponto-vazio-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"], None).unwrap();
        std::fs::write(dir.join("x.txt"), "1").unwrap();
        let point = capture(&dir, &ref_name("t", 1)).unwrap().unwrap();
        std::fs::write(dir.join("x.txt"), "2").unwrap();
        std::fs::write(dir.join("y.txt"), "novo").unwrap();
        restore(&dir, &point).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("x.txt")).unwrap(), "1");
        assert!(!dir.join("y.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
