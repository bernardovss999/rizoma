// Horas de uso por fuso: hora repetida na volta do verão leva a sigla, janela de 24 h alinhada ao minuto, fuso desconhecido cai para UTC (porte do usageFormat.test.ts).
use crate::contratos::formato_uso::parse_instant;
use crate::contratos::fuso_uso::*;

fn fuso(nome: &str) -> Fuso {
    Fuso::por_nome(nome).unwrap()
}

#[test]
fn fusos_pedidos_ficam_separados_em_chamadas_repetidas() {
    let instante = "2026-08-11T12:37:00.000Z";
    let esperado = [("UTC", "12 PM"), ("America/New_York", "8 AM"), ("Asia/Kathmandu", "6 PM"), ("UTC", "12 PM")];
    for (zona, hora) in esperado {
        assert_eq!(format_hour_short(instante, Some(&fuso(zona)), true, None), hora, "{zona}");
    }
    assert!(Fuso::por_nome("Etc/Unknown").is_err());
    assert_eq!(format_hour_short("invalid", Some(&fuso("UTC")), true, None), "invalid");
}

#[test]
fn hora_repetida_na_volta_do_horario_de_verao_leva_sigla() {
    let ny = fuso("America/New_York");
    assert_eq!(format_hour_short("2026-11-01T05:37:00.000Z", Some(&ny), true, None), "1 AM EDT");
    assert_eq!(format_hour_short("2026-11-01T06:37:00.000Z", Some(&ny), true, None), "1 AM EST");
    assert_eq!(format_hour_short("2026-11-01T05:37:00.000Z", Some(&ny), false, None), "01:00 EDT");
    assert_eq!(format_hour_short("2026-11-01T06:37:00.000Z", Some(&ny), false, None), "01:00 EST");
    // Fora da transição, sem sigla.
    assert_eq!(format_hour_short("2026-11-01T08:37:00.000Z", Some(&ny), true, None), "3 AM");
    // Europa: a volta é no último domingo de outubro, à 01h UTC.
    let paris = fuso("Europe/Paris");
    assert_eq!(format_hour_short("2026-10-25T00:30:00.000Z", Some(&paris), false, None), "02:00 GMT+2");
    assert_eq!(format_hour_short("2026-10-25T01:30:00.000Z", Some(&paris), false, None), "02:00 GMT+1");
}

#[test]
fn janela_de_24_horas_alinhada_ao_minuto() {
    let agora = parse_instant("2026-08-11T12:37:42.123Z").unwrap();
    let janela = make_window(1, agora, UsageResolution::Hour, "UTC");
    assert_eq!(janela.resolution, UsageResolution::Hour);
    assert_eq!(janela.since_time.as_deref(), Some("2026-08-10T12:37:00.000Z"));
    assert_eq!(janela.until_time.as_deref(), Some("2026-08-11T12:37:00.000Z"));
    assert_eq!(janela.to_json()["sinceTime"], "2026-08-10T12:37:00.000Z");
}

#[test]
fn fuso_resolvido_desconhecido_cai_para_utc() {
    let agora = parse_instant("2026-08-11T12:37:42.123Z").unwrap();
    assert_eq!(make_window(1, agora, UsageResolution::Hour, "Etc/Unknown").time_zone, "UTC");
    assert_eq!(make_window(30, agora, UsageResolution::Day, "Etc/Unknown").time_zone, "UTC");
}

#[test]
fn janela_de_dias_conta_dias_de_calendario_no_fuso() {
    // 02:00 UTC de 11/08 ainda é 10/08 em São Paulo.
    let agora = parse_instant("2026-08-11T02:00:00.000Z").unwrap();
    let j = make_window(30, agora, UsageResolution::Day, "America/Sao_Paulo");
    assert_eq!((j.since_day.as_str(), j.until_day.as_str()), ("2026-07-12", "2026-08-10"));
    assert_eq!(j.to_json().get("sinceTime"), None);
    // Atravessa a mudança de horário sem perder dia.
    let agora = parse_instant("2026-03-10T15:00:00.000Z").unwrap();
    let j = make_window(7, agora, UsageResolution::Day, "America/New_York");
    assert_eq!((j.since_day.as_str(), j.until_day.as_str()), ("2026-03-04", "2026-03-10"));
}

#[test]
fn hora_relativa_diz_hoje_ontem_ou_a_data() {
    let ref_ = "2026-08-11T12:00:00.000Z";
    let utc = fuso("UTC");
    assert_eq!(format_relative_hour_short("2026-08-11T09:00:00.000Z", ref_, Some(&utc), true, None), "9 AM today");
    assert_eq!(format_relative_hour_short("2026-08-10T21:00:00.000Z", ref_, Some(&utc), true, None), "9 PM yesterday");
    assert_eq!(format_relative_hour_short("2026-08-09T21:00:00.000Z", ref_, Some(&utc), true, None), "Aug 9, 9 PM");
    assert_eq!(format_relative_hour_short("2026-08-11T09:00:00.000Z", ref_, Some(&utc), false, Some("pt-BR")), "09:00 hoje");
    assert_eq!(format_relative_hour_short("2026-08-09T21:00:00.000Z", ref_, Some(&utc), false, Some("pt-BR")), "9 de ago., 21:00");
    // Referência inválida: data e hora.
    assert_eq!(format_relative_hour_short("2026-08-11T09:00:00.000Z", "x", Some(&utc), true, None), "Aug 11, 9 AM");
    // O dia de calendário é o do fuso: 01h UTC de 11/08 é ontem em Nova York? Não: é 21h de 10/08 lá, e a referência 12h UTC é 08h de 11/08.
    let ny = fuso("America/New_York");
    assert_eq!(format_relative_hour_short("2026-08-11T01:00:00.000Z", ref_, Some(&ny), true, None), "9 PM yesterday");
}

#[test]
fn descompasso_de_contrato_de_uso() {
    assert_eq!(
        format_usage_contract_mismatch("Laptop", DirecaoDescompasso::ServerBehind),
        "Laptop runs an older server version and is excluded from totals."
    );
    assert_eq!(
        format_usage_contract_mismatch("Laptop", DirecaoDescompasso::ClientBehind),
        "This client is older than the server on Laptop; its usage is excluded from totals."
    );
}
