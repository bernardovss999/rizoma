// Porte de `authScopeOptions.test.ts` (T3 #39670): desconectado > recusado > falhou > conferindo.
use crate::contratos::acesso::session_permissions_unavailable_message as msg;

#[test]
fn desconectado_pede_para_conectar() {
    assert!(msg(false, true, true).contains("Connect to this environment"));
}

#[test]
fn recusa_vem_antes_da_falha() {
    assert!(msg(true, true, true).contains("did not accept your session"));
}

#[test]
fn falha_conectada_tenta_de_novo_sozinha() {
    assert!(msg(true, true, false).contains("Retrying automatically"));
}

#[test]
fn sem_falha_ainda_esta_conferindo() {
    assert!(msg(true, false, false).contains("Checking permissions"));
}
