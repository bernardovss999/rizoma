// O botão "Rolar até o fim" diz o que espera no fim: subagentes e mensagens na fila.
use super::resumo_ao_fim;

#[test]
fn resumo_junta_subagentes_e_fila_e_some_sem_nada() {
    assert_eq!(resumo_ao_fim(None, 0), None);
    assert_eq!(resumo_ao_fim(None, 2).as_deref(), Some("2 na fila"));
    assert_eq!(resumo_ao_fim(Some("Aguardando um subagente"), 0).as_deref(), Some("Aguardando um subagente"));
    assert_eq!(resumo_ao_fim(Some("Aguardando 3 subagentes"), 1).as_deref(), Some("Aguardando 3 subagentes · 1 na fila"));
}
