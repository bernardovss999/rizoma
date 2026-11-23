// Porta de `scheduledTasksSettings.logic.test.ts`, `scheduledTaskWorktree.test.ts` e `scheduledTaskTimeZone.test.ts`
// do T3: projeto padrão, destino, worktree, data única (horário pulado e repetido), modelo padrão e os rótulos.
use crate::agenda::{Agendado, Espaco, ModoConversa};
use crate::automacoes::{fuso, rascunho, rotulos};
use crate::servico::agenda::analisar_instante;

fn iso(texto: &str) -> i64 {
    analisar_instante(texto).expect("instante válido")
}

// "defaults a new task to a pinned open project, and to an archived one only when scoped to it".
#[test]
fn projeto_padrao_fixado_aberto_e_arquivado_so_com_filtro() {
    let p = |id: &str, pinned: bool, archived: bool| rascunho::ProjetoEscolha { id: id.into(), pinned, archived };
    assert_eq!(rascunho::projeto_padrao(&[p("a", false, false), p("b", true, false)], false), "b");
    assert_eq!(rascunho::projeto_padrao(&[p("x", false, true)], false), "");
    assert_eq!(rascunho::projeto_padrao(&[p("x", false, true)], true), "x");
}

// `scheduledTaskWorktreeBaseRef`: base vazia é a padrão, senão main/master, senão `main`.
#[test]
fn branch_base_automatica() {
    let refs = |v: &[(&str, bool)]| v.iter().map(|(n, d)| ((*n).to_owned(), *d)).collect::<Vec<_>>();
    assert_eq!(rascunho::base_da_worktree(" release ", &refs(&[("main", true)])), "release");
    assert_eq!(rascunho::base_da_worktree("", &refs(&[("dev", false), ("trunk", true)])), "trunk");
    assert_eq!(rascunho::base_da_worktree("", &refs(&[("dev", false), ("origin/master", false)])), "origin/master");
    assert_eq!(rascunho::base_da_worktree("", &[]), "main");
}

// "unbinding leaves the shared checkout for a new worktree from the remote" e a troca de projeto/conversa.
#[test]
fn desligar_conversa_sai_do_checkout_para_worktree_do_remoto() {
    let mut a = Agendado { thread: "thread:bound".into(), project: "p".into(), from_origin: false, ..Default::default() };
    a.set_modo(ModoConversa::Continuar);
    a.set_espaco(Espaco::Raiz, "");
    rascunho::desligar_conversa(&mut a);
    assert_eq!((a.thread.as_str(), a.espaco(), a.from_origin, a.modo()), ("", Espaco::Worktree, true, ModoConversa::Continuar));
    // Ligar a uma conversa traz o projeto dela e tira do modo conversa nova.
    let mut b = Agendado { project: "p".into(), new_thread: true, ..Default::default() };
    rascunho::mover_para_conversa(&mut b, "t9", "q");
    assert_eq!((b.thread.as_str(), b.project.as_str(), b.modo()), ("t9", "q", ModoConversa::Continuar));
    // Trocar de projeto desliga a conversa; o mesmo projeto não mexe.
    rascunho::trocar_projeto(&mut b, "q");
    assert_eq!(b.thread, "t9");
    rascunho::trocar_projeto(&mut b, "r");
    assert_eq!((b.thread.as_str(), b.project.as_str()), ("", "r"));
}

// `scheduledTaskDestinationThreads`: mesmo projeto, sem a atual, sem arquivadas nem fora da lista, busca, recentes primeiro.
#[test]
fn conversas_de_destino() {
    let c = |id: &str, project: &str, archived: bool, listed: bool, updated: &str| rascunho::Candidata { id: id.into(), title: format!("Conversa {id}"), project: project.into(), archived, listed, updated: updated.into() };
    let todas = [c("a", "p", false, true, "1"), c("b", "p", false, true, "3"), c("c", "p", true, true, "4"), c("d", "q", false, true, "5"), c("e", "p", false, false, "6"), c("f", "p", false, true, "2")];
    let ids = |v: Vec<&rascunho::Candidata>| v.into_iter().map(|c| c.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(rascunho::conversas_destino(&todas, "p", Some("f"), "")), ["b", "a"]);
    assert_eq!(ids(rascunho::conversas_destino(&todas, "p", None, " conversa A ")), ["a"]);
}

// "round-trips the run time through the local date-time input".
#[test]
fn data_unica_ida_e_volta_pelo_campo() {
    let regra = |_: i64| -3 * 3600;
    let salvo = iso("2026-11-03T17:00:42.000Z");
    let (data, hora) = rascunho::campos_da_data(salvo, &regra);
    assert_eq!((data.as_str(), hora.as_str()), ("03/11/2026", "14:00"));
    assert_eq!(rascunho::data_unica(&data, &hora, Some(salvo), &regra), Ok(salvo), "sem edição, o instante salvo volta igual");
    assert_eq!(rascunho::data_unica("04/11/2026", "09:30", Some(salvo), &regra), Ok(iso("2026-11-04T09:30:00-03:00")));
    assert_eq!(rascunho::data_unica("", "09:30", Some(salvo), &regra), Err(rascunho::ERRO_DATA));
    assert_eq!(rascunho::data_unica("31/02/2026", "09:30", None, &regra), Err(rascunho::ERRO_DATA));
}

// "rejects a time skipped by daylight saving" e "keeps the saved offset when an edit stays in an hour that repeats".
#[test]
fn data_unica_no_horario_de_verao() {
    let la = fuso::regra_eua(-8 * 3600);
    let salvo = iso("2027-03-14T18:00:00.000Z");
    assert_eq!(rascunho::data_unica("14/03/2027", "02:30", Some(salvo), &la), Err(rascunho::ERRO_HORARIO_INEXISTENTE));
    // 01:30 PST, a segunda 01:30 de 01/11/2026: a edição para 01:35 fica no mesmo deslocamento.
    let segunda = iso("2026-11-01T09:30:00.000Z");
    assert_eq!(rascunho::data_unica("01/11/2026", "01:35", Some(segunda), &la), Ok(iso("2026-11-01T09:35:00.000Z")));
    // Sem instante salvo, vale a primeira (PDT).
    assert_eq!(rascunho::data_unica("01/11/2026", "01:35", None, &la), Ok(iso("2026-11-01T08:35:00.000Z")));
}

// "pads a stored single-digit hour" e "keeps a fixed run time and rejects a cleared one".
#[test]
fn hora_do_campo_aceita_so_hora_completa() {
    assert_eq!(rascunho::hora_do_campo("9:05"), Some((9, 5)));
    assert_eq!(rascunho::hora_do_campo("14:30"), Some((14, 30)));
    assert_eq!(rascunho::hora_do_campo(""), None);
    assert_eq!(rascunho::hora_do_campo("14:"), None);
    assert_eq!(rascunho::hora_do_campo("24:00"), None);
}

// O intervalo do campo: minutos com fração; abaixo de um minuto é erro ("Enter an interval of at least one minute.").
#[test]
fn intervalo_do_campo_em_minutos() {
    assert_eq!(rascunho::intervalo_do_campo("15"), Ok(900_000));
    assert_eq!(rascunho::intervalo_do_campo("1,5"), Ok(90_000));
    assert_eq!(rascunho::intervalo_do_campo("0.5"), Err(rascunho::ERRO_INTERVALO));
    assert_eq!(rascunho::intervalo_do_campo("x"), Err(rascunho::ERRO_INTERVALO));
    assert_eq!(rascunho::campo_do_intervalo(90_000), "1.5");
    assert_eq!(rascunho::campo_do_intervalo(900_000), "15");
    assert_eq!(rascunho::proxima_hora_cheia(iso("2026-11-03T17:00:42.000Z")), iso("2026-11-03T18:00:00.000Z"));
}

// "uses the advertised default instead of catalog order" e "falls back to the environment default when the project provider is unavailable".
#[test]
fn modelo_padrao_da_tarefa() {
    let m = |agente: &str, modelo: &str, padrao: bool, legado: bool| rascunho::ModeloDisponivel { agente: agente.into(), modelo: modelo.into(), padrao, legado };
    let disponiveis = [m("codex", "first-model", false, false), m("codex", "catalog-default", true, false), m("codex", "environment-model", false, false), m("codex", "old", false, true)];
    assert_eq!(rascunho::modelo_padrao(None, None, &disponiveis), Some(("codex".into(), "catalog-default".into())));
    assert_eq!(rascunho::modelo_padrao(Some(("unavailable", "missing")), Some(("codex", "environment-model")), &disponiveis), Some(("codex".into(), "environment-model".into())));
    assert_eq!(rascunho::modelo_padrao(Some(("codex", "old")), None, &disponiveis), Some(("codex".into(), "catalog-default".into())), "legado não vale");
}

// A validação do envio ("Add a title, prompt, project, and model." e o caminho do checkout).
#[test]
fn envio_pede_titulo_prompt_projeto_modelo_e_caminho() {
    let mut a = Agendado { name: "Revisão".into(), prompt: "revise".into(), project: "p".into(), ..Default::default() };
    assert_eq!(rascunho::validar_envio(&a, true, true), Ok(()));
    assert_eq!(rascunho::validar_envio(&a, false, true), Err(rascunho::ERRO_INCOMPLETA));
    assert_eq!(rascunho::validar_envio(&a, true, false), Err(rascunho::ERRO_INCOMPLETA));
    a.name = "  ".into();
    assert_eq!(rascunho::validar_envio(&a, true, true), Err(rascunho::ERRO_INCOMPLETA));
    a.name = "Revisão".into();
    a.set_espaco(Espaco::Checkout, "");
    assert_eq!(a.espaco(), Espaco::Checkout, "a escolha fica marcada antes do caminho");
    assert_eq!(rascunho::validar_envio(&a, true, true), Err(rascunho::ERRO_CHECKOUT));
    a.set_espaco(Espaco::Checkout, "C:\\repo");
    assert_eq!(rascunho::validar_envio(&a, true, true), Ok(()));
}

// "appends the server zone only to fixed-time schedule labels" e "shows schedule times in the Time format setting".
#[test]
fn rotulo_da_agenda_com_fuso_so_no_horario_fixo() {
    let mut a = Agendado { hour: 16, minute: 31, ..Default::default() };
    assert_eq!(rotulos::agenda(&a, "24-hour", Some("UTC")), "Todo dia às 16:31 UTC");
    assert_eq!(rotulos::agenda(&a, "24-hour", None), "Todo dia às 16:31");
    assert_eq!(rotulos::agenda(&a, "12-hour", None), "Todo dia às 4:31 PM");
    a.hour = 0;
    a.minute = 5;
    let meia_noite = rotulos::agenda(&a, "24-hour", None);
    assert_eq!(meia_noite, "Todo dia às 00:05");
    assert!(!meia_noite.contains("24"));
    a.set_interval_ms(60_000);
    assert_eq!(rotulos::agenda(&a, "24-hour", Some("UTC")), "A cada 1 min", "intervalo não leva fuso");
    a.set_interval_ms(90_000);
    assert_eq!(rotulos::agenda(&a, "24-hour", None), "A cada 90 s");
    let mut d = Agendado { hour: 9, weekdays: vec![1, 2, 3, 4, 5], ..Default::default() };
    assert_eq!(rotulos::agenda(&d, "24-hour", Some("GMT-3")), "Dias úteis às 09:00 GMT-3");
    d.weekdays = vec![1, 3];
    assert_eq!(rotulos::agenda(&d, "24-hour", None), "seg., qua. às 09:00");
    assert_eq!(fuso::zone_label(0), "UTC");
    assert_eq!(fuso::zone_label(-3 * 3600), "GMT-3");
    assert_eq!(fuso::zone_label(19_800), "GMT+5:30");
}

// `relativeLabel` e as linhas de estado da lista e do painel da conversa.
#[test]
fn proxima_execucao_relativa_e_linhas_de_estado() {
    let agora = 1_000_000_000_000;
    assert_eq!(rotulos::relativo(None, agora), "Não agendada");
    assert_eq!(rotulos::relativo(Some(agora + 30_000), agora), "em menos de um minuto");
    assert_eq!(rotulos::relativo(Some(agora + 5 * 60_000), agora), "em 5 min");
    assert_eq!(rotulos::relativo(Some(agora + 3 * 3_600_000), agora), "em 3 h");
    assert_eq!(rotulos::relativo(Some(agora + 50 * 3_600_000), agora), "em 2 d");
    assert_eq!(rotulos::relativo(Some(agora - 10 * 60_000), agora), "há 10 min");
    let mut a = Agendado { name: "Revisão".into(), hour: 9, enabled: true, ..Default::default() };
    assert_eq!(rotulos::linha_lista(&a, Some(agora + 5 * 60_000), agora, "24-hour", 0), "Todo dia às 09:00 UTC · Próxima execução em 5 min");
    assert_eq!(rotulos::linha_painel(&a, Some(agora + 5 * 60_000), agora, "24-hour", 0), "Todo dia às 09:00 UTC · próxima em 5 min");
    a.enabled = false;
    assert_eq!(rotulos::linha_lista(&a, None, agora, "24-hour", 0), "Todo dia às 09:00 UTC · Pausada");
    assert_eq!(rotulos::linha_painel(&a, None, agora, "24-hour", 0), "Todo dia às 09:00 UTC · pausada");
}

// O texto do destino muda com o modo e com a conversa ligada.
#[test]
fn detalhe_do_destino_por_modo() {
    assert!(rascunho::detalhe_do_destino(ModoConversa::NovaConversa, false).starts_with("Cada execução começa uma conversa nova"));
    assert!(rascunho::detalhe_do_destino(ModoConversa::Continuar, false).contains("As seguintes continuam"));
    assert!(rascunho::detalhe_do_destino(ModoConversa::SessaoNova, true).contains("sessão nova nesta conversa"));
}
