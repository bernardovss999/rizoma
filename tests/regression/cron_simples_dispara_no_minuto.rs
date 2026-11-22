use crate::agenda::{Agendado, Cron, Vencimento};

// Cron simples não existia: "0 9 * * 1-5" tem de vencer na segunda às 9h e não no domingo.
#[test]
fn cron_de_dia_util_as_nove_dispara_so_nesse_minuto() {
    let mut item = Agendado {
        id: "c1".into(),
        thread: "t1".into(),
        prompt: "revise".into(),
        enabled: true,
        cron: "0 9 * * 1-5".into(),
        ..Agendado::default()
    };
    const BRT: i64 = -3 * 3600;
    // 2026-11-19 07:00 BRT é quinta. Segunda 23/11 09:00 BRT = essa âncora + 4 dias + 2 h.
    const QUI_7H_BRT: i64 = 1_795_082_400_000;
    let segunda_9h = QUI_7H_BRT + 4 * 86_400_000 + 2 * 3_600_000;
    let sexta_9h = segunda_9h - 3 * 86_400_000;
    let domingo_9h = segunda_9h - 86_400_000;
    assert_eq!(Cron::parse("0 9 * * 1-5").unwrap().canonical(), "0 9 * * 1-5");
    item.last_ms = sexta_9h;
    assert!(matches!(item.check(segunda_9h - 60_000, BRT), Vencimento::Nada));
    assert!(matches!(item.check(domingo_9h, BRT), Vencimento::Nada));
    assert!(matches!(item.check(segunda_9h, BRT), Vencimento::Rodar { .. }));
    item.last_ms = segunda_9h;
    assert_eq!(item.next_run(segunda_9h, BRT), Some(segunda_9h + 86_400_000));
    assert!(Cron::parse("60 9 * * *").is_err());
    assert!(Cron::parse("0 9 1 * 1").is_ok(), "dia do mês ou dia da semana");
}

#[test]
fn passo_de_quinze_minutos() {
    let cron = Cron::parse("*/15 * * * *").unwrap();
    assert_eq!(cron.canonical(), "*/15 * * * *");
    let at = 1_795_082_400_000_i64; // minuto cheio
    let next = cron.next_after(at, 0).unwrap();
    assert_eq!(next - at, 15 * 60_000);
}
