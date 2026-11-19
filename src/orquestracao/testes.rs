//! Testes da orquestração. Os casos vêm dos `*.test.ts` de `apps/server/src/orchestration-v2` do T3 Code
//! (recibos de comando e reuso de id, recusas do decisor, reidratação equivalente ao vivo, compactação, log cortado)
//! e da migração do `harness-threads.json`.

use super::{
    Comando, Envelope, Evento, Motor,
    decisor::decidir,
    motor::{Registro, mensagem_do_usuario},
    ponte,
};
use crate::threads::{Message, Role, Target, Thread};
use std::{fs, path::PathBuf};

fn pasta(nome: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-orq-{nome}-{}-{}", std::process::id(), crate::threads::now_ms()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn thread(id: &str) -> Thread {
    serde_json::from_str(&format!(r#"{{"id":"{id}","title":"Conversa {id}","project":"rizoma","target":{{"kind":"cli","label":"Claude Code"}},"created":"2026-11-19 09:00:00","updated":"2026-11-19 09:00:00"}}"#)).unwrap()
}

fn env(id: &str, comando: Comando) -> Envelope {
    Envelope { id: id.into(), comando }
}

fn turno_aberto(at: &str) -> Message {
    Message { role: Role::Agent, at: at.into(), ok: None, ..Default::default() }
}

fn turno_pronto(texto: &str) -> Message {
    Message { role: Role::Agent, text: texto.into(), ok: Some(true), ..Default::default() }
}

#[test]
fn comandos_viram_eventos_e_a_projecao_segue() {
    let mut m = Motor::em_memoria();
    m.despachar(env("c1", Comando::CriarThread { thread: thread("a") })).unwrap();
    m.despachar(env("c2", Comando::RenomearThread { id: "a".into(), title: "  Revisar o menu ".into(), titled: true })).unwrap();
    m.despachar(env("c3", Comando::EnviarMensagem { id: "a".into(), mensagem: mensagem_do_usuario("Revise o menu", "2026-11-19 09:01:00") })).unwrap();
    m.despachar(env("c4", Comando::IniciarTurno { id: "a".into(), mensagem: turno_aberto("2026-11-19 09:01:01") })).unwrap();
    m.despachar(env("c5", Comando::FinalizarTurno { id: "a".into(), index: 1, mensagem: turno_pronto("Feito") })).unwrap();
    m.despachar(env("c6", Comando::FixarThread { id: "a".into(), fixada: true })).unwrap();
    m.despachar(env("c7", Comando::ArquivarThread { id: "a".into(), arquivada: true })).unwrap();
    let t = &m.threads()[0];
    assert_eq!(t.title, "Revisar o menu");
    assert!(t.titled && t.archived && !t.pinned, "arquivar solta a fixação");
    assert_eq!(t.updated, "2026-11-19 09:01:01");
    assert_eq!(t.messages.len(), 2);
    assert_eq!(t.messages[1].text, "Feito");
    assert_eq!(t.messages[1].ok, Some(true));
    assert_eq!(m.seq(), 7);
}

#[test]
fn decisor_recusa_o_que_o_t3_recusa() {
    let mut m = Motor::em_memoria();
    m.despachar(env("c1", Comando::CriarThread { thread: thread("a") })).unwrap();
    let recusa = |m: &mut Motor, id: &str, c: Comando| m.despachar(env(id, c)).unwrap_err().codigo;
    assert_eq!(recusa(&mut m, "r1", Comando::CriarThread { thread: thread("a") }), "thread_ja_existe");
    assert_eq!(recusa(&mut m, "r2", Comando::CriarThread { thread: Thread { title: "  ".into(), ..thread("b") } }), "titulo_vazio");
    assert_eq!(recusa(&mut m, "r3", Comando::CriarThread { thread: Thread { id: String::new(), ..thread("b") } }), "id_vazio");
    assert_eq!(recusa(&mut m, "r4", Comando::RenomearThread { id: "x".into(), title: "t".into(), titled: true }), "thread_inexistente");
    assert_eq!(recusa(&mut m, "r5", Comando::RenomearThread { id: "a".into(), title: " ".into(), titled: true }), "titulo_vazio");
    assert_eq!(recusa(&mut m, "r6", Comando::EnviarMensagem { id: "a".into(), mensagem: mensagem_do_usuario("   ", "") }), "mensagem_vazia");
    assert_eq!(recusa(&mut m, "r7", Comando::EnviarMensagem { id: "a".into(), mensagem: turno_pronto("oi") }), "papel_invalido");
    assert_eq!(recusa(&mut m, "r8", Comando::FinalizarTurno { id: "a".into(), index: 0, mensagem: turno_pronto("x") }), "sem_turno");
    assert_eq!(recusa(&mut m, "r9", Comando::IniciarTurno { id: "a".into(), mensagem: turno_pronto("x") }), "turno_invalido");
    m.despachar(env("c2", Comando::IniciarTurno { id: "a".into(), mensagem: turno_aberto("t") })).unwrap();
    assert_eq!(recusa(&mut m, "r10", Comando::IniciarTurno { id: "a".into(), mensagem: turno_aberto("t") }), "turno_em_andamento", "um turno aberto por conversa");
    assert_eq!(recusa(&mut m, "r11", Comando::EnviarMensagem { id: "a".into(), mensagem: mensagem_do_usuario("oi", "") }), "turno_em_andamento");
    assert_eq!(recusa(&mut m, "r12", Comando::FinalizarTurno { id: "a".into(), index: 0, mensagem: Message { ok: None, ..turno_pronto("x") } }), "turno_invalido");
    assert_eq!(recusa(&mut m, "r13", Comando::GravarMensagem { id: "a".into(), index: 9, mensagem: turno_pronto("x") }), "indice_invalido");
    assert_eq!(m.seq(), 2, "recusa não grava nada");
    assert_eq!(m.threads().len(), 1);
}

#[test]
fn o_mesmo_id_de_comando_vale_uma_vez_e_outra_conversa_e_recusada() {
    let mut m = Motor::em_memoria();
    let r1 = m.despachar(env("c1", Comando::CriarThread { thread: thread("a") })).unwrap();
    let r2 = m.despachar(env("c1", Comando::CriarThread { thread: thread("a") })).unwrap();
    assert_eq!(r1, r2, "reenvio devolve o recibo antigo");
    assert_eq!(m.seq(), 1);
    assert_eq!(m.threads().len(), 1);
    let erro = m.despachar(env("c1", Comando::CriarThread { thread: thread("b") })).unwrap_err();
    assert_eq!(erro.codigo, "comando_reutilizado");
    assert_eq!(m.threads().len(), 1);
    // A recusa também vira recibo: o mesmo id recusado de novo dá a mesma recusa, sem reavaliar.
    let primeira = m.despachar(env("c9", Comando::RemoverThread { id: "zzz".into() })).unwrap_err();
    let segunda = m.despachar(env("c9", Comando::RemoverThread { id: "zzz".into() })).unwrap_err();
    assert_eq!(primeira.texto, segunda.texto);
    assert!(!m.recibo("c9").unwrap().aceito);
}

#[test]
fn reidratar_do_log_da_a_mesma_projecao_do_ao_vivo() {
    let dir = pasta("reidratar");
    let log = dir.join("t.eventos.jsonl");
    let mut vivo = Motor::abrir(&log);
    vivo.despachar(env("c1", Comando::CriarThread { thread: thread("a") })).unwrap();
    vivo.despachar(env("c2", Comando::CriarThread { thread: thread("b") })).unwrap();
    vivo.despachar(env("c3", Comando::EnviarMensagem { id: "a".into(), mensagem: mensagem_do_usuario("Olá, ação não é fé", "2026-11-19 10:00:00") })).unwrap();
    vivo.despachar(env("c4", Comando::IniciarTurno { id: "a".into(), mensagem: turno_aberto("2026-11-19 10:00:01") })).unwrap();
    vivo.despachar(env("c5", Comando::RenomearThread { id: "b".into(), title: "Outra".into(), titled: true })).unwrap();
    vivo.despachar(env("c6", Comando::RemoverThread { id: "b".into() })).unwrap();
    let reaberto = Motor::abrir(&log);
    assert_eq!(reaberto.threads(), vivo.threads());
    assert_eq!(reaberto.seq(), vivo.seq());
    assert!(reaberto.recibo("c3").is_some(), "os recibos também voltam");
    let mut de_novo = reaberto;
    let r = de_novo.despachar(env("c3", Comando::EnviarMensagem { id: "a".into(), mensagem: mensagem_do_usuario("repetida", "") })).unwrap();
    assert_eq!(r.seq, 3, "reenviar depois de reabrir não repete o efeito");
    assert_eq!(de_novo.threads()[0].messages.len(), 2);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn progresso_do_turno_grava_so_o_acrescimo_e_volta_igual() {
    let dir = pasta("acrescimo");
    let log = dir.join("t.eventos.jsonl");
    let mut m = Motor::abrir(&log);
    m.despachar(env("c1", Comando::CriarThread { thread: thread("a") })).unwrap();
    m.despachar(env("c2", Comando::IniciarTurno { id: "a".into(), mensagem: turno_aberto("t") })).unwrap();
    let mut texto = String::new();
    for (i, parte) in ["Primeiro ", "trecho é ", "ação, ", "fim."].iter().enumerate() {
        texto.push_str(parte);
        let msg = Message { text: texto.clone(), ..turno_aberto("t") };
        m.despachar(env(&format!("p{i}"), Comando::AtualizarTurno { id: "a".into(), index: 0, mensagem: msg })).unwrap();
    }
    m.despachar(env("fim", Comando::FinalizarTurno { id: "a".into(), index: 0, mensagem: Message { text: texto.clone(), ..turno_pronto("") } })).unwrap();
    let bruto = fs::read_to_string(&log).unwrap();
    assert!(bruto.contains("\"texto_apos\":9"), "o segundo trecho grava só o que veio depois de 9 bytes: {bruto}");
    assert_eq!(bruto.matches("Primeiro ").count(), 1, "o começo do texto não é regravado");
    let reaberto = Motor::abrir(&log);
    assert_eq!(reaberto.threads()[0].messages[0].text, "Primeiro trecho é ação, fim.");
    assert_eq!(reaberto.threads()[0].messages[0].ok, Some(true));
    assert_eq!(reaberto.threads(), m.threads());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn linha_cortada_no_fim_do_log_e_descartada_e_o_proximo_registro_nao_gruda() {
    let dir = pasta("cortada");
    let log = dir.join("t.eventos.jsonl");
    let mut m = Motor::abrir(&log);
    m.despachar(env("c1", Comando::CriarThread { thread: thread("a") })).unwrap();
    m.despachar(env("c2", Comando::CriarThread { thread: thread("b") })).unwrap();
    drop(m);
    let mut bruto = fs::read_to_string(&log).unwrap();
    let corte = bruto.len() - 40;
    bruto.truncate(corte); // a queda no meio da gravação do segundo registro
    fs::write(&log, &bruto).unwrap();
    let mut m = Motor::abrir(&log);
    assert_eq!(m.descartadas, 1);
    assert_eq!(m.threads().len(), 1, "o comando cortado não aconteceu, inteiro");
    m.despachar(env("c3", Comando::CriarThread { thread: thread("c") })).unwrap();
    let m = Motor::abrir(&log);
    assert_eq!(m.threads().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["a", "c"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn evento_de_conversa_que_nao_existe_e_ignorado_na_reidratacao() {
    let dir = pasta("fantasma");
    let log = dir.join("t.eventos.jsonl");
    let registro = Registro {
        seq: 1,
        em: "x".into(),
        cmd: "c1".into(),
        thread: "nao-existe".into(),
        nome: "arquivar_thread".into(),
        eventos: vec![Evento::ThreadArquivada { id: "nao-existe".into(), arquivada: true }, Evento::MensagensTruncadas { id: "nao-existe".into(), len: 0 }],
    };
    fs::write(&log, format!("{}\n", serde_json::to_string(&registro).unwrap())).unwrap();
    let m = Motor::abrir(&log);
    assert!(m.threads().is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn compactar_deixa_uma_base_e_a_sequencia_continua() {
    let dir = pasta("compactar");
    let log = dir.join("t.eventos.jsonl");
    let mut m = Motor::abrir(&log);
    m.despachar(env("c1", Comando::CriarThread { thread: thread("a") })).unwrap();
    for i in 0..20 {
        m.despachar(env(&format!("m{i}"), Comando::GravarMensagem { id: "a".into(), index: i, mensagem: turno_pronto(&format!("resposta {i}")) })).unwrap();
    }
    let antes = m.threads().to_vec();
    let seq_antes = m.seq();
    m.compactar().unwrap();
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 1);
    assert!(m.seq() > seq_antes);
    m.despachar(env("depois", Comando::RenomearThread { id: "a".into(), title: "Depois".into(), titled: true })).unwrap();
    let reaberto = Motor::abrir(&log);
    assert_eq!(reaberto.threads()[0].messages, antes[0].messages);
    assert_eq!(reaberto.threads()[0].title, "Depois");
    assert_eq!(reaberto.seq(), m.seq());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn alinhar_com_a_lista_da_tela_usa_os_comandos_certos() {
    let dir = pasta("alinhar");
    let log = dir.join("t.eventos.jsonl");
    let mut m = Motor::abrir(&log);
    let mut tela = vec![thread("a"), thread("b"), thread("c")];
    m.reconciliar(&mut tela);
    assert_eq!(m.threads(), tela.as_slice());
    // A pessoa manda uma mensagem, o agente começa, a conversa b é renomeada e c arquivada.
    tela[0].messages.push(mensagem_do_usuario("Oi", "2026-11-19 11:00:00"));
    tela[0].messages.push(turno_aberto("2026-11-19 11:00:01"));
    tela[0].updated = "2026-11-19 11:00:01".into();
    tela[1].title = "Nome novo".into();
    tela[1].titled = true;
    tela[2].archived = true;
    m.reconciliar(&mut tela);
    assert_eq!(m.threads(), tela.as_slice());
    // Progresso do turno, depois o fim com sessão e contadores (metadados).
    tela[0].messages[1].text = "Pensando".into();
    m.reconciliar(&mut tela);
    assert_eq!(m.threads(), tela.as_slice());
    tela[0].messages[1] = turno_pronto("Pensando… pronto");
    tela[0].session = Some("sessao-1".into());
    tela[0].adds = 12;
    m.reconciliar(&mut tela);
    assert_eq!(m.threads(), tela.as_slice());
    // Remoção, ordem trocada, histórico encolhido e fila.
    tela.remove(2);
    tela.reverse();
    tela[1].messages.truncate(1);
    tela[1].queue.push(crate::threads::Queued { text: "depois".into(), ..Default::default() });
    m.reconciliar(&mut tela);
    assert_eq!(m.threads(), tela.as_slice());
    let bruto = fs::read_to_string(&log).unwrap();
    let registros: Vec<Registro> = bruto.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let nomes: Vec<&str> = registros.iter().map(|r| r.nome.as_str()).collect();
    assert_eq!(Motor::abrir(&log).threads(), tela.as_slice(), "e o log reidrata igual à tela");
    let _ = fs::remove_dir_all(&dir);
    for esperado in ["criar_thread", "enviar_mensagem", "iniciar_turno", "renomear_thread", "arquivar_thread", "atualizar_turno", "finalizar_turno", "remover_thread", "reordenar_threads", "truncar_mensagens", "atualizar_meta"] {
        assert!(nomes.contains(&esperado), "faltou {esperado} em {nomes:?}");
    }
}

#[test]
fn alinhar_sem_mudanca_nao_grava_nada() {
    let dir = pasta("semmudanca");
    let log = dir.join("t.eventos.jsonl");
    let mut m = Motor::abrir(&log);
    let mut tela = vec![thread("a")];
    tela[0].messages.push(mensagem_do_usuario("Oi", "x"));
    m.reconciliar(&mut tela);
    let tamanho = fs::metadata(&log).unwrap().len();
    for _ in 0..5 {
        m.reconciliar(&mut tela);
    }
    assert_eq!(fs::metadata(&log).unwrap().len(), tamanho, "gravar a mesma lista de novo não cresce o log");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn migra_o_json_da_v011_e_nao_o_mexe() {
    let dir = pasta("migracao");
    let json = dir.join("harness-threads.json");
    // Duas conversas no formato antigo: sem acesso, modo, fixada, arquivada nem campos de turno novos.
    let antigo = r#"[
      {"id":"t1","title":"Primeira","project":"rizoma","target":{"kind":"cli","label":"Claude Code"},"edit":true,"plan":true,
       "created":"2026-11-10 09:00:00","updated":"2026-11-10 10:00:00",
       "messages":[{"role":"user","text":"Faça","ok":true},{"role":"agent","text":"Feito","ok":true,"secs":3.5}]},
      {"id":"t2","title":"Do bot","target":{"kind":"bot","id":"b1","name":"Sett"},"session":"s9"}
    ]"#;
    fs::write(&json, antigo).unwrap();
    let lista = ponte::carregar(&json);
    assert_eq!(lista.len(), 2);
    assert_eq!(lista[0].access_kind(), "edit");
    assert_eq!(lista[0].work_mode(), "plan");
    assert_eq!(lista[0].messages[1].secs, 3.5);
    assert_eq!(lista[1].session.as_deref(), Some("s9"));
    assert_eq!(fs::read_to_string(&json).unwrap(), antigo, "o JSON da v0.1.1 não é tocado na migração");
    let log = ponte::caminho_log(&json);
    let linhas = fs::read_to_string(&log).unwrap();
    assert_eq!(linhas.lines().count(), 1, "um registro de migração");
    assert!(linhas.contains("importar_threads") && linhas.contains(ponte::ID_MIGRACAO));
    // Segunda abertura: vem do log, igual, e não migra de novo.
    let de_novo = ponte::carregar(&json);
    assert_eq!(de_novo, lista);
    assert_eq!(fs::read_to_string(&log).unwrap(), linhas);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn json_corrompido_com_log_abre_do_log() {
    let dir = pasta("corrompido");
    let json = dir.join("harness-threads.json");
    fs::write(&json, serde_json::to_string(&vec![thread("a"), thread("b")]).unwrap()).unwrap();
    let primeira = ponte::carregar(&json);
    fs::write(&json, "{quebrado").unwrap();
    let segunda = ponte::carregar(&json);
    assert_eq!(segunda, primeira, "sem JSON legível, o log reconstrói as conversas");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn json_mais_novo_que_o_log_vence_e_entra_no_log() {
    let dir = pasta("jsonvence");
    let json = dir.join("harness-threads.json");
    fs::write(&json, serde_json::to_string(&vec![thread("a")]).unwrap()).unwrap();
    ponte::carregar(&json);
    // Uma versão sem log (ou a queda entre o JSON e o log) deixou o JSON à frente.
    let mut mais_novo = vec![thread("a"), thread("novo")];
    mais_novo[0].title = "Mudou fora".into();
    mais_novo[0].titled = true;
    fs::write(&json, serde_json::to_string(&mais_novo).unwrap()).unwrap();
    let lista = ponte::carregar(&json);
    assert_eq!(lista, mais_novo);
    let depois = Motor::abrir(&ponte::caminho_log(&json));
    assert_eq!(depois.threads(), mais_novo.as_slice(), "a diferença foi gravada no log");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn gravacao_em_segundo_plano_alimenta_o_log() {
    let dir = pasta("fundo");
    let json = dir.join("harness-threads.json");
    let mut lista = vec![thread("a")];
    crate::threads::queue_save(&json, &lista).unwrap();
    lista[0].messages.push(mensagem_do_usuario("Oi", "2026-11-19 12:00:00"));
    lista[0].messages.push(turno_aberto("2026-11-19 12:00:01"));
    crate::threads::queue_save(&json, &lista).unwrap();
    crate::threads::enviar_comando(&json, "ren-1".into(), Comando::RenomearThread { id: "a".into(), title: "Pelo comando".into(), titled: true }).unwrap();
    crate::threads::flush_saves();
    assert_eq!(ponte::projecao_atual(&json).unwrap()[0].title, "Pelo comando");
    let reaberto = Motor::abrir(&ponte::caminho_log(&json));
    assert_eq!(reaberto.threads()[0].messages.len(), 2);
    assert_eq!(reaberto.threads()[0].title, "Pelo comando");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn decisor_e_puro_nao_muda_a_projecao() {
    let mut m = Motor::em_memoria();
    m.despachar(env("c1", Comando::CriarThread { thread: thread("a") })).unwrap();
    let antes = m.projecao.clone();
    let eventos = decidir(&m.projecao, &Comando::RenomearThread { id: "a".into(), title: "Novo".into(), titled: true }).unwrap();
    assert_eq!(eventos.len(), 1);
    assert_eq!(m.projecao, antes);
    assert!(decidir(&m.projecao, &Comando::RenomearThread { id: "a".into(), title: "Conversa a".into(), titled: false }).unwrap().is_empty(), "sem mudança, sem evento");
    let _ = Target::Cli { label: String::new() };
}
