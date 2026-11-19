// Em 19/11 o seletor mostrava "Claude Code · Padrão" em vez do plano (Claude Max) e "Padrão do CLI" como modelo da thread nova.
use crate::contas::{Account, Status, account_title, plan_from_credentials, with_saved_plan};
use crate::padroes::{Padroes, model_for};

fn padrao() -> Account {
    Account { id: "padrao".into(), name: "Padrão".into(), dir: String::new() }
}

#[test]
fn conta_padrao_aparece_com_o_plano_e_nunca_como_padrao() {
    let max = Status { logged_in: true, method: "claude.ai".into(), subscription: "max".into(), ..Default::default() };
    assert_eq!(account_title(&padrao(), Some(&max)), "Claude Max");
    assert!(!account_title(&padrao(), None).contains("Padrão"));
    let sett = Account { id: "sett".into(), name: "Sett".into(), dir: "C:/x".into() };
    assert_eq!(account_title(&sett, Some(&max)), "Sett · Claude Max");
}

#[test]
fn plano_vem_do_login_quando_o_auth_status_falha() {
    let raw = r#"{"claudeAiOauth":{"accessToken":"segredo","subscriptionType":"max","rateLimitTier":"default_claude_max_20x"}}"#;
    assert_eq!(plan_from_credentials(raw).as_deref(), Some("max"));
    let failed = Status { error: "Não rodei o Claude Code".into(), ..Default::default() };
    let status = with_saved_plan(failed, plan_from_credentials(raw));
    assert_eq!(account_title(&padrao(), Some(&status)), "Claude Max");
}

#[test]
fn thread_nova_usa_um_modelo_de_verdade_com_esforco_medio() {
    let models = vec!["opus".to_string(), "sonnet".to_string(), "haiku".to_string()];
    assert_eq!(model_for(None, None, &models).as_deref(), Some("opus"), "sem config do CLI, o primeiro modelo, não vazio");
    let p = Padroes::default();
    assert_eq!((p.mode.as_str(), p.access.as_str(), p.effort.as_str()), ("create", "full", "medium"));
}
