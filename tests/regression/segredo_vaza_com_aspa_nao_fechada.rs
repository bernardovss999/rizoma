// Bug: valor de credencial sem a aspa de fechamento (mensagem cortada) saía em texto puro depois do [REDACTED].
use crate::provedores::nucleo::falha_do_provedor;

#[test]
fn valor_com_aspa_aberta_e_redigido_ate_o_fim_da_linha() {
    for (mensagem, segredo) in [
        (r#"{"password": "hunter2"#, "hunter2"),
        (r#"{'password': 'x7k9q"#, "x7k9q"),
        (r#"{"token":"sk-curto"#, "sk-curto"),
        (r#"falhou: {"api_key": "abc def ghi"#, "ghi"),
    ] {
        let falha = falha_do_provedor(Some(mensagem), Some(mensagem), "unknown", None);
        assert!(!falha.mensagem.contains(segredo), "{segredo} em {}", falha.mensagem);
        assert!(falha.mensagem.contains("[REDACTED]"), "{}", falha.mensagem);
        let codigo = falha.codigo.unwrap();
        assert!(!codigo.contains(segredo), "{segredo} em {codigo}");
    }
}

/// Linha cortada no meio do valor: a aspa que aparece depois abre outra coisa, não fecha o segredo.
#[test]
fn aspa_de_outra_linha_nao_fecha_o_valor() {
    for mensagem in [
        "{\"password\": \"hunter2\nstack: {\"client_secret\": \"outro9",
        "{\"password\": \"hunter2\nstack: {\"client_secret\": \"outro9\"}",
    ] {
        let falha = falha_do_provedor(Some(mensagem), None, "unknown", None);
        for segredo in ["hunter2", "outro9"] {
            assert!(!falha.mensagem.contains(segredo), "{segredo} em {}", falha.mensagem);
        }
    }
}

#[test]
fn valor_fechado_mantem_o_resto_da_mensagem() {
    let falha = falha_do_provedor(Some("{\"password\": \"hunter2\", \"erro\": \"recusado\"}"), None, "unknown", None);
    assert_eq!(falha.mensagem, "{\"password\": \"[REDACTED]\", \"erro\": \"recusado\"}");
}
