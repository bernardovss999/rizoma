// Bug: uma segunda janela (aberta pelo `--agendado` depois da suspensão) marcava como perdidas as execuções da janela viva.
use crate::rotinas::armazem;
use crate::rotinas::{EstadoExecucao, Gatilho, Motor, Rotina, ha_janela_aberta};
use std::path::{Path, PathBuf};

const BRT: i64 = -3 * 3600;
const AGORA: i64 = 1_795_082_400_000;
const MIN: i64 = 60_000;

fn pasta(nome: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-segunda-{nome}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn motor(dir: &Path) -> Motor {
    Motor::abrir_com(dir, Box::new(|_| BRT), AGORA + MIN)
}

fn salvar_e_rodar(m: &mut Motor, id: &str) {
    let r = Rotina { id: id.into(), ativa: true, instrucoes: "revise".into(), projeto: Some("p".into()), gatilho: Gatilho::Manual, ..Default::default() };
    m.salvar_em(r, AGORA).unwrap();
    m.rodar_agora(id).unwrap();
}

fn estado(dir: &Path, rotina: &str) -> EstadoExecucao {
    // Sem mudança, `atualizar` só lê.
    armazem::atualizar(&dir.join(armazem::ARQUIVO), |d| d.execucoes.iter().find(|e| e.rotina_id == rotina).unwrap().estado).unwrap()
}

#[test]
fn com_a_primeira_janela_viva_a_segunda_nao_marca_nada() {
    let dir = pasta("viva");
    let mut primeira = motor(&dir);
    salvar_e_rodar(&mut primeira, "a");
    let aberta = estado(&dir, "a");
    assert!(aberta.aberta());
    // O carimbo `agenda-vivo` não existe (ou está velho, como depois de uma suspensão): não pode decidir isto.
    let mut segunda = motor(&dir);
    assert_eq!(estado(&dir, "a"), aberta, "a segunda janela marcou a execução viva como perdida");
    assert!(segunda.perdidas_na_abertura().is_empty());
}

#[test]
fn a_terceira_janela_respeita_a_segunda_que_ficou() {
    let dir = pasta("terceira");
    let primeira = motor(&dir);
    let mut segunda = motor(&dir);
    drop(primeira);
    salvar_e_rodar(&mut segunda, "b");
    let _terceira = motor(&dir);
    assert!(estado(&dir, "b").aberta(), "a terceira janela marcou a execução da segunda como perdida");
}

/// O que o `--agendado` pergunta antes de abrir outra janela.
#[test]
fn a_janela_viva_aparece_mesmo_com_o_carimbo_velho() {
    let dir = pasta("presenca");
    assert!(!ha_janela_aberta(&dir));
    let primeira = motor(&dir);
    assert!(!crate::agenda::app_alive(&dir), "sem carimbo, como depois de uma suspensão");
    assert!(ha_janela_aberta(&dir), "a janela viva não foi vista");
    drop(primeira);
    assert!(!ha_janela_aberta(&dir), "fechada, a trava sai");
}

#[test]
fn com_todas_fechadas_a_recuperacao_continua() {
    let dir = pasta("fechadas");
    {
        let mut primeira = motor(&dir);
        salvar_e_rodar(&mut primeira, "a");
        let _segunda = motor(&dir);
    }
    let mut volta = motor(&dir);
    assert_eq!(estado(&dir, "a"), EstadoExecucao::Perdida);
    assert_eq!(volta.perdidas_na_abertura().len(), 1);
}
