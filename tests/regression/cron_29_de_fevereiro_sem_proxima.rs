// Bug: a busca do cron parava em 400 dias e `0 9 29 2 *` aparecia sem próxima execução.
use crate::rotinas::calendario::{DIA_MS, days_from_civil};
use crate::rotinas::cron::Cron;

const BRT: i64 = -3 * 3600;

/// 9h da manhã em Brasília.
fn as_9h(y: i64, m: u32, d: u32) -> i64 {
    days_from_civil(y, m, d) * DIA_MS + 12 * 3_600_000
}

#[test]
fn proxima_e_ultima_de_29_de_fevereiro() {
    let c = Cron::parse("0 9 29 2 *").unwrap();
    assert_eq!(c.next_after(as_9h(2026, 11, 26), BRT), Some(as_9h(2028, 2, 29)));
    assert_eq!(c.last_at(as_9h(2026, 11, 26), BRT), Some(as_9h(2024, 2, 29)));
}

/// O maior intervalo do calendário gregoriano: 2100 não é bissexto.
#[test]
fn atravessa_os_oito_anos_sem_29_de_fevereiro() {
    let c = Cron::parse("0 9 29 2 *").unwrap();
    assert_eq!(c.next_after(as_9h(2096, 2, 29), BRT), Some(as_9h(2104, 2, 29)));
    assert_eq!(c.last_at(as_9h(2104, 2, 29) - 1, BRT), Some(as_9h(2096, 2, 29)));
}

#[test]
fn data_que_nao_existe_continua_sem_execucao() {
    for expressao in ["0 9 30 2 *", "0 9 31 4 *"] {
        let c = Cron::parse(expressao).unwrap();
        assert_eq!(c.next_after(as_9h(2026, 11, 26), BRT), None, "{expressao}");
        assert_eq!(c.last_at(as_9h(2026, 11, 26), BRT), None, "{expressao}");
    }
}
