// Aviso de desfazer restaurava grupo duas vezes, mantinha reivindicação obsoleta e roubava Ctrl+Z para sempre.
use crate::contratos::aviso_desfazer::{UndoAction, UndoCenter, UndoEntry};

fn entrada(acao: UndoAction, chave: &str) -> UndoEntry {
    UndoEntry { action: acao, claim_key: chave.into() }
}

fn mostra(c: &mut UndoCenter, acao: UndoAction, chave: &str) -> bool {
    c.begin(chave);
    c.show(entrada(acao, chave))
}

#[test]
fn reivindicacao_invalidada_sai_do_aviso_na_hora() {
    let mut c = UndoCenter::default();
    mostra(&mut c, UndoAction::Unpinned, "pin:a");
    c.invalidate("pin:a");
    assert!(c.notice().is_none());
}

#[test]
fn desfazer_reivindica_antes_e_nao_restaura_duas_vezes() {
    let mut c = UndoCenter::default();
    mostra(&mut c, UndoAction::Unpinned, "pin:a");
    mostra(&mut c, UndoAction::Unpinned, "pin:b");
    assert_eq!(c.notice().unwrap().count, 2);
    assert_eq!(c.begin_undo().len(), 2);
    assert!(c.begin_undo().is_empty());
    assert!(c.notice().is_none());
}

#[test]
fn agrupa_so_o_trecho_final_da_mesma_acao() {
    let mut c = UndoCenter::default();
    mostra(&mut c, UndoAction::Archived, "arq:a");
    mostra(&mut c, UndoAction::Settled, "res:a");
    mostra(&mut c, UndoAction::Settled, "res:b");
    let n = c.notice().unwrap();
    assert_eq!((n.action, n.count), (UndoAction::Settled, 2));
    c.begin_undo();
    assert_eq!(c.notice().unwrap().action, UndoAction::Archived);
}

#[test]
fn reivindicacao_ja_invalida_nao_mostra_aviso() {
    let mut c = UndoCenter::default();
    assert!(!c.show(entrada(UndoAction::Snoozed, "nunca-iniciada")));
    assert!(c.notice().is_none());
}

#[test]
fn ctrl_z_fica_com_o_aviso_ate_digitar_e_volta_com_novo_aviso() {
    let mut c = UndoCenter::default();
    assert!(!c.claims_shortcut());
    mostra(&mut c, UndoAction::Unpinned, "pin:a");
    assert!(c.claims_shortcut());
    c.release_shortcut();
    assert!(!c.claims_shortcut());
    mostra(&mut c, UndoAction::Unpinned, "pin:b");
    assert!(c.claims_shortcut());
}

#[test]
fn sem_o_que_desfazer_o_atalho_e_liberado() {
    let mut c = UndoCenter::default();
    mostra(&mut c, UndoAction::Unpinned, "pin:a");
    c.begin_undo();
    assert!(!c.claims_shortcut());
    mostra(&mut c, UndoAction::Unpinned, "pin:b");
    assert_eq!(c.expire().len(), 1);
    assert!(!c.claims_shortcut());
}

#[test]
fn resumos_concordam_em_numero() {
    assert_eq!(UndoAction::Unpinned.summary(1), "Desafixada: 1 conversa");
    assert_eq!(UndoAction::Unpinned.summary(2), "Desafixadas: 2 conversas");
    assert_eq!(UndoAction::Discarded.summary(2), "Descartados: 2 rascunhos");
    assert_eq!(UndoAction::Unpinned.undone(1), "Desfeito: desafixação de 1 conversa");
}
