// Avisos de uso: registros malformados somam uma vez por fonte (maior contagem) e formatos de token/dia/hora ficam estáveis.
use crate::contratos::formato_uso::*;
use crate::contratos::uso_resumo::{UsageSource, UsageSourceFingerprint};

fn warn(n: u64) -> String {
    format!("{n} malformed or inconsistent usage record(s) were skipped; usage may be incomplete.")
}

fn source(count: u64) -> UsageSource {
    UsageSource {
        fingerprint: UsageSourceFingerprint {
            host_id: "demo-host".into(),
            provider: "codex".into(),
            resolved_home_path: "/demo/codex".into(),
            volume_id: "demo-volume".into(),
            physical_source_id: None,
        },
        status: "partial".into(),
        scanned_files: 1,
        skipped_files: 0,
        malformed_records: count,
        distinct_sessions: 1,
        message: Some(warn(count)),
        refreshing: None,
    }
}

#[test]
fn contagens_diferentes_viram_um_aviso() {
    let codex = source(1);
    let mut claude = source(11);
    claude.fingerprint.provider = "claude".into();
    claude.fingerprint.resolved_home_path = "/demo/claude".into();
    assert_eq!(usage_source_messages(&[codex, claude]), vec![warn(12)]);
}

#[test]
fn mesma_fonte_usa_a_maior_contagem_e_hosts_somam() {
    let a = source(1);
    let mut b = source(11);
    b.fingerprint.host_id = "other-demo-host".into();
    assert_eq!(usage_source_messages(&[a.clone(), a.clone(), b.clone(), b.clone()]), vec![warn(12)]);
    assert_eq!(usage_source_messages(&[a.clone(), a.clone()]), vec![warn(1)]);
    assert_eq!(usage_source_messages(&[a.clone(), source(11), a.clone()]), vec![warn(11)]);
    let mut other_machine = source(11);
    other_machine.fingerprint.volume_id = "other-demo-volume".into();
    assert_eq!(usage_source_messages(&[a, other_machine]), vec![warn(12)]);
}

#[test]
fn outros_diagnosticos_ficam_ao_lado_do_aviso() {
    let base = source(1);
    let read_failure = "2 transcript path(s) could not be read; usage may be incomplete.";
    let mut cursor = source(0);
    cursor.fingerprint.provider = "cursor".into();
    cursor.status = "ok".into();
    cursor.message = Some("Cursor history is limited to the last 30 days.".into());
    let mut with_failure = base.clone();
    with_failure.message = Some(format!("{read_failure} {}", warn(1)));
    let mut only_failure = base.clone();
    only_failure.malformed_records = 0;
    only_failure.message = Some(read_failure.into());
    assert_eq!(
        usage_source_messages(&[with_failure, only_failure, cursor]),
        vec![read_failure.to_string(), "Cursor history is limited to the last 30 days.".into(), warn(1)]
    );
}

#[test]
fn diretorio_ausente_com_malformados_entra_e_fonte_saudavel_nao() {
    let base = source(1);
    let mut missing = source(2);
    missing.fingerprint.host_id = "other-demo-host".into();
    missing.status = "missing".into();
    missing.message = Some(format!("No transcript directory on this environment. {}", warn(2)));
    assert_eq!(
        usage_source_messages(&[base, missing.clone(), missing]),
        vec!["No transcript directory on this environment.".to_string(), warn(3)]
    );
    let mut empty_missing = source(0);
    empty_missing.status = "missing".into();
    let mut ok = source(1);
    ok.status = "ok".into();
    assert!(usage_source_messages(&[empty_missing, ok]).is_empty());
    assert!(usage_source_messages(&[]).is_empty());
}

#[test]
fn token_sobe_de_unidade_quando_o_arredondamento_chega() {
    assert_eq!(format_tokens(999_999.0), "1M");
    assert_eq!(format_tokens(999_999_999.0), "1B");
    assert_eq!(format_tokens(-999_999.0), "-1M");
    assert_eq!(format_tokens(999.0), "999");
    assert_eq!(format_tokens(1_500.0), "1.50K");
    assert_eq!(format_tokens(2_000.0), "2K");
    assert_eq!(format_tokens(12_345.0), "12.3K");
    assert_eq!(format_tokens(123_456.0), "123K");
}

#[test]
fn numeros_porcentagem_e_dia() {
    assert_eq!(format_usd(1234.5), "$1,234.50");
    assert_eq!(format_usd(-0.004), "$0.00");
    assert_eq!(format_count(1234567.4), "1,234,567");
    assert_eq!(format_percent(0.00001, 1), "<0.1%");
    assert_eq!(format_percent(0.5, 1), "50.0%");
    assert_eq!(format_day_short("2026-11-22"), "Nov 22");
    assert_eq!(format_day_short("nada"), "nada");
    assert_eq!(enumerate_days("2026-02-27", "2026-03-02"), vec!["2026-02-27", "2026-02-28", "2026-03-01", "2026-03-02"]);
    assert!(enumerate_days("2026-03-02", "2026-02-27").is_empty());
}

#[test]
fn janela_horaria_alinha_ao_minuto_com_24_horas() {
    let now = parse_instant("2026-08-11T12:37:42.123Z").unwrap();
    let (since, until) = hour_window(now);
    assert_eq!(since, "2026-08-10T12:37:00.000Z");
    assert_eq!(until, "2026-08-11T12:37:00.000Z");
    assert_eq!(enumerate_hour_starts("2026-08-11T10:30:00.000Z", "2026-08-11T13:00:00.000Z").len(), 3);
    assert!(enumerate_hour_starts("2026-08-11T10:30:00Z", "2026-08-11T10:30:00Z").is_empty());
}
