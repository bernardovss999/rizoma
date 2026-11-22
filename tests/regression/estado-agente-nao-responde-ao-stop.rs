//! O Stop ficava mudo: sem "Parando…" e, depois de 10 s sem resposta, sem "Forçar parada".
use super::{linha_parada, PARADA_SEM_RESPOSTA_MS};

#[test]
fn parando_antes_do_prazo_e_forcar_depois() {
    let cedo = linha_parada(PARADA_SEM_RESPOSTA_MS - 1, false, true);
    assert_eq!(cedo.titulo, "Parando…");
    assert!(cedo.acao.is_none());
    let tarde = linha_parada(PARADA_SEM_RESPOSTA_MS, false, true);
    assert_eq!(tarde.titulo, "Agente não responde ao Stop");
    assert_eq!(tarde.acao, Some("Forçar parada"));
    assert!(tarde.detalhe.is_some());
    let sem_poder = linha_parada(PARADA_SEM_RESPOSTA_MS + 5_000, false, false);
    assert_eq!(sem_poder.titulo, "Parando…");
    let forcando = linha_parada(PARADA_SEM_RESPOSTA_MS + 1, true, true);
    assert_eq!(forcando.acao, Some("Forçando parada…"));
    assert!(forcando.ocupada);
}
