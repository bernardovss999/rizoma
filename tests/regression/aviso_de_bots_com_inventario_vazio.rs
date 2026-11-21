//! Regressão v0.1.5: sem inventário, "Modelos e ferramentas" dizia "Eles vêm do inventário de ." (data vazia).

use super::aviso_sem_bots;

#[test]
fn regressao_v015_aviso_de_bots_nao_mostra_inventario_vazio() {
    let sem = aviso_sem_bots("");
    assert!(!sem.contains("de ."), "data vazia no texto: {sem}");
    assert!(!sem.trim_end().ends_with(" ."), "frase terminando em espaço e ponto: {sem}");
    assert!(sem.starts_with("Não li os bots do OpenBot agora."), "{sem}");
    assert_eq!(aviso_sem_bots("  "), sem, "só espaços conta como vazio");
    let com = aviso_sem_bots("17/11/2026");
    assert!(com.contains("inventário de 17/11/2026."), "com data, o texto continua dizendo de quando: {com}");
}
