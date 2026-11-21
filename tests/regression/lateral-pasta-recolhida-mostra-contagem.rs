// Pasta de projeto recolhida na barra lateral não dizia quantas threads escondia (o T3 mostra a contagem).
use super::super::barra_logica::hidden_count;

#[test]
fn pasta_recolhida_conta_as_threads_escondidas() {
    assert_eq!(hidden_count(true, 3), Some(3));
    assert_eq!(hidden_count(false, 3), None, "aberta: as threads já aparecem");
    assert_eq!(hidden_count(true, 0), None, "sem threads: nada a contar");
}
