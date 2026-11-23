// Anúncio de conversa em segundo plano não diz "Concluída" quando a parada foi pedida ou um subagente ainda roda (T3 #40585).
use crate::t3::eventos_da_conversa::{proximo_anuncio, FotoFundo, StatusRun};
use crate::t3::paridade_b::anuncio_quieto::status_para_anuncio;
use std::collections::HashMap;

fn foto(status: Option<StatusRun>) -> FotoFundo {
    FotoFundo { chave: "t".into(), titulo: "Refatorar".into(), pedido: None, pedido_id: None, run_id: Some("3".into()), run_status: status, active_run_id: None, adiada: false }
}

fn fala(status: Option<StatusRun>) -> Option<String> {
    let mut rodando = foto(None);
    rodando.run_id = Some("3".into());
    rodando.active_run_id = Some("3".into());
    let (memoria, _) = proximo_anuncio(&HashMap::new(), &[rodando], Some("outra"));
    proximo_anuncio(&memoria, &[foto(status)], Some("outra")).1
}

#[test]
fn concluida_normal_e_anunciada() {
    assert_eq!(fala(status_para_anuncio(Some(StatusRun::Concluida), false, false)).as_deref(), Some("Concluída: Refatorar"));
}

#[test]
fn parada_pedida_ou_fundo_pendente_ficam_quietos() {
    assert_eq!(fala(status_para_anuncio(Some(StatusRun::Concluida), true, false)), None);
    assert_eq!(fala(status_para_anuncio(Some(StatusRun::Concluida), false, true)), None);
}

#[test]
fn falha_continua_anunciada() {
    assert_eq!(status_para_anuncio(Some(StatusRun::Falhou), true, true), Some(StatusRun::Falhou));
}
