// Bug: `Cron::canonical` virava `*` um campo de dia restrito que cobria tudo, e a regra OU (dia do mês ou semana) virava outra.
use crate::rotinas::calendario::{DIA_MS, days_from_civil};
use crate::rotinas::cron::Cron;
use crate::rotinas::{Gatilho, Motor, Rotina};

const BRT: i64 = -3 * 3600;

/// 9h da manhã em Brasília.
fn as_9h(y: i64, m: u32, d: u32) -> i64 {
    days_from_civil(y, m, d) * DIA_MS + 12 * 3_600_000
}

#[test]
fn forma_canonica_tem_o_mesmo_sentido() {
    for expressao in ["0 9 1 * 0-6", "0 9 1 * 0-7", "0 9 1 * sun-sat", "0 9 1-31 * 1-5", "0 9 */1 * 1", "0 9 15 * */1", "0 9 1-31 * *", "0 9 * * 0-6", "0 9 1-31 * 0-6"] {
        let original = Cron::parse(expressao).unwrap();
        let canonica = original.canonical();
        let relida = Cron::parse(&canonica).unwrap();
        let mut agora = as_9h(2026, 11, 25) + 1;
        for _ in 0..70 {
            let esperado = original.next_after(agora, BRT);
            assert_eq!(relida.next_after(agora, BRT), esperado, "{expressao} virou {canonica}");
            agora = esperado.unwrap();
        }
        assert_eq!(relida.canonical(), canonica, "gravar de novo não muda");
    }
}

#[test]
fn rotina_salva_continua_rodando_todo_dia() {
    let dir = std::env::temp_dir().join(format!("rizoma-cron-canonico-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    // Quarta, 25/11/2026, logo depois das 9h.
    let agora = as_9h(2026, 11, 25) + 60_000;
    let mut m = Motor::abrir_com(&dir, Box::new(|_| BRT), agora);
    let rotina = Rotina { id: "a".into(), ativa: true, instrucoes: "revise".into(), projeto: Some("p".into()), gatilho: Gatilho::Cron { expressao: "0 9 1 * 0-6".into() }, ..Default::default() };
    m.salvar_em(rotina, agora).unwrap();
    assert_eq!(m.proxima("a", agora), Some(as_9h(2026, 11, 26)), "salva como {:?}", m.rotinas()[0].gatilho);
    let _ = std::fs::remove_dir_all(&dir);
}
