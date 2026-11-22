// Frases e validadores do começo da área: navegador, worktree, sessão, voz, escopo e VCS.
use crate::contratos::acesso::session_permissions_unavailable_message;
use crate::contratos::endpoint::{create_advertised_endpoint, normalize_http_base_url};
use crate::contratos::fala::{cloud_speech_api_key_ok, cloud_speech_error_message, cloud_speech_model_id_ok};
use crate::contratos::importacao_navegador::{browser_import_failure_copy, BROWSER_IMPORT_SOURCES};
use crate::contratos::sessoes_agente::{agent_session_import_changed, agent_session_scan_error, agent_session_source};
use crate::contratos::vcs_erro::{vcs_exit_detail, vcs_exit_message, vcs_spawn_message};
use crate::contratos::worktree_preparo::{clamp_worktree_detail, worktree_setup_stage_label, DETAIL_MAX, STAGE_ORDER};

#[test]
fn frases_do_inicio_batem_com_o_t3() {
    assert_eq!(browser_import_failure_copy("browserRunning"), Some("Quit the browser first so its cookie database can be read."));
    assert!(browser_import_failure_copy("future").is_none());
    assert!(BROWSER_IMPORT_SOURCES.contains(&"firefox"));
    assert_eq!(STAGE_ORDER.len(), 5);
    assert_eq!(worktree_setup_stage_label("setup-script"), Some("Run setup script"));
    assert!(worktree_setup_stage_label("deploy").is_none());
    let longo = "a".repeat(DETAIL_MAX + 5);
    assert_eq!(clamp_worktree_detail(&longo).chars().count(), DETAIL_MAX);
    assert_eq!(
        agent_session_import_changed("proj"),
        "Project 'proj' changed directories. Scan for projects again before importing history."
    );
    assert!(agent_session_scan_error("other").is_err());
    assert_eq!(agent_session_source("pi"), Some("pi"));
    assert!(agent_session_source("cursor").is_none());
    assert!(!cloud_speech_api_key_ok("https://chave"));
    assert!(cloud_speech_api_key_ok("sk-test"));
    assert!(!cloud_speech_model_id_ok("openrouter/auto"));
    assert!(cloud_speech_model_id_ok("openai/whisper-1"));
    assert!(cloud_speech_error_message("xai", "missing-key").unwrap().contains("xAI"));
    assert_eq!(
        session_permissions_unavailable_message(false, true, true),
        "Connect to this environment to view this session’s permissions."
    );
    assert_eq!(session_permissions_unavailable_message(true, false, false), "Checking permissions…");
    assert_eq!(normalize_http_base_url("wss://Example.COM/foo?x=1").unwrap(), "https://example.com/");
    let endpoint = create_advertised_endpoint("local", "Local", "loopback", "http://127.0.0.1:3000/app", "local", None, "desktop", None, None, None).unwrap();
    assert_eq!(endpoint.ws_base_url, "ws://127.0.0.1:3000/");
    assert_eq!(endpoint.hosted_https, "mixed-content-blocked");
    assert_eq!(vcs_spawn_message("status", "git", "/repo"), "VCS process failed to spawn in status: git (/repo)");
    assert_eq!(vcs_exit_detail("rate-limited", None), "API rate limit exceeded.");
    assert_eq!(
        vcs_exit_message("status", "git", "/repo", 1, "Authentication failed."),
        "VCS process failed in status: git (/repo) exited with 1 - Authentication failed."
    );
}
