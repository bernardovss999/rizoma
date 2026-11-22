// URL de clone: porta própria, Azure e pasta insegura não são reescritos no chute.
use crate::contratos::clone_url::{clone_url_for_protocol, clone_url_protocol, clone_url_repository_path, CloneProtocol};

#[test]
fn azure_separa_credencial_e_recusa_porta() {
    let https = "https://user:pa@rt@dev.azure.com/org/Project%20One/_git/repo%40name";
    let ssh = "ssh://user:pa@rt@ssh.dev.azure.com/v3/org/Project%20One/repo%40name";
    assert_eq!(clone_url_protocol(https), Some(CloneProtocol::Https));
    assert_eq!(clone_url_protocol(ssh), Some(CloneProtocol::Ssh));
    assert_eq!(
        clone_url_for_protocol(https, CloneProtocol::Ssh).as_deref(),
        Some("git@ssh.dev.azure.com:v3/org/Project%20One/repo%40name")
    );
    assert_eq!(
        clone_url_for_protocol(ssh, CloneProtocol::Https).as_deref(),
        Some("https://dev.azure.com/org/Project%20One/_git/repo%40name")
    );
    assert_eq!(clone_url_for_protocol(https, CloneProtocol::Https).as_deref(), Some(https));
    assert!(clone_url_for_protocol("https://dev.azure.com:8443/Fabrikam/Project1/_git/fab_repo", CloneProtocol::Ssh).is_none());
    assert!(clone_url_for_protocol("git@ssh.dev.azure.com:v3/Fabrikam/fab_repo", CloneProtocol::Https).is_none());
    assert_eq!(
        clone_url_for_protocol("git@ssh.dev.azure.com:v3/Fabrikam/Project1/fab_repo", CloneProtocol::Https).as_deref(),
        Some("https://dev.azure.com/Fabrikam/Project1/_git/fab_repo")
    );
    assert_eq!(
        clone_url_for_protocol("https://bitbucket.org/workspace/repo.git", CloneProtocol::Ssh).as_deref(),
        Some("git@ssh.bitbucket.org:workspace/repo.git")
    );
    assert_eq!(
        clone_url_for_protocol("git@github.com:pingdotgg/t3code.git", CloneProtocol::Https).as_deref(),
        Some("https://github.com/pingdotgg/t3code.git")
    );
    assert_eq!(
        clone_url_for_protocol("https://github.com/org/repo@branch.git", CloneProtocol::Ssh).as_deref(),
        Some("git@github.com:org/repo@branch.git")
    );
    assert!(clone_url_for_protocol("https://host.example:8443/a/b.git", CloneProtocol::Ssh).is_none());
    assert_eq!(
        clone_url_for_protocol("https://host.example:8443/a/b.git", CloneProtocol::Https).as_deref(),
        Some("https://host.example:8443/a/b.git")
    );
    assert!(clone_url_for_protocol("https://host.example/team/repo%ZZ.git", CloneProtocol::Ssh).is_none());
    assert!(clone_url_protocol("file:///srv/git/repo.git").is_none());
    assert!(clone_url_for_protocol("https://user:pa@rt@/org/repo", CloneProtocol::Ssh).is_none());
}

#[test]
fn pasta_do_clone_recusa_nome_de_dispositivo() {
    assert_eq!(clone_url_repository_path("https://github.com/acme/repo.git").as_deref(), Some("github.com/acme/repo"));
    assert!(clone_url_repository_path("https://github.com/CON/repo.git").is_none());
    assert!(clone_url_repository_path("https://github.com/owner/nul.txt.git").is_none());
    assert!(clone_url_repository_path("C:/repos/project.git").is_none());
    assert_eq!(
        clone_url_repository_path("https://host.example/team/repo%2520name.git").as_deref(),
        Some("host.example/team/repo%20name")
    );
    assert!(clone_url_repository_path("https://host.example/team/%2e%2e/repo.git").is_none());
    assert_eq!(
        clone_url_repository_path("git@host.example:team/repo%20name.git").as_deref(),
        Some("host.example/team/repo%20name")
    );
}
