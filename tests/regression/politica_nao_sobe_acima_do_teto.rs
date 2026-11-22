// O modo acima do teto desce, e o caminho travado pega o filho e o pai.
use crate::contratos::politica_gerida::{
    allows_preview_tunnel, clamp_managed_runtime_mode, is_managed_driver_allowed, is_managed_setting_path, managed_capability_denial,
    managed_runtime_mode_denial, managed_updates_denial, Capability, PolicySummary, RuntimeMode, RUNTIME_MODES,
};

fn summary() -> PolicySummary {
    PolicySummary {
        organization: "Example Corp".to_owned(),
        locked_settings: vec!["storageCleanup".to_owned()],
        max_runtime_mode: Some(RuntimeMode::AutoAcceptEdits),
        clients: Some(vec!["desktop".to_owned()]),
        connect: Some(false),
        webhook_tasks: Some(true),
        browser_cookie_import: None,
        preview_tunnel: Some(false),
        allowed_drivers: Some(vec!["codex".to_owned()]),
        updates_off: true,
    }
}

#[test]
fn teto_caminho_e_capacidade() {
    let summary = summary();
    assert!(is_managed_setting_path(Some(&summary.locked_settings), "storageCleanup.logsAfterDays"));
    assert!(is_managed_setting_path(Some(&summary.locked_settings), "storageCleanup"));
    assert!(!is_managed_setting_path(None, "storageCleanup"));
    assert_eq!(
        managed_runtime_mode_denial(Some(&summary), RuntimeMode::FullAccess).as_deref(),
        Some("Example Corp limits threads to Auto-accept edits.")
    );
    assert!(managed_runtime_mode_denial(Some(&summary), RuntimeMode::ApprovalRequired).is_none());
    assert_eq!(clamp_managed_runtime_mode(Some(&summary), RuntimeMode::FullAccess, &RUNTIME_MODES), Some(RuntimeMode::AutoAcceptEdits));
    assert_eq!(
        managed_capability_denial(Some(&summary), Capability::Connect).as_deref(),
        Some("Example Corp's policy does not allow T3 Connect.")
    );
    assert_eq!(
        managed_capability_denial(Some(&summary), Capability::RemoteClients).as_deref(),
        Some("Example Corp's policy does not allow connecting from other devices.")
    );
    assert!(managed_capability_denial(Some(&summary), Capability::WebhookTasks).is_none());
    assert!(!allows_preview_tunnel(true, Some(&summary)));
    assert!(allows_preview_tunnel(true, None));
    assert!(is_managed_driver_allowed(Some(&summary), "codex"));
    assert!(!is_managed_driver_allowed(Some(&summary), "claude"));
    assert!(is_managed_driver_allowed(None, "claude"));
    assert_eq!(managed_updates_denial(Some(&summary)).as_deref(), Some("Example Corp manages T3 Code updates."));
}
