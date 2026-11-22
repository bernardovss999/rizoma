// `host:caminho` é SSH; `C:repo` é unidade do Windows.
use crate::contratos::ssh_remoto::{is_ssh_remote_url, userless_scp_remote_host};

#[test]
fn url_ssh_com_e_sem_usuario() {
    for remote in [
        "git@github.com:owner/repo.git",
        "ssh://git@github.com/owner/repo.git",
        "github.com:owner/repo.git",
        "github-work:owner/repo.git",
        "gitserver:repo.git",
    ] {
        assert!(is_ssh_remote_url(remote), "{remote}");
    }
    for remote in [
        "https://github.com/owner/repo.git",
        "C:/repos/repo",
        "/srv/git/repo.git",
        "./team:group/repo",
        "file:///srv/git/repo.git",
        "hg::owner/repo",
        "C:repo.git",
    ] {
        assert!(!is_ssh_remote_url(remote), "{remote}");
    }
    assert_eq!(userless_scp_remote_host("github.com:owner/repo.git").as_deref(), Some("github.com"));
    assert_eq!(userless_scp_remote_host("git@github.com:owner/repo.git"), None);
}
