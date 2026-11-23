// Porta de `Schedule.test.ts` e `ScheduledTaskService{,.interval,.schedule}.test.ts` do T3: próxima execução,
// mesma agenda, data única, desfecho do turno, ordem da lista, modo da conversa e horário perdido.
use crate::agenda::{self, Agendado, Estado, Freq, ModoConversa, Status};
use crate::automacoes::{fuso, rascunho};
use crate::servico::agenda::{Agenda, analisar_instante, proxima_no_fuso};

fn iso(texto: &str) -> i64 {
    analisar_instante(texto).expect("instante válido")
}

fn ny() -> impl Fn(i64) -> i64 {
    fuso::regra_eua(-5 * 3600)
}

fn diaria(h: u8, m: u8) -> Agendado {
    Agendado { id: "a1".into(), prompt: "p".into(), hour: h, minute: m, enabled: true, project: "proj".into(), ..Default::default() }
}

// "skips to the next matching fixed-time weekday": sexta 10:00 em Los Angeles, dias úteis às 09:00 → segunda 09:00.
#[test]
fn horario_fixo_pula_para_o_proximo_dia_util() {
    let la = fuso::regra_eua(-8 * 3600);
    let sexta_10h = iso("2026-07-03T10:00:00-07:00");
    let proxima = proxima_no_fuso(&Agenda::HoraFixa { hora: 9, minuto: 0, dias: vec![1, 2, 3, 4, 5] }, sexta_10h, &la).unwrap();
    assert_eq!(proxima, iso("2026-07-06T09:00:00-07:00"));
}

// "keeps fixed-time schedules on the local calendar": 09:00 em Nova York atravessando o início e o fim do horário de verão.
#[test]
fn horario_fixo_fica_no_calendario_local_no_horario_de_verao() {
    let regra = ny();
    let agenda = Agenda::HoraFixa { hora: 9, minuto: 0, dias: vec![] };
    assert_eq!(proxima_no_fuso(&agenda, iso("2026-03-07T23:30:00.000Z"), &regra), Some(iso("2026-03-08T13:00:00.000Z")));
    assert_eq!(proxima_no_fuso(&agenda, iso("2026-10-31T23:30:00.000Z"), &regra), Some(iso("2026-11-01T14:00:00.000Z")));
    // O mesmo pelo `Agendado` que a lista mostra.
    let a = diaria(9, 0);
    let mut a = a;
    a.last_ms = iso("2026-03-07T23:00:00.000Z");
    assert_eq!(a.next_run_no_fuso(iso("2026-03-07T23:30:00.000Z"), &regra), Some(iso("2026-03-08T13:00:00.000Z")));
}

// "persists elapsed interval": o intervalo conta tempo decorrido, também na virada do horário de verão.
#[test]
fn intervalo_conta_tempo_decorrido_na_virada_do_horario() {
    for (de, cada, esperado) in [
        ("2026-03-08T06:30:00.000Z", 7_200_000, "2026-03-08T08:30:00.000Z"),
        ("2026-11-01T05:30:00.000Z", 7_200_000, "2026-11-01T07:30:00.000Z"),
        ("2026-11-01T06:30:00.000Z", 60_000, "2026-11-01T06:31:00.000Z"),
    ] {
        let mut a = diaria(0, 0);
        a.set_interval_ms(cada);
        a.last_ms = iso(de);
        assert_eq!(a.next_run_no_fuso(iso(de), &ny()), Some(iso(esperado)), "{de}");
        // Pausar some com a próxima; retomar volta a contar de agora.
        a.enabled = false;
        assert_eq!(a.next_run(iso(de), 0), None);
        a.enabled = true;
        assert_eq!(a.next_run(iso(de), 0), Some(iso(esperado)));
    }
}

// "compares schedules structurally".
#[test]
fn mesma_agenda_compara_pela_estrutura() {
    let com = |f: &dyn Fn(&mut Agendado)| {
        let mut a = diaria(9, 0);
        f(&mut a);
        a
    };
    let once = |t: i64| com(&|a: &mut Agendado| a.once_ms = t);
    assert!(once(iso("2026-11-01T03:00:00-05:00")).same_schedule(&once(iso("2026-11-01T08:00:00.000Z"))));
    let intervalo = |ms: i64| com(&|a: &mut Agendado| a.set_interval_ms(ms));
    assert!(intervalo(60_000).same_schedule(&intervalo(60_000)));
    assert!(!intervalo(60_000).same_schedule(&intervalo(120_000)));
    let dias = |d: &[u8]| com(&|a: &mut Agendado| a.weekdays = d.to_vec());
    assert!(dias(&[1, 2]).same_schedule(&dias(&[1, 2])));
    assert!(dias(&[5, 1]).same_schedule(&dias(&[1, 5, 5])));
    assert!(dias(&[]).same_schedule(&dias(&[0, 1, 2, 3, 4, 5, 6])));
    assert!(!dias(&[1, 2]).same_schedule(&dias(&[1, 3])));
    assert!(!diaria(9, 0).same_schedule(&diaria(9, 30)));
    assert!(!intervalo(60_000).same_schedule(&diaria(9, 0)));
}

// "runs a one-time schedule once and rejects past times".
#[test]
fn data_unica_passada_e_recusada_so_quando_ligada() {
    let agora = iso("2026-09-09T12:00:00.000Z");
    let mut a = diaria(0, 0);
    a.once_ms = agora - 60_000;
    assert_eq!(a.require_future_once(agora), Err(agenda::PAST_ONCE_ERROR));
    a.enabled = false;
    assert_eq!(a.require_future_once(agora), Ok(()));
    a.enabled = true;
    a.once_ms = agora + 60_000;
    assert_eq!(a.require_future_once(agora), Ok(()));
    // Roda uma vez, mesmo atrasada (o atraso de 10 min só vale para horário fixo).
    a.last_ms = agora - 3_600_000;
    assert!(agenda::due(&a, agora + 5 * 3_600_000, 0));
}

// "a one-time task is removed once its turn completes" e "a paused one-time task run by hand before its time is kept".
#[test]
fn data_unica_some_so_depois_de_concluir_a_partir_do_horario() {
    let hora = iso("2026-09-09T12:00:00.000Z");
    let mut a = diaria(0, 0);
    a.once_ms = hora;
    a.mark_running(hora + 1_000);
    a.mark_completed(true, "");
    assert!(a.spent_by(hora + 1_000), "rodou no horário: gasta");
    let mut b = diaria(0, 0);
    b.once_ms = hora;
    b.mark_running(hora - 3_600_000);
    b.mark_completed(true, "");
    assert!(!b.spent_by(hora - 3_600_000), "rodada à mão antes da hora: fica");
}

// "a run that ends $status after its message was accepted records it" (os quatro casos).
#[test]
fn turno_que_termina_mal_depois_do_envio_marca_a_falha() {
    for (erro, retida) in [("Weekly usage limit reached", false), ("Weekly usage limit reached", true), ("A execução foi interrompida.", false), ("A execução foi cancelada.", false)] {
        let mut a = diaria(9, 0);
        a.mark_running(1_000);
        a.mark_completed(true, "");
        if retida {
            a.last_status = Estado::Failed;
            a.last_error = agenda::HELD_ERROR.into();
        }
        assert!(a.record_outcome_failure(1_000, erro));
        assert_eq!((a.last_status, a.last_error.as_str(), a.run_count), (Estado::Failed, erro, 1));
        // Outra execução (começada em outra hora) não é marcada.
        assert!(!a.record_outcome_failure(2_000, "x"));
    }
    // Um envio recusado conta e mostra o motivo sem detalhes internos.
    let mut a = diaria(9, 0);
    a.mark_running(5);
    a.mark_completed(false, rascunho::ERRO_CONVERSA_SUMIU);
    assert_eq!((a.last_status, a.last_error.as_str(), a.run_count), (Estado::Failed, rascunho::ERRO_CONVERSA_SUMIU, 1));
}

// "keeps the task list order when a toggle or edit rewrites updated_at".
#[test]
fn lista_fica_na_ordem_de_criacao() {
    let mut lista: Vec<Agendado> = ["a3", "a1", "a2"].iter().map(|id| Agendado { id: (*id).into(), ..Default::default() }).collect();
    for a in &mut lista {
        agenda::normalize(a);
    }
    lista[1].enabled = true;
    lista[1].last_ms = 999;
    agenda::sort_for_list(&mut lista);
    assert_eq!(lista.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["a3", "a2", "a1"], "mais nova primeiro, não pela última mudança");
}

// `resolveThreadMode`: sem modo, uma tarefa nova sem conversa é conversa nova; ligar conversa a uma de conversa nova continua.
#[test]
fn modo_da_conversa_resolvido_como_no_t3() {
    use ModoConversa::*;
    assert_eq!(rascunho::resolver_modo(None, false, None), NovaConversa);
    assert_eq!(rascunho::resolver_modo(None, true, None), Continuar);
    assert_eq!(rascunho::resolver_modo(None, true, Some(NovaConversa)), Continuar);
    assert_eq!(rascunho::resolver_modo(None, true, Some(SessaoNova)), SessaoNova);
    assert_eq!(rascunho::resolver_modo(Some(SessaoNova), false, Some(Continuar)), SessaoNova);
    let mut a = diaria(9, 0);
    a.set_modo(NovaConversa);
    a.thread = "t1".into();
    assert_eq!(a.bound_thread(), None, "conversa nova nunca fica ligada");
    a.set_modo(Continuar);
    assert_eq!(a.bound_thread(), Some("t1"));
}

// "checks a task's destination thread only when the destination changes".
#[test]
fn destino_recusa_conversa_apagada_arquivada_ou_de_outro_projeto() {
    let c = |archived: bool, project: &str| rascunho::Candidata { id: "t".into(), title: "T".into(), project: project.into(), archived, listed: true, updated: String::new() };
    assert_eq!(rascunho::conferir_destino(None, "p"), Err(rascunho::ERRO_CONVERSA_SUMIU));
    assert_eq!(rascunho::conferir_destino(Some(&c(true, "p")), "p"), Err(rascunho::ERRO_CONVERSA_ARQUIVADA));
    assert_eq!(rascunho::conferir_destino(Some(&c(false, "q")), "p"), Err(rascunho::ERRO_OUTRO_PROJETO));
    assert_eq!(rascunho::conferir_destino(Some(&c(false, "p")), "p"), Ok(()));
}

// "a fixed-time slot missed while the server was off shows on the task".
#[test]
fn horario_fixo_perdido_mostra_o_motivo_na_tarefa() {
    let dir = std::env::temp_dir().join(format!("rizoma-auto-perdida-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let ontem_9h = iso("2026-09-08T09:00:00.000Z");
    let mut a = diaria(9, 0);
    a.catch_up = false;
    a.last_ms = ontem_9h - 60_000;
    agenda::save(&dir.join(agenda::FILE), &[a]).unwrap();
    let agora = iso("2026-09-08T09:30:00.000Z");
    assert!(agenda::collect_runs(&dir, agora, 0).is_empty(), "não dispara depois da margem de 10 min");
    let salvo = &agenda::load(&dir.join(agenda::FILE))[0];
    assert_eq!((salvo.last_status, salvo.last_error.as_str()), (Estado::Failed, agenda::MISSED_ERROR));
    assert_eq!(salvo.runs.last().unwrap().status, Status::Perdida);
    assert!(salvo.next_run(agora, 0).unwrap() > agora, "a próxima foi recalculada");
    let _ = std::fs::remove_dir_all(&dir);
}

// "releases interrupted runs on startup": uma tarefa presa em "rodando" não dispara de novo pela conferência.
#[test]
fn tarefa_ainda_comecando_nao_dispara_de_novo() {
    let dir = std::env::temp_dir().join(format!("rizoma-auto-rodando-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = diaria(0, 0);
    a.set_interval_ms(60_000);
    a.last_status = Estado::Running;
    agenda::save(&dir.join(agenda::FILE), &[a]).unwrap();
    assert!(agenda::collect_runs(&dir, 10 * 60_000, 0).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

// Tarefas da v0.1.8 ganham o estado do T3 a partir do histórico, sem regravar o que já está certo.
#[test]
fn tarefas_antigas_ganham_estado_contagem_e_criacao() {
    let mut a = Agendado { id: "a1700000000000".into(), ..Default::default() };
    a.push_run(agenda::Execucao { at_ms: 10, status: Status::Ok, ..Default::default() });
    a.push_run(agenda::Execucao { at_ms: 20, status: Status::Perdida, ..Default::default() });
    a.push_run(agenda::Execucao { at_ms: 30, status: Status::Falhou, output: "\n3 testes falharam\nmais".into(), ..Default::default() });
    agenda::normalize(&mut a);
    assert_eq!((a.created_ms, a.run_count, a.last_run_ms, a.last_status, a.last_error.as_str()), (1_700_000_000_000, 2, 30, Estado::Failed, "3 testes falharam"));
    let antes = a.clone();
    agenda::normalize(&mut a);
    assert_eq!(a, antes, "idempotente");
    assert!(matches!(a.freq(), Freq::Diaria));
}

// "loads only due tasks and skips corrupt due rows": a linha ruim não derruba a lista e continua no arquivo.
#[test]
fn linha_corrompida_e_pulada_sem_sumir_do_arquivo() {
    let dir = std::env::temp_dir().join(format!("rizoma-auto-corrompida-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(agenda::FILE);
    std::fs::write(&path, r#"[{"id":"a1","thread":"t","prompt":"p","hour":7,"minute":0,"enabled":true},{"id":"ruim","hour":"sete"}]"#).unwrap();
    assert_eq!(agenda::load(&path).iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["a1"]);
    assert!(agenda::modify(&path, "a1", |a| a.enabled = false).unwrap());
    let bruto = std::fs::read_to_string(&path).unwrap();
    assert!(bruto.contains("\"ruim\"") && bruto.contains("\"sete\""), "a linha ruim continua no arquivo");
    assert!(!agenda::load(&path)[0].enabled);
    let _ = std::fs::remove_dir_all(&dir);
}

// Uma pasta que não é repositório Git não oferece branches (o editor salva no checkout do projeto).
#[test]
fn pasta_sem_git_nao_tem_branches() {
    let dir = std::env::temp_dir().join(format!("rizoma-auto-semgit-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(crate::automacoes::git::branches(&dir).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
