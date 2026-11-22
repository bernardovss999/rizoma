// Rótulos traduzidos dos contratos: etapas do preparo e do clone, política gerida, compactação ociosa e importação do navegador.
use crate::contratos::politica_gerida::{Capability, PolicySummary, RuntimeMode};
use crate::contratos::rotulos_contrato::*;

fn pol() -> PolicySummary {
    PolicySummary {
        organization: "Acme".into(),
        locked_settings: vec![],
        max_runtime_mode: Some(RuntimeMode::AutoAcceptEdits),
        clients: Some(vec!["desktop".into()]),
        connect: Some(false),
        webhook_tasks: None,
        browser_cookie_import: None,
        preview_tunnel: None,
        allowed_drivers: None,
        updates_off: true,
    }
}

#[test]
fn etapas_e_progresso_do_clone() {
    assert_eq!(worktree_setup_stage_label("setup-script"), Some("Rodar o script de preparo"));
    assert_eq!(worktree_setup_stage_label("x"), None);
    assert_eq!(project_clone_progress_summary("receiving", Some(42), Some("1.2 MiB"), false), "Recebendo objetos · 42% · 1.2 MiB");
    assert_eq!(project_clone_progress_summary("resolving", None, Some("x"), true), "Resolvendo deltas · Parado");
    assert_eq!(idle_compaction_mode_label("beforeCacheExpires"), Some("Antes do cache expirar (beta)"));
    assert_eq!(browser_import_failure_message("browserRunning"), Some("Feche o navegador antes, para o banco de cookies poder ser lido."));
    assert!(source_control_install_hint("gh").unwrap().contains("cli.github.com"));
}

#[test]
fn mensagens_da_politica_gerida() {
    let p = pol();
    assert_eq!(managed_updates_denial(Some(&p)).as_deref(), Some("Acme gerencia as atualizações do Rizoma."));
    assert_eq!(managed_updates_denial(None), None);
    assert_eq!(managed_runtime_mode_denial(Some(&p), RuntimeMode::FullAccess).as_deref(), Some("Acme limita as conversas a Aceitar edições."));
    assert_eq!(managed_runtime_mode_denial(Some(&p), RuntimeMode::ApprovalRequired), None);
    assert_eq!(managed_capability_denial(Some(&p), Capability::Connect).as_deref(), Some("A política de Acme não permite o T3 Connect."));
    assert!(managed_capability_denial(Some(&p), Capability::RemoteClients).is_some());
    assert_eq!(managed_capability_denial(Some(&p), Capability::WebhookTasks), None);
    assert!(managed_nightly_denied_message("Acme").contains("estáveis"));
}
