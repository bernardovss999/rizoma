// Política gerida no cliente (primeira negação, travas de instância, aviso de dados de uso) e releitura dos limites de uso.
use crate::contratos::politica_e_uso_estado::*;
use crate::contratos::politica_gerida::PolicySummary;

fn pol(org: &str) -> PolicySummary {
    PolicySummary {
        organization: org.into(),
        locked_settings: vec![],
        max_runtime_mode: None,
        clients: None,
        connect: None,
        webhook_tasks: None,
        browser_cookie_import: None,
        preview_tunnel: None,
        allowed_drivers: None,
        updates_off: false,
    }
}

#[test]
fn primeira_negacao_entre_alvos() {
    let (a, b) = (pol("Acme"), pol("Beta"));
    let nega = |p: Option<&PolicySummary>| p.filter(|p| p.organization != "Acme").map(|p| format!("{} recusa", p.organization));
    assert_eq!(first_managed_denial([None, Some(&a), Some(&b)], nega), Some("Beta recusa".into()));
    assert_eq!(first_managed_denial([None, Some(&a)], nega), None);
}

#[test]
fn travas_das_instancias_do_driver() {
    let c: Vec<String> = ["config.model", "config.effort", "environment.OPENAI_KEY", "outro"].iter().map(|s| s.to_string()).collect();
    let t = managed_instance_locks("Acme", Some(&c)).unwrap();
    assert_eq!(t.config_keys.into_iter().collect::<Vec<_>>(), ["effort", "model"]);
    assert_eq!(t.environment_names.into_iter().collect::<Vec<_>>(), ["OPENAI_KEY"]);
    assert!(!t.whole_environment);
    assert_eq!(t.reason, "Gerido por Acme.");
    assert!(managed_instance_locks("Acme", Some(&["environment".to_string()])).unwrap().whole_environment);
    assert_eq!(managed_instance_locks("Acme", Some(&[])), None);
    assert_eq!(managed_instance_locks("Acme", None), None);
    assert_eq!(managed_telemetry_off_message("Acme", Some(false)).as_deref(), Some("Acme desligou os dados de uso anônimos."));
    assert_eq!(managed_telemetry_off_message("Acme", None), None);
}

#[test]
fn releitura_dos_limites_de_uso() {
    let p = PedidoResumoUso { janela: "7d".into(), model_filter: None };
    assert_eq!(usage_summary_input(&p, None), p);
    assert_eq!(usage_summary_input(&p, Some("opus")).model_filter.as_deref(), Some("opus"));
    let mut r = ReleituraLimites::default();
    assert_eq!(r.pedir("local", 0, true), Releitura::Comecar);
    assert_eq!(r.pedir("local", 1, true), Releitura::Pular);
    assert_eq!(r.pedir("local", 1, false), Releitura::EsperarAtual);
    r.terminar("local", 1_000);
    assert_eq!(r.pedir("local", 1_000 + 299_999, true), Releitura::Pular, "automática espera 5 min");
    assert_eq!(r.pedir("local", 2_000, false), Releitura::Comecar, "manual não espera");
    r.terminar("local", 2_000);
    assert_eq!(r.pedir("local", 2_000 + 300_000, true), Releitura::Comecar);
}
