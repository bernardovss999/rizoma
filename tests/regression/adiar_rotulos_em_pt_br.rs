// T3 #39494 (`threadSnoozed.test.ts`, describe resolveSnoozePresets/pickSnoozePreset): o menu "Adiar" mostra rótulo
// e horário no idioma do app (pt-BR, 24 h, "seg. 18:00"), do mais cedo ao mais tarde, um por minuto de acordar.
use crate::contratos::adiar_presets::{Adiamento, Dia, PADRAO, Preset, dia_da_semana, escolher, resolver_todos};

/// Instante no relógio local (a base de `stamp_ms`), mês de 1 a 12.
fn local(ano: i64, mes: i64, dia: i64, hora: u64, minuto: u64) -> u64 {
    // Dias desde 1970-01-01 (algoritmo civil de Howard Hinnant).
    let (y, m) = if mes <= 2 { (ano - 1, mes + 9) } else { (ano, mes - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + dia - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let dias = (era * 146_097 + doe - 719_468) as u64;
    dias * 86_400_000 + hora * 3_600_000 + minuto * 60_000
}

fn menu(agora: u64, presets: &[Preset]) -> Vec<String> {
    resolver_todos(agora, presets).into_iter().map(|a: Adiamento| format!("{} {}", a.rotulo, a.quando)).collect()
}

const fn em(dia: Dia, hora: u8, minuto: u8) -> Preset {
    Preset::Em { dia, hora, minuto }
}
const SEGUNDA: Dia = Dia::Semana(1);
const SEXTA: Dia = Dia::Semana(5);

#[test]
fn dias_da_semana_do_calendario() {
    assert_eq!(dia_da_semana(local(2026, 4, 8, 20, 0)), 3, "quarta");
    assert_eq!(dia_da_semana(local(2026, 8, 30, 14, 0)), 0, "domingo");
    assert_eq!(dia_da_semana(local(2026, 11, 23, 9, 0)), 1, "segunda");
}

#[test]
fn presets_do_mais_cedo_ao_mais_tarde_e_nomeia_o_dia_quando_o_rotulo_nao_nomeia() {
    // Quarta, 20:00.
    let presets = [em(SEGUNDA, 18, 0), em(Dia::Amanha, 21, 0), Preset::Depois { minutos: 360 }, Preset::Depois { minutos: 180 }];
    assert_eq!(menu(local(2026, 4, 8, 20, 0), &presets), ["Em 3 horas 23:00", "Em 6 horas qui. 02:00", "Amanhã 21:00", "Na próxima semana seg. 18:00"]);
}

#[test]
fn dia_da_semana_abreviado_em_pt_br_com_relogio_de_24_horas() {
    let [p] = resolver_todos(local(2026, 4, 8, 20, 0), &[em(SEGUNDA, 18, 0)]).try_into().unwrap();
    assert_eq!(p.quando, "seg. 18:00");
}

#[test]
fn hoje_que_passou_some_e_o_dia_de_hoje_vai_para_a_semana_que_vem() {
    // Segunda, 18:30.
    let agora = local(2026, 4, 13, 18, 30);
    let presets = resolver_todos(agora, &[em(Dia::Hoje, 18, 0), em(SEGUNDA, 9, 0)]);
    assert_eq!(presets.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["at:monday:09:00"]);
    assert_eq!(presets[0].acorda_ms, local(2026, 4, 20, 9, 0));
}

#[test]
fn rotulo_segue_a_distancia_real_em_dias() {
    let theo = [em(Dia::Amanha, 21, 0), em(SEGUNDA, 18, 0), em(SEXTA, 17, 0)];
    // Domingo, 14:00.
    assert_eq!(menu(local(2026, 8, 30, 14, 0), &theo), ["Amanhã 18:00", "Amanhã 21:00", "Sexta-feira 17:00"]);
    // Sexta, 10:00: as 17:00 de sexta ficam a uma semana.
    assert_eq!(menu(local(2026, 9, 4, 10, 0), &theo), ["Amanhã 21:00", "Na próxima semana seg. 18:00", "Na próxima sexta 17:00"]);
}

#[test]
fn dois_presets_na_mesma_hora_viram_uma_linha() {
    // Domingo: "Amanhã 09:00" e "Na próxima semana 09:00" caem na mesma segunda.
    assert_eq!(menu(local(2026, 8, 30, 7, 1), &PADRAO), ["Em 1 hora 08:01", "Em 3 horas 10:01", "Hoje à noite 18:00", "Amanhã 09:00"]);
}

#[test]
fn duracao_e_hora_marcada_no_mesmo_minuto_sao_uma_linha() {
    let agora = local(2026, 4, 8, 15, 0) + 25_000;
    assert_eq!(menu(agora, &[Preset::Depois { minutos: 180 }, em(Dia::Hoje, 18, 0)]), ["Em 3 horas 18:00"]);
}

#[test]
fn duracao_comeca_na_hora_da_escolha_mesmo_fundida_com_hora_marcada() {
    let presets = [em(Dia::Hoje, 18, 30), Preset::Depois { minutos: 180 }];
    let mostrados = resolver_todos(local(2026, 4, 8, 15, 0), &presets);
    let escolhido = escolher(&mostrados, "after:180", local(2026, 4, 8, 15, 30), &presets).unwrap();
    assert_eq!(escolhido.acorda_ms, local(2026, 4, 8, 18, 30));
}

#[test]
fn hora_marcada_mantem_o_que_o_menu_mostrou_se_o_dia_virar() {
    // Domingo 23:59: "Amanhã" é segunda 09:00, mesmo se a escolha cair depois da meia-noite.
    let mostrados = resolver_todos(local(2026, 8, 30, 23, 59), &PADRAO);
    let escolhido = escolher(&mostrados, "at:tomorrow:09:00", local(2026, 8, 31, 0, 1), &PADRAO).unwrap();
    assert_eq!(escolhido.acorda_ms, local(2026, 8, 31, 9, 0));
    assert!(escolher(&mostrados, "nada", local(2026, 8, 31, 0, 1), &PADRAO).is_none());
}

#[test]
fn rotulos_de_hoje_pela_hora() {
    let agora = local(2026, 4, 8, 6, 0);
    assert_eq!(menu(agora, &[em(Dia::Hoje, 11, 0), em(Dia::Hoje, 14, 0), em(Dia::Hoje, 18, 0)]), ["Hoje de manhã 11:00", "Hoje à tarde 14:00", "Hoje à noite 18:00"]);
    assert_eq!(menu(agora, &[Preset::Depois { minutos: 45 }, Preset::Depois { minutos: 2 * 24 * 60 }])[0], "Em 45 minutos 06:45");
    assert_eq!(menu(agora, &[Preset::Depois { minutos: 2 * 24 * 60 }]), ["Em 2 dias sex. 06:00"]);
}
