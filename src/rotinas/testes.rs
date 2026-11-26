use super::*;
use crate::agenda::{self, Estado};
use std::path::{Path, PathBuf};

const BRT: i64 = -3 * 3600;
const HORA: i64 = 3_600_000;
const DIA: i64 = 86_400_000;
/// 2026-11-19 (quinta) 10:00 UTC = 07:00 em Brasília.
const QUI_7H: i64 = 1_795_082_400_000;

struct Pasta(PathBuf);

impl Pasta {
    fn nova(nome: &str) -> Self {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("rizoma-rotinas-{nome}-{}-{n}-{}", std::process::id(), crate::threads::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn motor(&self, agora_ms: i64) -> Motor {
        Motor::abrir_com(&self.0, Box::new(|_| BRT), agora_ms)
    }

    fn arquivo(&self) -> PathBuf {
        self.0.join(armazem::ARQUIVO)
    }
}

impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dias(marcados: &[usize]) -> [bool; 7] {
    std::array::from_fn(|d| marcados.contains(&d))
}

fn diario(hora: u8, minuto: u8, marcados: &[usize]) -> Gatilho {
    Gatilho::Diario { hora, minuto, dias: dias(marcados) }
}

fn rotina(id: &str, gatilho: Gatilho) -> Rotina {
    Rotina {
        id: id.into(),
        nome: format!("Rotina {id}"),
        ativa: true,
        agente: Agente { cli: "claude".into(), ..Default::default() },
        projeto: Some(r"C:\projetos\rizoma".into()),
        instrucoes: "revise".into(),
        gatilho,
        ..Default::default()
    }
}

const TODOS: [usize; 7] = [0, 1, 2, 3, 4, 5, 6];

#[test]
fn proxima_execucao_de_cada_gatilho() {
    let p = Pasta::nova("proxima");
    let mut m = p.motor(QUI_7H);
    for (id, g) in [
        ("manual", Gatilho::Manual),
        ("abrir", Gatilho::AoAbrirApp),
        ("intervalo", Gatilho::Intervalo { minutos: 90 }),
        ("hoje", diario(9, 30, &TODOS)),
        ("amanha", diario(6, 0, &TODOS)),
        ("semana", diario(8, 0, &[1])),
        ("mesma-quinta", diario(6, 0, &[4])),
        ("unica", Gatilho::Unica { quando_ms: QUI_7H + 5 * HORA }),
        ("cron", Gatilho::Cron { expressao: "15 7 * * 5".into() }),
    ] {
        m.salvar_em(rotina(id, g), QUI_7H).unwrap();
    }
    let proxima = |id: &str| m.proxima(id, QUI_7H);
    assert_eq!(proxima("manual"), None);
    assert_eq!(proxima("abrir"), None);
    assert_eq!(proxima("intervalo"), Some(QUI_7H + 90 * 60_000));
    assert_eq!(proxima("hoje"), Some(QUI_7H + 150 * 60_000));
    assert_eq!(proxima("amanha"), Some(QUI_7H + DIA - HORA), "06:00 de hoje já passou: vira o dia");
    assert_eq!(proxima("semana"), Some(QUI_7H + 4 * DIA + HORA), "quinta -> segunda 08:00");
    assert_eq!(proxima("mesma-quinta"), Some(QUI_7H + 7 * DIA - HORA), "vira a semana");
    assert_eq!(proxima("unica"), Some(QUI_7H + 5 * HORA));
    assert_eq!(proxima("cron"), Some(QUI_7H + DIA + 15 * 60_000), "sexta 07:15");
}

#[test]
fn o_horario_e_o_do_relogio_local_na_virada_do_dia() {
    // 23:30 em Brasília de quinta já é sexta em UTC: o dia que vale é o local.
    let quinta_2330 = QUI_7H + 16 * HORA + 30 * 60_000;
    let p = Pasta::nova("fuso");
    let mut m = p.motor(quinta_2330);
    m.salvar_em(rotina("qui", diario(23, 45, &[4])), quinta_2330).unwrap();
    m.salvar_em(rotina("sex", diario(0, 15, &[5])), quinta_2330).unwrap();
    assert_eq!(m.proxima("qui", quinta_2330), Some(quinta_2330 + 15 * 60_000));
    assert_eq!(m.proxima("sex", quinta_2330), Some(quinta_2330 + 45 * 60_000));
    assert_eq!(m.tick(quinta_2330 + 15 * 60_000).len(), 1);
    assert_eq!(m.pedidos()[0].rotina_id, "qui");
}

#[test]
fn horario_de_verao_mantem_o_relogio_de_parede() {
    let regra = crate::automacoes::fuso::regra_eua(-5 * 3600);
    let g = diario(9, 0, &TODOS);
    // 2026-03-07 23:30 UTC; no dia 8 o horário de verão começa: 09:00 passa a ser 13:00 UTC.
    let agora = 1_772_926_200_000;
    let q = calendario::Quando { gatilho: &g, intervalo_ms: 0, ultimo_ms: agora, recuperar: false };
    assert_eq!(q.proxima_no_fuso(agora, &regra), Some(1_772_974_800_000));
}

#[test]
fn tick_dispara_uma_vez_e_cria_o_pedido() {
    let p = Pasta::nova("tick");
    let mut m = p.motor(QUI_7H);
    m.salvar_em(rotina("a", diario(7, 5, &TODOS)), QUI_7H).unwrap();
    assert!(m.tick(QUI_7H + 1_000).is_empty());
    let ids = m.tick(QUI_7H + 5 * 60_000);
    assert_eq!(ids.len(), 1);
    let pedidos = m.pedidos();
    assert_eq!((pedidos[0].execucao_id.as_str(), pedidos[0].rotina_id.as_str(), pedidos[0].origem), (ids[0].as_str(), "a", Origem::Agenda));
    assert!(m.pedidos().is_empty(), "o pedido é entregue uma vez");
    for s in 1..30 {
        assert!(m.tick(QUI_7H + 5 * 60_000 + s * 1_000).is_empty());
    }
    let execucoes = m.execucoes(Some("a"), 10);
    assert_eq!((execucoes.len(), execucoes[0].estado), (1, EstadoExecucao::NaFila));
}

#[test]
fn tick_ocioso_nao_rele_nem_regrava_o_arquivo() {
    let p = Pasta::nova("ocioso");
    let mut m = p.motor(QUI_7H);
    m.salvar_em(rotina("a", diario(23, 0, &TODOS)), QUI_7H).unwrap();
    m.tick(QUI_7H + 1_000);
    let (lidas, gravado) = (m.leituras, std::fs::metadata(p.arquivo()).unwrap().modified().unwrap());
    for s in 2..300 {
        m.tick(QUI_7H + s * 1_000);
    }
    assert_eq!(m.leituras, lidas);
    assert_eq!(std::fs::metadata(p.arquivo()).unwrap().modified().unwrap(), gravado);
}

#[test]
fn execucao_rodando_vira_perdida_ao_reabrir() {
    let p = Pasta::nova("queda");
    {
        let mut m = p.motor(QUI_7H);
        m.salvar_em(rotina("a", Gatilho::Manual), QUI_7H).unwrap();
        let id = m.rodar_agora("a").unwrap();
        // A janela mandou o turno e o app fechou no meio.
        agenda::modify(&p.arquivo(), "a", |a| {
            a.mark_running(QUI_7H);
            let r = a.runs.iter_mut().find(|r| r.id == id).unwrap();
            (r.status, r.thread) = (agenda::Status::Rodando, "t1".into());
        })
        .unwrap();
    }
    let mut m = p.motor(QUI_7H + HORA);
    let e = &m.execucoes(Some("a"), 10)[0];
    assert_eq!((e.estado, e.detalhe, e.fim_ms), (EstadoExecucao::Perdida, Detalhe::Interrompida, Some(QUI_7H + HORA)));
    let s = m.situacao("a").unwrap();
    assert_eq!((s.ultimo_estado, s.ultimo_erro.as_str(), s.vezes), (Estado::Failed, agenda::INTERRUPTED_ERROR, 1));
    assert_eq!(m.perdidas_na_abertura().len(), 1, "a janela pode retomar o que ainda tem thread");
    assert!(m.tick(QUI_7H + HORA).is_empty(), "perdida não roda de novo sozinha");
}

#[test]
fn pedido_que_nunca_chegou_a_uma_thread_vira_perdida_ao_reabrir() {
    let p = Pasta::nova("fila");
    {
        let mut m = p.motor(QUI_7H);
        m.salvar_em(rotina("a", Gatilho::Manual), QUI_7H).unwrap();
        m.rodar_agora("a").unwrap();
    }
    let m = p.motor(QUI_7H + HORA);
    assert_eq!(m.execucoes(None, 5)[0].estado, EstadoExecucao::Perdida);
}

#[test]
fn app_fechado_por_dias_registra_uma_perdida_sem_rajada() {
    let p = Pasta::nova("rajada");
    {
        let mut m = p.motor(QUI_7H);
        m.salvar_em(rotina("diaria", diario(8, 0, &TODOS)), QUI_7H).unwrap();
        m.salvar_em(rotina("intervalo", Gatilho::Intervalo { minutos: 30 }), QUI_7H).unwrap();
        m.salvar_em(rotina("unica", Gatilho::Unica { quando_ms: QUI_7H + HORA }), QUI_7H).unwrap();
    }
    let volta = QUI_7H + 5 * DIA;
    let mut m = p.motor(volta);
    assert!(m.tick(volta).is_empty(), "nada roda em rajada");
    assert!(m.pedidos().is_empty());
    for id in ["diaria", "intervalo", "unica"] {
        let e = m.execucoes(Some(id), 10);
        assert_eq!(e.len(), 1, "{id}: uma perdida só");
        assert_eq!((e[0].estado, e[0].detalhe), (EstadoExecucao::Perdida, Detalhe::Nenhum), "{id}");
    }
    assert!(m.proxima("diaria", volta).unwrap() > volta);
    assert_eq!(m.proxima("intervalo", volta), Some(volta + 30 * 60_000), "o intervalo recomeça de agora");
    assert_eq!(m.proxima("unica", volta), None);
    assert!(m.tick(volta + 11 * 60_000).is_empty());
}

#[test]
fn com_recuperar_o_horario_perdido_roda_uma_vez() {
    let p = Pasta::nova("recuperar");
    {
        let mut m = p.motor(QUI_7H);
        let mut r = rotina("a", diario(8, 0, &TODOS));
        r.opcoes.recuperar = true;
        m.salvar_em(r, QUI_7H).unwrap();
    }
    let volta = QUI_7H + 3 * DIA + 5 * HORA;
    let mut m = p.motor(volta);
    assert_eq!(m.tick(volta).len(), 1);
    assert_eq!(m.pedidos()[0].origem, Origem::Recuperada);
    assert!(m.tick(volta + 60_000).is_empty());
}

#[test]
fn ao_abrir_dispara_uma_vez_por_abertura() {
    let p = Pasta::nova("abrir");
    {
        let mut m = p.motor(QUI_7H);
        m.salvar_em(rotina("a", Gatilho::AoAbrirApp), QUI_7H).unwrap();
    }
    let mut m = p.motor(QUI_7H + HORA);
    assert_eq!(m.tick(QUI_7H + HORA).len(), 1);
    assert_eq!(m.pedidos()[0].origem, Origem::AoAbrir);
    assert!(m.tick(QUI_7H + 2 * HORA).is_empty());
}

#[test]
fn pausada_nao_dispara_e_ligar_nao_recupera_o_que_passou() {
    let p = Pasta::nova("pausa");
    let mut m = p.motor(QUI_7H);
    m.salvar_em(rotina("a", diario(7, 5, &TODOS)), QUI_7H).unwrap();
    m.ativar("a", false).unwrap();
    assert_eq!(m.proxima("a", QUI_7H), None);
    assert!(m.tick(QUI_7H + 10 * 60_000).is_empty());
    m.ativar("a", true).unwrap();
    assert!(m.rotinas()[0].ativa);
    let agora = crate::threads::now_ms() as i64;
    assert!(m.proxima("a", agora).unwrap() > agora);
    assert!(m.ativar("sumiu", true).is_err());
}

#[test]
fn rodar_agora_recusa_repetir_e_cancelar_pede_para_parar() {
    let p = Pasta::nova("agora");
    let mut m = p.motor(QUI_7H);
    m.salvar_em(rotina("a", Gatilho::Manual), QUI_7H).unwrap();
    let id = m.rodar_agora("a").unwrap();
    assert_eq!(m.rodar_agora("a").unwrap_err(), crate::automacoes::rascunho::ERRO_JA_RODANDO);
    m.cancelar(&id).unwrap();
    assert!(m.pedidos().is_empty(), "o pedido cancelado não sai");
    assert_eq!(m.cancelamentos()[0].id, id);
    assert_eq!(m.execucoes(None, 5)[0].estado, EstadoExecucao::Cancelada);
    assert!(m.cancelar(&id).is_err());
    assert!(m.rodar_agora("a").is_ok());
    assert!(m.rodar_agora("sumiu").is_err());
}

#[test]
fn execucao_que_passa_do_prazo_falha_e_e_parada() {
    let p = Pasta::nova("prazo");
    let mut m = p.motor(QUI_7H);
    let mut r = rotina("a", Gatilho::Manual);
    r.opcoes.prazo_min = 10;
    m.salvar_em(r, QUI_7H).unwrap();
    agenda::modify(&p.arquivo(), "a", |a| a.push_run(agenda::Execucao { at_ms: QUI_7H, status: agenda::Status::Rodando, thread: "t1".into(), ..Default::default() })).unwrap();
    m.tick(QUI_7H + 9 * 60_000);
    assert!(m.cancelamentos().is_empty());
    m.tick(QUI_7H + 11 * 60_000);
    assert_eq!(m.cancelamentos().len(), 1);
    let e = &m.execucoes(Some("a"), 1)[0];
    assert_eq!(e.estado, EstadoExecucao::Falhou);
    assert!(e.erro.as_deref().unwrap().contains("prazo"));
}

#[test]
fn rotina_ainda_rodando_pula_a_ocorrencia_seguinte() {
    let p = Pasta::nova("aberta");
    let mut m = p.motor(QUI_7H);
    m.salvar_em(rotina("a", Gatilho::Intervalo { minutos: 10 }), QUI_7H).unwrap();
    agenda::modify(&p.arquivo(), "a", |a| a.push_run(agenda::Execucao { at_ms: QUI_7H, status: agenda::Status::Rodando, thread: "t1".into(), ..Default::default() })).unwrap();
    assert!(m.tick(QUI_7H + 10 * 60_000).is_empty());
    let e = &m.execucoes(Some("a"), 1)[0];
    assert_eq!((e.estado, e.detalhe), (EstadoExecucao::Cancelada, Detalhe::Pulada));
}

#[test]
fn salvar_valida_e_completa_a_rotina() {
    let p = Pasta::nova("salvar");
    let mut m = p.motor(QUI_7H);
    let ruim = |f: &dyn Fn(&mut Rotina)| {
        let mut r = rotina("", Gatilho::Manual);
        f(&mut r);
        r
    };
    for r in [
        ruim(&|r| r.instrucoes = "  ".into()),
        ruim(&|r| r.projeto = None),
        ruim(&|r| r.agente.cli = "outro".into()),
        ruim(&|r| r.gatilho = Gatilho::Intervalo { minutos: 0 }),
        ruim(&|r| r.gatilho = diario(24, 0, &TODOS)),
        ruim(&|r| r.gatilho = diario(7, 0, &[])),
        ruim(&|r| r.gatilho = Gatilho::Unica { quando_ms: QUI_7H - 1 }),
        ruim(&|r| r.gatilho = Gatilho::Cron { expressao: "nunca".into() }),
    ] {
        assert!(m.salvar_em(r.clone(), QUI_7H).is_err(), "{r:?}");
    }
    assert!(m.rotinas().is_empty());
    let mut r = ruim(&|r| r.nome = String::new());
    r.destino = Destino::Memoria;
    m.salvar_em(r, QUI_7H).unwrap();
    let salva = m.rotinas()[0].clone();
    assert!(!salva.id.is_empty());
    assert_eq!((salva.nome.as_str(), salva.criada_ms, salva.atualizada_ms, &salva.destino), ("revise", QUI_7H, QUI_7H, &Destino::Memoria));
    // Editar mantém a criação.
    m.salvar_em(Rotina { nome: "Outro".into(), ..salva.clone() }, QUI_7H + HORA).unwrap();
    assert_eq!((m.rotinas().len(), m.rotinas()[0].criada_ms, m.rotinas()[0].atualizada_ms), (1, QUI_7H, QUI_7H + HORA));
    m.apagar(&salva.id).unwrap();
    assert!(m.rotinas().is_empty());
    assert!(m.apagar(&salva.id).is_err());
}

#[test]
fn o_motor_e_a_tela_enxergam_a_mesma_rotina() {
    let p = Pasta::nova("ponte");
    let mut m = p.motor(QUI_7H);
    let mut r = rotina("a", diario(9, 30, &[1, 3]));
    r.agente = Agente { cli: "codex".into(), modelo: Some("gpt-5.5".into()), esforco: Some("high".into()) };
    r.opcoes.prazo_min = 7;
    m.salvar_em(r.clone(), QUI_7H).unwrap();
    let tela = agenda::load(&p.arquivo());
    assert_eq!((tela[0].cli.as_str(), tela[0].project.as_str(), tela[0].folder.as_str(), tela[0].effort.as_str()), ("Codex CLI", "rizoma", r"C:\projetos\rizoma", "high"));
    assert!(tela[0].new_thread);
    // A tela pausa: o motor vê e nada do que ela não mostra se perde.
    agenda::modify(&p.arquivo(), "a", |a| a.enabled = false).unwrap();
    m.tick(QUI_7H + 2_000);
    let depois = &m.rotinas()[0];
    assert!(!depois.ativa);
    assert_eq!((&depois.agente, &depois.gatilho, &depois.destino, depois.opcoes.prazo_min), (&r.agente, &r.gatilho, &r.destino, 7));
    for g in [Gatilho::Manual, Gatilho::AoAbrirApp, Gatilho::Intervalo { minutos: 45 }, Gatilho::Unica { quando_ms: QUI_7H + DIA }, Gatilho::Cron { expressao: "0 9 * * *".into() }] {
        for destino in [Destino::ThreadNova, Destino::Thread("t9".into()), Destino::Memoria] {
            let mut r = rotina("b", g.clone());
            r.destino = destino.clone();
            let registro = armazem::Registro { rotina: r, situacao: Default::default() };
            let volta = ponte::de_visao(&ponte::para_visao(&registro, []), Some(&registro));
            assert_eq!((&volta.rotina.gatilho, &volta.rotina.destino), (&g, &destino));
        }
    }
}

#[test]
fn migra_a_agenda_antiga_sem_mexer_nela() {
    let p = Pasta::nova("migra");
    let antigo = p.0.join(armazem::ARQUIVO_ANTIGO);
    let original = include_str!("../../tests/fixtures/agenda-v020.json");
    std::fs::write(&antigo, original).unwrap();
    let m = p.motor(QUI_7H);
    assert_eq!(std::fs::read_to_string(&antigo).unwrap(), original, "o arquivo antigo não muda");
    assert!(p.arquivo().exists());
    let r = m.rotinas();
    assert_eq!(r.len(), 5);
    assert_eq!(r[0].gatilho, diario(7, 30, &[1, 2, 3, 4, 5]));
    assert_eq!(r[0].destino, Destino::Thread("t1".into()));
    assert!(r[0].opcoes.recuperar, "a tarefa antiga recuperava ao abrir");
    assert_eq!((r[1].nome.as_str(), &r[1].gatilho, &r[1].destino), ("Revisão semanal", &diario(9, 0, &[1]), &Destino::ThreadNova));
    assert_eq!((r[1].agente.cli.as_str(), r[1].agente.modelo.as_deref(), r[1].opcoes.worktree, r[1].opcoes.branch_base.as_str()), ("codex", Some("gpt-5.5"), true, "main"));
    assert_eq!((r[2].gatilho.clone(), r[2].ativa, r[2].opcoes.sessao_nova), (Gatilho::Intervalo { minutos: 120 }, false, true));
    assert_eq!(r[3].gatilho, Gatilho::Unica { quando_ms: 1_796_000_000_000 });
    assert_eq!((r[4].gatilho.clone(), r[4].opcoes.com_app_fechado, r[4].opcoes.checkout.as_str()), (Gatilho::Cron { expressao: "0 8 * * 1-5".into() }, true, r"C:\projetos\site"));
    let execucoes = m.execucoes(Some("a1763100000000"), 10);
    assert_eq!(execucoes.iter().map(|e| (e.estado, e.origem)).collect::<Vec<_>>(), [(EstadoExecucao::Falhou, Origem::Manual), (EstadoExecucao::Concluida, Origem::Agenda)], "mais recentes primeiro");
    assert_eq!(m.situacao("a1763100000000").unwrap().vezes, 3);
    assert!(std::fs::read_to_string(p.arquivo()).unwrap().contains("\"sete\""), "a linha ilegível vai junto");
    // Reabrir não migra de novo por cima do que mudou.
    drop(m);
    let mut m = p.motor(QUI_7H);
    m.apagar("a1763000000000").unwrap();
    drop(m);
    assert_eq!(p.motor(QUI_7H).rotinas().len(), 4);
}

#[test]
fn gravacao_atomica_nao_deixa_o_arquivo_pela_metade() {
    use std::os::windows::fs::OpenOptionsExt;
    let p = Pasta::nova("atomica");
    let mut m = p.motor(QUI_7H);
    m.salvar_em(rotina("a", Gatilho::Manual), QUI_7H).unwrap();
    let antes = std::fs::read(p.arquivo()).unwrap();
    // Outro programa segura o arquivo (leitura liberada, troca não): a gravação falha inteira.
    let preso = std::fs::OpenOptions::new().read(true).share_mode(1).open(p.arquivo()).unwrap();
    assert!(m.salvar_em(rotina("b", Gatilho::Manual), QUI_7H).is_err());
    drop(preso);
    assert_eq!(std::fs::read(p.arquivo()).unwrap(), antes, "o conteúdo anterior continua inteiro");
    // v0.2.2: o motor vivo deixa o arquivo de presença `rotinas.janela` na pasta.
    assert_eq!(nomes(&p.0), ["rotinas.janela", armazem::ARQUIVO], "sem temporário sobrando");
    m.salvar_em(rotina("b", Gatilho::Manual), QUI_7H).unwrap();
    assert_eq!(m.rotinas().len(), 2);
}

#[test]
fn arquivo_ilegivel_e_guardado_antes_de_gravar_por_cima() {
    let p = Pasta::nova("ilegivel");
    std::fs::write(p.arquivo(), "{ isto quebrou").unwrap();
    let mut m = p.motor(QUI_7H);
    assert!(m.rotinas().is_empty());
    m.tick(QUI_7H);
    assert_eq!(std::fs::read_to_string(p.arquivo()).unwrap(), "{ isto quebrou", "abrir e conferir não mexem");
    m.salvar_em(rotina("a", Gatilho::Manual), QUI_7H).unwrap();
    assert_eq!(std::fs::read_to_string(p.0.join("rotinas.json.corrompido")).unwrap(), "{ isto quebrou");
}

#[test]
fn historico_tem_teto_e_vem_do_mais_recente() {
    let mut dados = armazem::Dados::default();
    for i in 0..HISTORICO as i64 + 10 {
        dados.registrar(Execucao { id: format!("x{i}"), rotina_id: "a".into(), inicio_ms: i, estado: if i == 0 { EstadoExecucao::Rodando } else { EstadoExecucao::Concluida }, ..Default::default() });
    }
    assert_eq!(dados.execucoes.len(), HISTORICO);
    assert_eq!(dados.execucoes[0].id, "x0", "a aberta fica");
    let p = Pasta::nova("historico");
    armazem::gravar(&p.arquivo(), &dados).unwrap();
    let mut m = p.motor(QUI_7H);
    m.tick(QUI_7H);
    let ultimas = m.execucoes(Some("a"), 2);
    assert_eq!(ultimas.iter().map(|e| e.inicio_ms).collect::<Vec<_>>(), [59, 58]);
}

#[test]
fn gatilhos_descritos_em_portugues() {
    let d = |g: Gatilho| descrever_no_fuso(&g, &|_| BRT);
    assert_eq!(d(diario(8, 0, &[1, 2, 3, 4, 5])), "Dias úteis às 08:00");
    assert_eq!(d(Gatilho::Intervalo { minutos: 120 }), "A cada 2 h");
    assert_eq!(d(Gatilho::Intervalo { minutos: 60 }), "A cada 1 h");
    assert_eq!(d(Gatilho::Intervalo { minutos: 15 }), "A cada 15 min");
    assert_eq!(d(Gatilho::Intervalo { minutos: 90 }), "A cada 1 h 30");
    assert_eq!(d(diario(9, 30, &[1, 3])), "Seg. e qua. às 09:30");
    assert_eq!(d(diario(9, 30, &[0, 2, 6])), "Ter., sáb. e dom. às 09:30");
    assert_eq!(d(diario(9, 30, &[5])), "Sex. às 09:30");
    assert_eq!(d(diario(10, 0, &[0, 6])), "Fins de semana às 10:00");
    assert_eq!(d(diario(0, 0, &TODOS)), "Todo dia às 00:00");
    assert_eq!(d(Gatilho::Manual), "Manual");
    assert_eq!(d(Gatilho::AoAbrirApp), "Ao abrir o Rizoma");
    assert_eq!(d(Gatilho::Unica { quando_ms: QUI_7H }), "Uma vez em 19/11/2026 às 07:00");
    assert_eq!(d(Gatilho::Cron { expressao: "0 9 * * 1".into() }), "Cron 0 9 * * 1");
}

#[test]
fn modelos_servem_para_comecar() {
    let lista = modelos();
    assert!((4..=6).contains(&lista.len()), "{}", lista.len());
    let p = Pasta::nova("modelos");
    let mut m = p.motor(QUI_7H);
    for mut r in lista {
        r.projeto = Some(r"C:\projetos\rizoma".into());
        m.salvar_em(r, QUI_7H).unwrap();
    }
    assert!(m.rotinas().iter().all(|r| r.agente.cli == "claude" && !r.nome.is_empty()));
}

#[test]
fn pendente_do_agendador_do_windows_roda_a_rotina() {
    let p = Pasta::nova("windows");
    let mut m = p.motor(QUI_7H);
    m.salvar_em(rotina("a", diario(23, 0, &TODOS)), QUI_7H - 2 * DIA).unwrap();
    agenda::modify(&p.arquivo(), "a", |a| a.last_ms = QUI_7H - 8 * HORA).unwrap();
    agenda::mark_pending(&p.0, "a").unwrap();
    // O horário de ontem já foi tratado: o pendente atrasado não repete.
    assert!(m.tick(QUI_7H).is_empty());
    agenda::modify(&p.arquivo(), "a", |a| a.last_ms = QUI_7H - 2 * DIA).unwrap();
    agenda::mark_pending(&p.0, "a").unwrap();
    assert_eq!(m.tick(QUI_7H + 2_000).len(), 1);
}

fn nomes(pasta: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(pasta).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}
