//! Tradução do Cursor (`provider-cursor`): seleção de modelo e falha de transporte.

use serde_json::Value;

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn selecao_preenche_catalogo_e_deixa_fast_desligado() {
        let padroes = [("effort", "high"), ("fastMode", "true")];
        let s = selecao_de_modelo("grok-4.5", &[], &padroes);
        assert_eq!(s.id, "grok-4.5");
        assert_eq!(s.parametros, vec![
            Parametro { id: "effort".into(), valor: "high".into() },
            Parametro { id: "fast".into(), valor: "false".into() },
        ]);
    }

    #[test]
    fn selecao_mantem_opcoes_explicitas() {
        let s = selecao_com_booleanos(
            "grok-4.5",
            &[("effort", serde_json::json!("low")), ("fastMode", serde_json::json!(true))],
            &[("effort", "high"), ("fastMode", "false")],
        );
        assert_eq!(s.parametros, vec![
            Parametro { id: "effort".into(), valor: "low".into() },
            Parametro { id: "fast".into(), valor: "true".into() },
        ]);
    }

    #[test]
    fn modelo_fora_do_catalogo_nao_manda_parametro() {
        let s = selecao_de_modelo("auto", &[], &[]);
        assert_eq!(s, SelecaoModelo { id: "default".into(), parametros: vec![] });
    }

    #[test]
    fn janela_em_tokens() {
        assert_eq!(janela_de_contexto("200k"), Some(200_000));
        assert_eq!(janela_de_contexto("1m"), Some(1_000_000));
        assert_eq!(janela_de_contexto("grande"), None);
    }

    fn falha_de(pedacos: &[&str]) -> Option<String> {
        let mut r = FalhaDeTransporte::default();
        for p in pedacos { r.empurra(p); }
        r.falha()
    }

    #[test]
    fn reconhece_diagnostico_terminal() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        assert_eq!(falha_de(&[diag]).as_deref(), Some(diag));
        let letras: Vec<String> = diag.chars().map(|c| c.to_string()).collect();
        let refs: Vec<&str> = letras.iter().map(|s| s.as_str()).collect();
        assert_eq!(falha_de(&refs).as_deref(), Some(diag));
        assert_eq!(falha_de(&["Error: ConnectError: [unavailable] transport closed"]).as_deref(), Some("Error: ConnectError: [unavailable] transport closed"));
    }

    #[test]
    fn reconhece_falha_com_stack() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        assert_eq!(falha_de(&["\n", diag, "\n    at send (cli.js:1:2)\n\n"]).as_deref(), Some(diag));
    }

    #[test]
    fn prosa_e_erro_interno_nao_sao_transporte() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        assert!(falha_de(&[&format!("The error was {diag}")]).is_none());
        assert!(falha_de(&["Error: ConnectError: [unauthenticated] sign in"]).is_none());
        assert!(falha_de(&["Error: RetriableError: [internal] Failed to run step, exceeded max retries"]).is_none());
    }

    #[test]
    fn linha_longa_desqualifica() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        let longo = "x".repeat(100_000);
        assert!(falha_de(&["```\n", &longo, "\n", diag]).is_none());
        assert!(falha_de(&[&longo, "\n", diag]).is_none());
    }

    #[test]
    fn saida_nova_apaga_a_falha_anterior() {
        let diag = "Error: RetriableError: WritableIterable is closed";
        let mut r = FalhaDeTransporte::default();
        r.empurra(diag);
        assert_eq!(r.falha().as_deref(), Some(diag));
        r.empurra("\nRecovered successfully.");
        assert!(r.falha().is_none());
    }
}
