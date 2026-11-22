// Porte de useLiveRefresh, useEnvironmentDisconnectDelay e useCommitOnBlur (testes de navegador do T3): releitura com piso de 10 s e ócio de 6 min, atraso que recomeça a cada troca de ambiente e campo que não atropela mudança de fora.
use crate::contratos::ganchos_tempo::*;

#[test]
fn reler_ao_mostrar_le_a_cada_volta_fora_do_piso() {
    let mut r = ReleituraViva::default();
    let t0 = 1_000_000;
    assert!(r.habilitar("show", t0, None, true, true));
    r.desabilitar("show");
    assert!(!r.habilitar("show", t0 + PISO_MS - 1, None, true, true));
    r.desabilitar("show");
    assert!(r.habilitar("show", t0 + PISO_MS, None, true, true));
}

#[test]
fn sem_intervalo_nunca_le_por_temporizador() {
    let mut r = ReleituraViva::default();
    let t0 = 1_000_000;
    assert!(!r.habilitar("periodic", t0, Some(60_000), false, true), "tela nunca lida não relê ao chegar");
    assert!(!r.habilitar("untimed", t0, None, false, true));
    let lidas = r.avancar(t0 + 330_000, true);
    assert_eq!(lidas.iter().filter(|t| *t == "periodic").count(), 5);
    assert!(!lidas.iter().any(|t| t == "untimed"));
}

#[test]
fn parado_ha_seis_minutos_nao_le_e_volta_ao_mexer() {
    let mut r = ReleituraViva::default();
    r.habilitar("v", 0, Some(60_000), false, true);
    assert_eq!(r.avancar(OCIOSO_APOS_MS + 60_000, true).len(), 5, "depois do ócio o temporizador não lê");
    let antes = OCIOSO_APOS_MS + 120_000;
    assert!(!r.ao_chegar("v", antes, true), "ainda ocioso");
    r.interagiu(antes);
    assert!(r.ao_chegar("v", antes + 1, true));
    assert!(!r.ao_chegar("v", antes + 2, false), "invisível não lê");
}

#[test]
fn atraso_de_desconexao_recomeca_a_cada_troca() {
    let mut a = AmbienteParado::default();
    assert!(!a.observar(Some("env-1"), 0, ESPERA_DESCONECTADO_MS));
    assert!(!a.observar(Some("env-1"), 19_999, ESPERA_DESCONECTADO_MS));
    assert!(!a.observar(Some("env-2"), 19_999, ESPERA_DESCONECTADO_MS));
    assert!(!a.observar(Some("env-1"), 20_000, ESPERA_DESCONECTADO_MS), "voltar ao mesmo id recomeça");
    assert!(a.observar(Some("env-1"), 40_000, ESPERA_DESCONECTADO_MS));
    assert!(!a.observar(None, 90_000, ESPERA_DESCONECTADO_MS));
}

#[test]
fn campo_que_grava_ao_sair() {
    // Mudança de fora durante o foco num campo intocado fica.
    let mut c = RascunhoAoSair::default();
    c.focar("~/");
    assert_eq!(c.sair("/projects"), None);

    // Edição salva, refoco antes de chegar a cópia do servidor: não regrava o valor antigo.
    let mut c = RascunhoAoSair::default();
    c.focar("~/");
    c.mudar("~/", "/projects", None);
    assert_eq!(c.mostrado("~/"), "/projects");
    assert_eq!(c.sair("~/").as_deref(), Some("/projects"));
    c.focar("~/");
    assert_eq!(c.sair("/projects"), None);

    // Cada mudança é normalizada contra o rascunho anterior.
    let colar = |anterior: &str, novo: &str| novo.strip_prefix(anterior).filter(|r| r.starts_with('/')).map(|r| r.trim_start_matches('/').to_owned()).map(|r| format!("/{r}")).unwrap_or_else(|| novo.to_owned());
    let mut c = RascunhoAoSair::default();
    c.focar("/mnt/old/");
    c.mudar("/mnt/old/", "/mnt/old//mnt/new", Some(&colar));
    assert_eq!(c.sair("/mnt/old/").as_deref(), Some("/mnt/new"));
}
