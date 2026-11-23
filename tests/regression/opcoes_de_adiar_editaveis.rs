// As opções do menu Adiar são editáveis em Configurações; adicionar a última não reordena as linhas no meio da edição (T3 #33279).
// Porta também os casos de `resolveSnoozePresets`/`pickSnoozePreset` (threadSnoozed.test.ts) e `sortSnoozeRows`.
use crate::contratos::opcoes_adiar::*;
use crate::desktop::ajustes::adiar::{rotulo_remover, ADICIONAR};
use crate::desktop::*;
use eframe::egui::{self, pos2, vec2};
use egui_kittest::{kittest::Queryable, Harness};

/// ms no relógio local do Rizoma (sem fuso) para a data civil.
fn ms(y: i64, m: i64, d: i64, h: u64, min: u64) -> u64 {
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let dias = (era * 146_097 + doe - 719_468) as u64;
    dias * 86_400_000 + h * 3_600_000 + min * 60_000
}

fn menu_texto(now: u64, opcoes: &[OpcaoAdiar]) -> Vec<String> {
    menu(opcoes, now).into_iter().map(|r| format!("{} {}", r.rotulo, r.quando)).collect()
}

#[test]
fn lista_a_mais_cedo_primeiro_e_diz_o_dia_quando_o_rotulo_nao_diz() {
    // Quarta-feira, 20:00.
    let opcoes = [em("monday", "18:00"), em("tomorrow", "21:00"), OpcaoAdiar::Depois { minutes: 360 }, OpcaoAdiar::Depois { minutes: 180 }];
    assert_eq!(menu_texto(ms(2026, 4, 8, 20, 0), &opcoes), ["Daqui a 3 horas 23:00", "Daqui a 6 horas qui 02:00", "Amanhã 21:00", "Semana que vem seg 18:00"]);
}

#[test]
fn hoje_que_passou_sai_e_o_dia_da_semana_de_hoje_vai_para_a_proxima() {
    // Segunda-feira, 18:30.
    let agora = ms(2026, 4, 13, 18, 30);
    let m = menu(&[em("today", "18:00"), em("monday", "09:00")], agora);
    assert_eq!(m.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["at:monday:09:00"]);
    assert_eq!(m[0].acorda_ms, ms(2026, 4, 20, 9, 0));
}

#[test]
fn rotulo_segue_a_distancia_real_em_dias() {
    let opcoes = [em("tomorrow", "21:00"), em("monday", "18:00"), em("friday", "17:00")];
    // Domingo, 14:00.
    assert_eq!(menu_texto(ms(2026, 8, 30, 14, 0), &opcoes), ["Amanhã 18:00", "Amanhã 21:00", "Sexta-feira 17:00"]);
    // Sexta, 10:00: as 17:00 de hoje ficam a uma semana.
    assert_eq!(menu_texto(ms(2026, 9, 4, 10, 0), &opcoes), ["Amanhã 21:00", "Semana que vem seg 18:00", "Próxima sexta-feira 17:00"]);
}

#[test]
fn uma_linha_por_minuto_de_acordar() {
    // Domingo: Amanhã 09:00 e Semana que vem 09:00 são a mesma segunda.
    assert_eq!(menu_texto(ms(2026, 8, 30, 7, 1), &padrao()), ["Daqui a 1 hora 08:01", "Daqui a 3 horas 10:01", "Hoje à noite 18:00", "Amanhã 09:00"]);
    // Duração e hora marcada no mesmo minuto também viram uma linha (a primeira nos ajustes).
    let agora = ms(2026, 4, 8, 15, 0) + 25_000;
    assert_eq!(menu_texto(agora, &[OpcaoAdiar::Depois { minutes: 180 }, em("today", "18:00")]), ["Daqui a 3 horas 18:00"]);
}

#[test]
fn escolher_duracao_conta_da_escolha_e_hora_marcada_fica_como_mostrada() {
    let opcoes = [em("today", "18:30"), OpcaoAdiar::Depois { minutes: 180 }];
    let mostradas = menu(&opcoes, ms(2026, 4, 8, 15, 0));
    let r = escolher(&mostradas, "after:180", ms(2026, 4, 8, 15, 30), &opcoes).unwrap();
    assert_eq!(r.acorda_ms, ms(2026, 4, 8, 18, 30));
    // Domingo 23:59: "Amanhã" é segunda 09:00, mesmo se a escolha cair depois da meia-noite.
    let mostradas = menu(&padrao(), ms(2026, 8, 30, 23, 59));
    let r = escolher(&mostradas, "at:tomorrow:09:00", ms(2026, 8, 31, 0, 1), &padrao()).unwrap();
    assert_eq!(r.acorda_ms, ms(2026, 8, 31, 9, 0));
}

#[test]
fn ordena_linhas_pela_hora_e_o_hoje_que_passou_por_ultimo() {
    // 16:00: 20 horas acorda amanhã e o hoje 09:00 já passou.
    let opcoes = [OpcaoAdiar::Depois { minutes: 20 * 60 }, em("today", "09:00"), em("today", "18:00"), OpcaoAdiar::Depois { minutes: 60 }];
    let ordenadas = ordenar(&opcoes, ms(2026, 10, 28, 16, 0));
    assert_eq!(ordenadas, [OpcaoAdiar::Depois { minutes: 60 }, em("today", "18:00"), OpcaoAdiar::Depois { minutes: 20 * 60 }, em("today", "09:00")]);
}

#[test]
fn arquivo_tolera_opcao_ruim_e_o_esquema_do_t3() {
    let json = serde_json::json!({"extras": {"opcoes_adiar": [
        {"kind": "after", "minutes": 45}, {"kind": "zzz"}, {"kind": "at", "day": "friday", "time": "25:00"}, {"kind": "at", "day": "friday", "time": "08:15"}
    ], "modo_rapido": true}});
    let p: crate::padroes::Padroes = serde_json::from_value(json).unwrap();
    assert_eq!(p.extras.opcoes_adiar, [OpcaoAdiar::Depois { minutes: 45 }, em("friday", "08:15")]);
    assert!(p.extras.modo_rapido, "os outros ajustes continuam");
    let sem: crate::padroes::Padroes = serde_json::from_value(serde_json::json!({})).unwrap();
    assert_eq!(sem.extras.opcoes_adiar, padrao());
    assert_eq!(serde_json::to_value(OpcaoAdiar::Depois { minutes: 60 }).unwrap(), serde_json::json!({"kind": "after", "minutes": 60}));
    assert!(!valida(&OpcaoAdiar::Depois { minutes: MAX_MINUTOS + 1 }));
    assert_eq!(normalizar(&vec![OpcaoAdiar::Depois { minutes: 5 }; 12]).len(), MAX_OPCOES);
}

#[test]
fn candidatas_e_troca_de_quando_com_memoria() {
    assert_eq!(proxima_candidata(&padrao()), OpcaoAdiar::Depois { minutes: 30 });
    let mut seis = padrao();
    seis.push(OpcaoAdiar::Depois { minutes: 30 });
    assert_eq!(proxima_candidata(&seis), em("saturday", "09:00"));
    assert_eq!(com_quando(&OpcaoAdiar::Depois { minutes: 90 }, "friday", 90, "07:30"), Some(em("friday", "07:30")));
    assert_eq!(com_quando(&em("today", "18:00"), "after", 45, "18:00"), Some(OpcaoAdiar::Depois { minutes: 45 }));
    assert_eq!(com_quando(&em("today", "18:00"), "monday", 45, "x"), Some(em("monday", "18:00")));
    assert_eq!(dividir_minutos(120), (2, 60));
    assert_eq!(dividir_minutos(2880), (2, 1440));
    assert_eq!(dividir_minutos(90), (90, 1));
}

fn configuracoes(opcoes: Vec<OpcaoAdiar>) -> Harness<'static, Desktop> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 4000.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste de interface sem pasta local".into()), None);
        app.motion_on = false;
        app.page = Page::Settings;
        app
    });
    let mut p = h.state_mut().padroes();
    p.extras.opcoes_adiar = opcoes;
    h.state_mut().save_padroes(p);
    h.run_steps(6);
    h
}

#[test]
fn adicionar_a_ultima_fica_embaixo_ate_o_foco_sair() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    // Uma a menos que o limite; a próxima oferecida é "Daqui a 30 minutos", que ordena primeiro.
    let mut sete = padrao();
    sete.extend([em("saturday", "09:00"), OpcaoAdiar::Depois { minutes: 24 * 60 }]);
    sete.truncate(MAX_OPCOES - 1);
    let mut h = configuracoes(sete);
    assert_eq!(h.state_mut().padroes().extras.opcoes_adiar.len(), MAX_OPCOES - 1);
    let rotulo = format!("+  {ADICIONAR}");
    h.get_by_label(&rotulo).click();
    h.run_steps(4);
    let opcoes = h.state_mut().padroes().extras.opcoes_adiar;
    assert_eq!(opcoes.len(), MAX_OPCOES);
    assert_eq!(opcoes.last(), Some(&OpcaoAdiar::Depois { minutes: 30 }), "fica embaixo enquanto o ponteiro está na lista");
    assert!(h.query_by_label(&rotulo_remover(MAX_OPCOES)).is_some(), "a oitava linha existe");
    assert!(h.query_by_label(&format!("Até {MAX_OPCOES} opções")).is_some());
    // No limite o botão não faz nada (e continua lá, sem perder o foco nem reordenar).
    h.get_by_label(&rotulo).click();
    h.run_steps(4);
    assert_eq!(h.state_mut().padroes().extras.opcoes_adiar.len(), MAX_OPCOES);
    assert_eq!(h.state_mut().padroes().extras.opcoes_adiar.last(), Some(&OpcaoAdiar::Depois { minutes: 30 }));
    // O ponteiro e o foco saem da lista: agora ordena como o menu, 30 minutos primeiro.
    h.input_mut().events.push(egui::Event::PointerMoved(pos2(5.0, 5.0)));
    h.ctx.memory_mut(|m| if let Some(id) = m.focused() { m.surrender_focus(id) });
    h.run_steps(4);
    assert_eq!(h.state_mut().padroes().extras.opcoes_adiar.first(), Some(&OpcaoAdiar::Depois { minutes: 30 }));
}

#[test]
fn remover_e_redefinir_pela_tela() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = configuracoes(padrao());
    let redefinir = crate::desktop::ajustes::redefinir::rotulo_redefinir("opções de adiar");
    assert!(h.query_by_label(&redefinir).is_none(), "no padrão, sem botão de redefinir");
    h.get_by_label(&rotulo_remover(1)).click();
    h.run_steps(4);
    assert_eq!(h.state_mut().padroes().extras.opcoes_adiar.len(), 4);
    h.get_by_label(&redefinir).click();
    h.run_steps(4);
    assert!(igual_ao_padrao(&h.state_mut().padroes().extras.opcoes_adiar));
}

fn conversa(id: &str) -> crate::threads::Thread {
    serde_json::from_value(serde_json::json!({
        "id": id, "title": "Alfa conversa", "project": "rizoma",
        "target": {"kind": "cli", "label": "Claude Code"}, "cwd": "",
        "messages": [{"role": "user", "text": "oi", "ok": true}],
    }))
    .unwrap()
}

#[test]
fn menu_adiar_da_barra_usa_as_opcoes_salvas() {
    let mut h = Harness::builder().with_size(vec2(1280.0, 850.0)).build_eframe(|cc| {
        let mut app = Desktop::new(cc, Err("teste sem pasta local".into()), None);
        app.motion_on = false;
        app.threads.push(conversa("t1"));
        app
    });
    let mut p = h.state_mut().padroes();
    p.extras.opcoes_adiar = vec![OpcaoAdiar::Depois { minutes: 45 }];
    h.state_mut().save_padroes(p);
    h.run_steps(6);
    h.get_by_label_contains("Alfa conversa").click_secondary();
    h.run_steps(3);
    h.get_by_label_contains("Adiar").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("Daqui a 1 hora").is_none(), "o padrão antigo não aparece");
    let antes = crate::desktop::t3::stamp_ms(&crate::local::now_stamp());
    h.get_by_label_contains("Daqui a 45 minutos").click();
    h.run_steps(3);
    let ate = h.state().threads[0].snoozed_until;
    assert!(ate >= antes + 45 * 60_000 && ate <= antes + 46 * 60_000 + 5_000, "acorda daqui a 45 minutos: {ate} vs {antes}");
}
