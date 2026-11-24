// Projeto atrás de um `insteadOf` do git é reconhecido como GitHub (T3 #41364): o Rizoma lê o remoto com
// `git remote get-url` (e o `gh`, `git remote -v`), que já aplicam a reescrita.
use crate::gitops::git_output;

#[test]
fn remote_get_url_aplica_o_insteadof() {
    let dir = std::env::temp_dir().join(format!("rz-insteadof-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git_output(&dir, &["init", "-q"]).unwrap();
    git_output(&dir, &["config", "url.https://github.com/.insteadOf", "gh:"]).unwrap();
    git_output(&dir, &["remote", "add", "origin", "gh:dono/repo.git"]).unwrap();
    let url = git_output(&dir, &["remote", "get-url", "origin"]).unwrap();
    assert_eq!(url, "https://github.com/dono/repo.git");
    let host = crate::contratos::registro_controle::parse_git_remote_host(&url).expect("remoto lido");
    assert_eq!(host.hostname, "github.com", "o remoto reescrito é do GitHub");
    let _ = std::fs::remove_dir_all(&dir);
}
