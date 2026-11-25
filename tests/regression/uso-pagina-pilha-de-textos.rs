// Bug original (v0.2.0): a aba Uso era uma pilha de textos (atividades, conta, cartões de assinatura, bots do OpenBot) sem total, gráfico, tabela nem limite legível; agora segue o UsagePage do T3.
use super::*;
use crate::ledger::{Prices, Row, Tokens};
use std::collections::HashSet;

fn linha(dia: &str, provedor: &str, modelo: &str, host: &str, entrada: u64, saida: u64) -> Row {
    Row {
        day: dia.into(),
        host: host.into(),
        account: "Principal".into(),
        provider: provedor.into(),
        model: modelo.into(),
        surface: "sdk-cli".into(),
        tokens: Tokens { uncached: entrada, output: saida, requests: 1, ..Default::default() },
    }
}

#[test]
fn resumo_tem_todos_os_dias_do_periodo_mesmo_vazios() {
    let rows = vec![linha("2026-11-25", "claude", "claude-opus", "pc", 100, 10), linha("2026-11-20", "codex", "gpt-5", "pc", 50, 5)];
    let r = resumir(&rows, "2026-11-25", 7, "", &HashSet::new(), &Prices::default());
    assert_eq!(r.dias.len(), 7);
    assert_eq!(r.dias.first().unwrap().0, "2026-11-19");
    assert_eq!(r.dias.last().unwrap().0, "2026-11-25");
    assert_eq!(r.total.total(), 165);
    assert_eq!(r.provedores.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["codex", "claude"], "ordem fixa do T3");
    assert!(r.dias.iter().find(|(d, _)| d == "2026-11-22").unwrap().1.is_empty());
}

#[test]
fn resumo_respeita_periodo_maquina_e_provedores_ocultos() {
    let rows = vec![
        linha("2026-11-25", "claude", "claude-opus", "pc", 100, 10),
        linha("2026-11-25", "codex", "gpt-5", "notebook", 50, 5),
        linha("2026-10-01", "claude", "claude-opus", "pc", 999, 999),
    ];
    let ocultos: HashSet<String> = ["codex".to_string()].into_iter().collect();
    let r = resumir(&rows, "2026-11-25", 30, "", &ocultos, &Prices::default());
    assert_eq!(r.total.total(), 110, "fora do período e provedor oculto não somam");
    let r = resumir(&rows, "2026-11-25", 30, "notebook", &HashSet::new(), &Prices::default());
    assert_eq!(r.total.total(), 55);
    assert_eq!(r.modelos.len(), 1);
    assert_eq!(r.modelos[0].custo, None, "sem tabela de preços, o modelo fica sem preço");
    assert_eq!(r.sem_preco, 55);
}

#[test]
fn eixo_do_grafico_arredonda_para_cima() {
    assert_eq!(escala_bonita(0.0), 1.0);
    assert_eq!(escala_bonita(7.0), 10.0);
    assert_eq!(escala_bonita(130.0), 200.0);
    assert_eq!(escala_bonita(2_100_000.0), 2_500_000.0);
}

#[test]
fn dia_curto_e_instante_local_do_codex() {
    assert_eq!(dia_curto("2026-11-25"), "25/11");
    let a = instante_local("25/11/2026 14:00").expect("formato do leitor do Codex");
    let b = instante_local("25/11/2026 15:30").unwrap();
    assert_eq!(b - a, 5400);
    assert_eq!(instante_local(""), None);
}

#[test]
fn eixo_com_rotulos_redondos() {
    // Bug visto na prévia: o eixo de US$ 500 em três faixas dava "US$ 166,67" e "US$ 333,33".
    assert_eq!(divisoes_do_eixo(500.0), 5);
    assert_eq!(divisoes_do_eixo(200.0), 4);
    assert_eq!(divisoes_do_eixo(250.0), 5);
    for teto in [1.0, 2.0, 2.5, 5.0, 10.0, 200.0, 500.0, 2_500_000.0] {
        let passo = teto / divisoes_do_eixo(teto) as f64;
        let m = passo / 10f64.powf(passo.log10().floor());
        assert!([1.0, 2.0, 2.5, 5.0].iter().any(|n| (m - n).abs() < 1e-6), "passo {passo} de {teto} não é redondo");
    }
}
