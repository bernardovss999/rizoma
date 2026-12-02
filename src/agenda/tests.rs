//! Testes de `agenda`.

use super::*;

const BRT: i64 = -3 * 3600;
/// 2026-11-19 (quinta) 10:00 UTC = 07:00 em Brasília.
const QUI_7H_BRT: i64 = 1_795_082_400_000;

fn diario(h: u8, m: u8) -> Agendado {
    Agendado { id: "a1".into(), thread: "t1".into(), prompt: "rode os testes".into(), hour: h, minute: m, enabled: true, ..Default::default() }
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-agenda-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn diario_vence_no_horario_local_uma_vez_por_dia() {
    let mut a = diario(7, 0);
    assert!(!due(&a, QUI_7H_BRT - 60_000, BRT), "06:59 ainda não");
    assert!(due(&a, QUI_7H_BRT, BRT), "07:00 vence");
    a.last_ms = QUI_7H_BRT;
    assert!(!due(&a, QUI_7H_BRT + 3_600_000, BRT), "já rodou hoje");
    assert!(due(&a, QUI_7H_BRT + DAY_MS, BRT), "amanhã vence de novo");
}

#[test]
fn horario_perdido_roda_ate_12h_depois_e_nao_depois_disso() {
    let a = diario(7, 0);
    assert!(due(&a, QUI_7H_BRT + 5 * 3_600_000, BRT));
    assert!(!due(&a, QUI_7H_BRT + 13 * 3_600_000, BRT));
}

#[test]
fn dias_uteis_pula_sabado_e_domingo() {
    let mut a = diario(7, 0);
    a.weekdays_only = true;
    assert!(due(&a, QUI_7H_BRT, BRT), "quinta");
    assert!(!due(&a, QUI_7H_BRT + 2 * DAY_MS, BRT), "sábado");
    assert!(!due(&a, QUI_7H_BRT + 3 * DAY_MS, BRT), "domingo");
    assert!(due(&a, QUI_7H_BRT + 4 * DAY_MS, BRT), "segunda");
}

#[test]
fn a_cada_n_minutos_e_desligado_e_pedido_vazio() {
    let mut a = diario(0, 0);
    a.every_minutes = 30;
    a.last_ms = QUI_7H_BRT;
    assert!(!due(&a, QUI_7H_BRT + 29 * 60_000, BRT));
    assert!(due(&a, QUI_7H_BRT + 30 * 60_000, BRT));
    a.enabled = false;
    assert!(!due(&a, QUI_7H_BRT + 60 * 60_000, BRT));
    let mut b = diario(7, 0);
    b.prompt = "  ".into();
    assert!(!due(&b, QUI_7H_BRT, BRT));
}

#[test]
fn argumentos_do_agendador_do_windows() {
    let mut a = diario(7, 5);
    let exe = Path::new(r"C:\Users\x\AppData\Local\Rizoma\desktop\Rizoma.exe");
    assert_eq!(
        schtasks_create(&a, exe),
        ["/Create", "/F", "/TN", r"Rizoma\a1", "/TR", r#""C:\Users\x\AppData\Local\Rizoma\desktop\Rizoma.exe" --agendado a1"#, "/SC", "DAILY", "/ST", "07:05"]
    );
    a.weekdays_only = true;
    assert!(schtasks_create(&a, exe).windows(4).any(|w| w == ["/SC", "WEEKLY", "/D", "MON,TUE,WED,THU,FRI"]));
    a.every_minutes = 90;
    assert!(schtasks_create(&a, exe).windows(4).any(|w| w == ["/SC", "MINUTE", "/MO", "90"]));
    assert_eq!(schtasks_delete("a1"), ["/Delete", "/F", "/TN", r"Rizoma\a1"]);
    assert_eq!(a.describe(), "a cada 90 min");
    let mut b = diario(9, 0);
    b.weekdays = vec![5, 1, 3];
    assert!(schtasks_create(&b, exe).windows(4).any(|w| w == ["/SC", "WEEKLY", "/D", "MON,WED,FRI"]));
}

#[test]
fn pendentes_do_windows_disparam_uma_vez_e_a_lista_e_gravada() {
    let dir = temp_dir("pend");
    let mut a = diario(23, 59);
    a.closed_too = true;
    save(&dir.join(FILE), &[a]).unwrap();
    mark_pending(&dir, "a1").unwrap();
    mark_pending(&dir, "a1").unwrap();
    mark_pending(&dir, "sumiu").unwrap();
    let fired = collect(&dir, QUI_7H_BRT, BRT);
    assert_eq!(fired, [("t1".to_owned(), "rode os testes".to_owned(), "a1".to_owned())]);
    assert!(collect(&dir, QUI_7H_BRT + 1000, BRT).is_empty(), "pendente já consumido");
    assert_eq!(load(&dir.join(FILE))[0].last_ms, QUI_7H_BRT);
    assert!(!app_alive(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dias_da_semana_escolhidos_e_proxima_execucao() {
    let mut a = diario(9, 0);
    a.weekdays = vec![1, 3, 5];
    a.last_ms = QUI_7H_BRT;
    assert_eq!(a.describe_at(BRT), "seg, qua, sex às 09:00");
    // Quinta 07:00 → próxima é sexta 09:00.
    assert_eq!(a.next_run(QUI_7H_BRT, BRT), Some(QUI_7H_BRT + DAY_MS + 2 * 3_600_000));
    assert!(!due(&a, QUI_7H_BRT + 2 * 3_600_000, BRT), "quinta não está na lista");
    assert!(due(&a, QUI_7H_BRT + DAY_MS + 2 * 3_600_000, BRT), "sexta 09:00");
    // Sexta depois das 9 já tratada → segunda 09:00.
    a.last_ms = QUI_7H_BRT + DAY_MS + 2 * 3_600_000;
    assert_eq!(a.next_run(QUI_7H_BRT + DAY_MS + 3 * 3_600_000, BRT), Some(QUI_7H_BRT + 4 * DAY_MS + 2 * 3_600_000));
    a.enabled = false;
    assert_eq!(a.next_run(QUI_7H_BRT, BRT), None, "pausada não tem próxima");
}

#[test]
fn intervalo_proxima_e_data_unica_roda_uma_vez() {
    let mut a = diario(0, 0);
    a.every_minutes = 120;
    a.last_ms = QUI_7H_BRT;
    assert_eq!(a.next_run(QUI_7H_BRT + 60_000, BRT), Some(QUI_7H_BRT + 2 * 3_600_000));
    assert_eq!(a.describe_at(BRT), "a cada 2 h");
    let mut b = diario(0, 0);
    b.once_ms = QUI_7H_BRT + 3_600_000;
    b.last_ms = QUI_7H_BRT - 1000;
    assert_eq!(b.describe_at(BRT), "uma vez, 19/11/2026 às 08:00");
    assert!(!due(&b, QUI_7H_BRT, BRT));
    assert_eq!(b.next_run(QUI_7H_BRT, BRT), Some(QUI_7H_BRT + 3_600_000));
    assert!(due(&b, QUI_7H_BRT + 3_600_000, BRT));
    b.last_ms = QUI_7H_BRT + 3_600_000;
    assert!(!due(&b, QUI_7H_BRT + 2 * 3_600_000, BRT), "não repete");
    assert_eq!(b.next_run(QUI_7H_BRT + 2 * 3_600_000, BRT), None);
}

#[test]
fn perdida_sem_recuperar_passa_da_margem_de_10_min_e_vai_para_o_historico() {
    let dir = temp_dir("perdida");
    let mut a = diario(7, 0);
    a.catch_up = false;
    a.last_ms = QUI_7H_BRT - DAY_MS;
    assert_eq!(a.check(QUI_7H_BRT + 5 * 60_000, BRT), Vencimento::Rodar { recuperada: false }, "dentro da margem do T3");
    assert_eq!(a.check(QUI_7H_BRT + 3_600_000, BRT), Vencimento::Perdida(QUI_7H_BRT));
    a.catch_up = true;
    assert_eq!(a.check(QUI_7H_BRT + 3_600_000, BRT), Vencimento::Rodar { recuperada: true });
    a.catch_up = false;
    save(&dir.join(FILE), &[a]).unwrap();
    assert!(collect_runs(&dir, QUI_7H_BRT + 3_600_000, BRT).is_empty());
    let saved = load(&dir.join(FILE));
    assert_eq!(saved[0].runs.len(), 1);
    assert_eq!(saved[0].runs[0].status, Status::Perdida);
    assert_eq!(saved[0].runs[0].at_ms, QUI_7H_BRT);
    assert!(collect_runs(&dir, QUI_7H_BRT + 3_700_000, BRT).is_empty());
    assert_eq!(load(&dir.join(FILE))[0].runs.len(), 1, "a perdida é registrada uma vez só");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recuperada_ao_abrir_dispara_uma_vez_com_o_gatilho_certo() {
    let dir = temp_dir("recup");
    let mut a = diario(7, 0);
    a.last_ms = QUI_7H_BRT - DAY_MS;
    save(&dir.join(FILE), &[a]).unwrap();
    let fired = collect_runs(&dir, QUI_7H_BRT + 4 * 3_600_000, BRT);
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].trigger, Gatilho::Recuperada);
    assert!(collect_runs(&dir, QUI_7H_BRT + 4 * 3_600_000 + 20_000, BRT).is_empty(), "não repete");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Defeito: a janela gravava a lista em cache por cima do arquivo; pausar uma automação logo depois de a conferência
/// gravar o disparo de outra apagava a hora do disparo, e o pedido rodava de novo na conferência seguinte.
#[test]
fn pausar_na_janela_nao_apaga_o_disparo_gravado_pela_conferencia() {
    let dir = temp_dir("corrida");
    let path = dir.join(FILE);
    let mut b = diario(7, 0);
    b.id = "b".into();
    save(&path, &[diario(7, 0), b]).unwrap();
    let mut stale = load(&path); // a janela leu antes do disparo
    assert_eq!(collect_runs(&dir, QUI_7H_BRT, BRT).len(), 2);
    let fired = std::fs::read(&path).unwrap();
    // O caminho antigo (gravar a lista do cache) reproduz o defeito: a1 roda de novo.
    stale[1].enabled = false;
    save(&path, &stale).unwrap();
    assert_eq!(collect_runs(&dir, QUI_7H_BRT + 20_000, BRT).len(), 1, "o caminho antigo deveria reproduzir o disparo duplo");
    // O caminho da tela agora: altera só "b", partindo do disco.
    std::fs::write(&path, fired).unwrap();
    assert!(modify(&path, "b", |a| a.enabled = false).unwrap());
    assert!(collect_runs(&dir, QUI_7H_BRT + 20_000, BRT).is_empty(), "o disparo de a1 foi apagado e ele rodou de novo");
    assert!(!modify(&path, "sumiu", |a| a.enabled = false).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Defeito: com "rodar também com o app fechado" e o app aberto, o app disparava no horário e, 20 s depois, o
/// pendente deixado pelo Agendador do Windows disparava o mesmo pedido de novo.
#[test]
fn pendente_do_windows_nao_repete_o_que_o_app_ja_rodou() {
    let dir = temp_dir("dupla");
    let mut a = diario(7, 0);
    a.closed_too = true;
    a.last_ms = QUI_7H_BRT - DAY_MS;
    let mut b = diario(0, 0);
    b.id = "b".into();
    b.closed_too = true;
    b.every_minutes = 60;
    b.last_ms = QUI_7H_BRT - 3_600_000;
    save(&dir.join(FILE), &[a, b]).unwrap();
    assert_eq!(collect_runs(&dir, QUI_7H_BRT + 5_000, BRT).len(), 2, "o app dispara os dois no horário");
    mark_pending(&dir, "a1").unwrap();
    mark_pending(&dir, "b").unwrap();
    assert!(collect_runs(&dir, QUI_7H_BRT + 25_000, BRT).is_empty(), "o pendente do Windows repetiu o disparo");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A conferência a cada 20 s não pode regravar o arquivo quando nada venceu (a tela relê quando ele muda).
#[test]
fn conferencia_sem_mudanca_nao_regrava_o_arquivo() {
    let dir = temp_dir("quieto");
    let mut a = diario(7, 0);
    a.last_ms = QUI_7H_BRT;
    save(&dir.join(FILE), &[a]).unwrap();
    let before = std::fs::read_to_string(dir.join(FILE)).unwrap();
    std::fs::write(dir.join(FILE), format!("{before}\n")).unwrap();
    assert!(collect_runs(&dir, QUI_7H_BRT + 60_000, BRT).is_empty());
    assert!(std::fs::read_to_string(dir.join(FILE)).unwrap().ends_with("}\n"), "regravou o arquivo sem mudança");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn historico_guarda_as_ultimas_e_fecha_a_execucao_certa() {
    let mut a = diario(7, 0);
    for i in 0..30 {
        a.push_run(Execucao { at_ms: i, status: Status::Ok, ..Default::default() });
    }
    assert_eq!(a.runs.len(), HISTORY);
    assert_eq!(a.runs[0].at_ms, 5);
    a.push_run(Execucao { at_ms: 100, ..Default::default() });
    assert!(a.finish_run(100, 160, Status::Ok, &"x".repeat(5000)));
    assert!(!a.finish_run(100, 170, Status::Falhou, "de novo"), "já fechada");
    let last = a.last_run().unwrap();
    assert_eq!((last.status, last.end_ms), (Status::Ok, 160));
    assert_eq!(last.output.chars().count(), OUTPUT_CHARS + 1);
}

#[test]
fn duplicar_cria_copia_pausada_sem_historico() {
    let mut a = diario(7, 0);
    a.name = "Revisão".into();
    a.closed_too = true;
    a.push_run(Execucao { at_ms: 1, status: Status::Ok, ..Default::default() });
    let b = a.duplicate("a2".into(), QUI_7H_BRT);
    assert_eq!((b.id.as_str(), b.name.as_str(), b.enabled, b.runs.len(), b.closed_too), ("a2", "Revisão (cópia)", false, 0, false));
    assert_eq!((b.prompt, b.hour, b.thread), (a.prompt, a.hour, a.thread));
}

#[test]
fn datas_rotulos_e_arquivo_antigo() {
    assert_eq!(civil(QUI_7H_BRT + BRT * 1000), (2026, 11, 19, 7, 0));
    assert_eq!(parse_date("20/11/2026", 9, 30, QUI_7H_BRT, BRT), Some(QUI_7H_BRT + DAY_MS + 150 * 60_000));
    assert_eq!(parse_date("19/11", 6, 0, QUI_7H_BRT, BRT), Some(QUI_7H_BRT - 3_600_000 + 365 * DAY_MS), "sem ano e já passou: ano que vem");
    assert_eq!(parse_date("31/02/2027", 9, 0, QUI_7H_BRT, BRT), None);
    assert_eq!(parse_date("amanhã", 9, 0, QUI_7H_BRT, BRT), None);
    assert_eq!(when_label(QUI_7H_BRT, QUI_7H_BRT, BRT), "hoje 07:00");
    assert_eq!(when_label(QUI_7H_BRT + DAY_MS, QUI_7H_BRT, BRT), "amanhã 07:00");
    assert_eq!(when_label(QUI_7H_BRT - DAY_MS, QUI_7H_BRT, BRT), "ontem 07:00");
    assert_eq!(when_label(QUI_7H_BRT + 4 * DAY_MS, QUI_7H_BRT, BRT), "seg 23/11 07:00");
    assert_eq!(duration_label(3_900_000), "1 h 05");
    // O arquivo da v0.1.0 continua legível e ganha os padrões novos.
    let old: Vec<Agendado> = serde_json::from_str(r#"[{"id":"a1","thread":"t1","prompt":"p","hour":7,"minute":0,"weekdays_only":true}]"#).unwrap();
    assert!(old[0].enabled && old[0].catch_up && !old[0].new_thread);
    assert_eq!(old[0].freq(), Freq::Semanal(vec![1, 2, 3, 4, 5]));
    assert_eq!(old[0].title(), "p");
}

#[test]
fn modelos_prontos_preenchem_o_formulario() {
    assert!(MODELOS.len() >= 4);
    let mut a = Agendado::default();
    MODELOS[0].apply(&mut a);
    assert_eq!(a.title(), "Revisão diária do repositório");
    assert_eq!(a.freq(), Freq::Semanal(vec![1, 2, 3, 4, 5]));
    assert!(a.new_thread);
    MODELOS[1].apply(&mut a);
    assert_eq!(a.freq(), Freq::Intervalo(120));
}
