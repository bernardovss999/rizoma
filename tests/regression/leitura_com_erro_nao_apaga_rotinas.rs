// Bug: um erro de leitura do `rotinas.json` (antivírus, outro processo) virava "arquivo vazio" e a gravação seguinte apagava as rotinas e o histórico.
use crate::agenda;
use crate::rotinas::armazem::{self, falha_simulada};
use crate::rotinas::{Gatilho, Motor, Rotina};
use std::path::{Path, PathBuf};

const BRT: i64 = -3 * 3600;
/// 2026-11-19 (quinta) 07:00 em Brasília.
const AGORA: i64 = 1_795_082_400_000;
const MIN: i64 = 60_000;
const SEMPRE: u32 = u32::MAX;

fn pasta(nome: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-leitura-{nome}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn motor(dir: &Path) -> Motor {
    Motor::abrir_com(dir, Box::new(|_| BRT), AGORA)
}

fn rotina(id: &str, gatilho: Gatilho) -> Rotina {
    Rotina { id: id.into(), nome: id.into(), ativa: true, projeto: Some(r"C:\projetos\rizoma".into()), instrucoes: "revise".into(), gatilho, ..Default::default() }
}

/// Duas rotinas e uma execução no arquivo.
fn semear(dir: &Path) -> (PathBuf, Vec<u8>) {
    let mut m = motor(dir);
    m.salvar_em(rotina("a", Gatilho::Manual), AGORA).unwrap();
    m.salvar_em(rotina("b", Gatilho::Manual), AGORA).unwrap();
    m.rodar_agora("a").unwrap();
    drop(m);
    let arquivo = dir.join(armazem::ARQUIVO);
    let bytes = std::fs::read(&arquivo).unwrap();
    (arquivo, bytes)
}

#[test]
fn atualizar_devolve_o_erro_e_nao_grava_por_cima() {
    for vezes in [1, SEMPRE] {
        let dir = pasta("atualizar");
        let (arquivo, antes) = semear(&dir);
        let falha = falha_simulada::nas_proximas(&arquivo, vezes);
        let resultado = armazem::atualizar(&arquivo, |d| d.registrar(Default::default()));
        drop(falha);
        assert!(std::fs::read(&arquivo).unwrap() == antes, "o arquivo foi regravado sem ter sido lido ({vezes} falha(s))");
        assert!(resultado.is_err(), "a falha de leitura precisa chegar a quem chamou");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn salvar_pelo_motor_nao_apaga_as_outras() {
    let dir = pasta("salvar");
    semear(&dir);
    let arquivo = dir.join(armazem::ARQUIVO);
    let mut m = motor(&dir);
    let antes = std::fs::read(&arquivo).unwrap();
    let falha = falha_simulada::nas_proximas(&arquivo, 1);
    let resultado = m.salvar_em(rotina("c", Gatilho::Manual), AGORA + MIN);
    drop(falha);
    assert!(std::fs::read(&arquivo).unwrap() == antes, "Motor::salvar apagou o que não conseguiu ler");
    assert!(resultado.is_err());
    assert_eq!(m.rotinas().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_agenda_nao_grava_o_que_nao_leu() {
    let dir = pasta("agenda");
    let (arquivo, antes) = semear(&dir);
    let lista = vec![agenda::Agendado { id: "c".into(), prompt: "p".into(), ..Default::default() }];
    for vezes in [1, SEMPRE] {
        let falha = falha_simulada::nas_proximas(&arquivo, vezes);
        let resultado = agenda::save(&arquivo, &lista);
        drop(falha);
        assert!(std::fs::read(&arquivo).unwrap() == antes, "agenda::save apagou o que não conseguiu ler ({vezes})");
        assert!(resultado.is_err());
    }
    let falha = falha_simulada::nas_proximas(&arquivo, SEMPRE);
    assert!(agenda::update(&arquivo, |l| l.clear()).is_err());
    assert!(armazem::gravar(&arquivo, &Default::default()).is_err(), "sem conseguir ler o que há no disco, não grava por cima");
    drop(falha);
    assert!(std::fs::read(&arquivo).unwrap() == antes);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recarregar_mantem_a_lista_e_le_de_novo_depois() {
    let dir = pasta("recarregar");
    let (arquivo, _) = semear(&dir);
    let mut m = motor(&dir);
    m.tick(AGORA);
    // Alguém grava uma terceira rotina por fora; a releitura falha.
    armazem::atualizar(&arquivo, |d| {
        let mut nova = d.rotinas[0].clone();
        nova.rotina.id = "c".into();
        d.rotinas.push(nova);
    })
    .unwrap();
    let falha = falha_simulada::nas_proximas(&arquivo, SEMPRE);
    m.tick(AGORA + MIN);
    assert_eq!(m.rotinas().len(), 2, "a falha de leitura esvaziou a lista");
    drop(falha);
    m.tick(AGORA + MIN + 10_000);
    assert_eq!(m.rotinas().len(), 3, "o carimbo foi marcado como lido sem ter lido");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn disparo_do_windows_espera_a_leitura_voltar() {
    let dir = pasta("pendente");
    let arquivo = dir.join(armazem::ARQUIVO);
    let mut m = motor(&dir);
    m.salvar_em(rotina("a", Gatilho::Intervalo { minutos: 60 }), AGORA).unwrap();
    agenda::mark_pending(&dir, "a").unwrap();
    let falha = falha_simulada::nas_proximas(&arquivo, SEMPRE);
    assert!(m.tick(AGORA + 40 * MIN).is_empty());
    drop(falha);
    assert_eq!(m.tick(AGORA + 41 * MIN).len(), 1, "o disparo pendente se perdeu junto com a leitura");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn migracao_com_erro_de_leitura_nao_cria_arquivo_vazio() {
    let dir = pasta("migracao");
    let antigo = dir.join(armazem::ARQUIVO_ANTIGO);
    let velha = agenda::Agendado { id: "a1".into(), name: "Antiga".into(), prompt: "p".into(), ..Default::default() };
    std::fs::write(&antigo, serde_json::to_vec(&vec![velha]).unwrap()).unwrap();
    let falha = falha_simulada::nas_proximas(&antigo, SEMPRE);
    let mut m = motor(&dir);
    assert!(!dir.join(armazem::ARQUIVO).exists(), "a migração gravou um arquivo vazio sem ter lido a agenda antiga");
    drop(falha);
    m.tick(AGORA);
    assert_eq!(m.rotinas().len(), 1, "a migração é tentada de novo");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sem simulação: um caminho que existe e não se lê (uma pasta no lugar do arquivo).
#[test]
fn pasta_no_lugar_do_arquivo_e_erro_mesmo_sem_mudanca() {
    let dir = pasta("diretorio");
    let arquivo = dir.join(armazem::ARQUIVO);
    std::fs::create_dir_all(&arquivo).unwrap();
    assert!(armazem::atualizar(&arquivo, |_| ()).is_err(), "não conseguir ler não é o mesmo que estar vazio");
    assert!(arquivo.is_dir());
    let _ = std::fs::remove_dir_all(&dir);
}
