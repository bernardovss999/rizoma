// Contrato de VCS: frescor, capacidades, identidade, remotos, arquivos e a família de erros com as mensagens do T3 (vcs.ts).
use crate::contratos::vcs_contrato::*;
use serde_json::json;

fn ctx() -> VcsContexto {
    VcsContexto { operation: "status".into(), command: "git status".into(), cwd: "/repo".into(), argument_count: Some(1) }
}

#[test]
fn decodifica_frescor_capacidades_identidade_remotos_e_arquivos() {
    let fr = json!({"source": "live-local", "observedAt": "2026-11-23T00:00:00Z", "expiresAt": {"_tag": "None"}});
    assert_eq!(decode_vcs_freshness(&fr).unwrap().expires_at, None);
    assert!(decode_vcs_freshness(&json!({"source": "web", "observedAt": "x"})).is_err());
    let cap = decode_vcs_driver_capabilities(&json!({"kind": "jj", "supportsWorktrees": false, "supportsBookmarks": true, "supportsAtomicSnapshot": true, "supportsPushDefaultRemote": false, "ignoreClassifier": "git-compatible-fallback"})).unwrap();
    assert_eq!((cap.kind.as_str(), cap.supports_bookmarks), ("jj", true));
    assert!(decode_vcs_driver_capabilities(&json!({"kind": "svn"})).is_err());
    let id = decode_vcs_repository_identity(&json!({"kind": "git", "rootPath": " /repo ", "metadataPath": null, "freshness": fr})).unwrap();
    assert_eq!((id.root_path.as_str(), id.metadata_path), ("/repo", None));
    assert!(decode_vcs_repository_identity(&json!({"kind": "git", "rootPath": "/r", "freshness": fr})).is_err());
    let rem = decode_vcs_list_remotes(&json!({"remotes": [{"name": "origin", "url": "git@x:a/b.git", "pushUrl": {"_tag": "Some", "value": "git@y:a/b.git"}, "isPrimary": true}], "freshness": fr})).unwrap();
    assert_eq!(rem.remotes[0].push_url.as_deref(), Some("git@y:a/b.git"));
    let arq = decode_vcs_list_workspace_files(&json!({"paths": ["a.rs", "b/c.rs"], "truncated": true, "freshness": fr})).unwrap();
    assert_eq!((arq.paths.len(), arq.truncated), (2, true));
    assert!(decode_vcs_list_workspace_files(&json!({"paths": [" "], "truncated": false, "freshness": fr})).is_err());
}

#[test]
fn erros_tem_tag_e_mensagem_do_t3() {
    let e = VcsError::from_process_exit(ctx(), 128, "fatal: auth", false, "authentication", false, None);
    assert_eq!(e.message(), "VCS process failed in status: git status (/repo) exited with 128 - Authentication failed.");
    match &e {
        VcsError::ProcessExit { retryable, stderr_length, .. } => assert_eq!((*retryable, *stderr_length), (None, Some(11))),
        _ => unreachable!(),
    }
    let nf = VcsError::from_process_exit(ctx(), 1, "", true, "not-found", true, Some("No PR."));
    assert!(nf.message().ends_with("exited with 1 - No PR."));
    assert!(matches!(nf, VcsError::ProcessExit { retryable: Some(true), .. }));
    assert_eq!(VcsError::ProcessTimeout { ctx: ctx(), timeout_ms: 500 }.message(), "VCS process timed out in status: git status (/repo) after 500ms");
    assert_eq!(VcsError::StdinWrite { ctx: ctx(), stdin_bytes: 9 }.message(), "VCS process failed to write 9 bytes to stdin in status: git status (/repo)");
    assert_eq!(VcsError::OutputRead { ctx: ctx(), stream: "stderr".into() }.message(), "VCS process failed to read stderr in status: git status (/repo)");
    assert_eq!(
        VcsError::OutputLimit { ctx: ctx(), stream: "stdout".into(), max_bytes: 10, observed_bytes: 20 }.message(),
        "VCS process stdout produced 20 bytes in status: git status (/repo), exceeding the 10 byte limit"
    );
    assert_eq!(VcsError::MissingExitCode { ctx: ctx() }.message(), "VCS process completed without an exit code in status: git status (/repo)");
    assert_eq!(VcsError::RepositoryDetection { operation: "detect".into(), cwd: "/x".into(), detail: "no repo".into() }.message(), "VCS repository detection failed in detect: /x - no repo");
    assert_eq!(VcsError::UnsupportedOperation { operation: "worktree".into(), kind: "jj".into(), detail: "sem suporte".into() }.message(), "VCS operation is unsupported for jj in worktree: sem suporte");
    let cs = VcsError::CheckpointStorage { operation: "cp".into(), cwd: "/x".into(), stage: "publish".into() };
    assert_eq!((cs.tag(), cs.message().as_str()), ("VcsCheckpointStorageError", "Could not publish checkpoint objects."));
    assert_eq!(VcsError::ProcessSpawn { ctx: ctx(), cause: "ENOENT".into() }.message(), "VCS process failed to spawn in status: git status (/repo)");
}
