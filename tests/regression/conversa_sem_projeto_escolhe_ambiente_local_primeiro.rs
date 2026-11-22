// Conversa sem projeto abria no ambiente em tela em vez do local, ou escolhia ambiente sem raiz de rascunho.
use crate::contratos::ambiente_rascunho::{ScratchEnvironment, scratch_environment_id};

fn ambientes(local: Option<&str>, remoto: Option<&str>) -> Vec<ScratchEnvironment> {
    let e = |id: &str, raiz: Option<&str>| ScratchEnvironment { environment_id: id.into(), scratch_root: raiz.map(String::from) };
    vec![e("local", local), e("remote", remoto), e("other", Some("/other/scratch"))]
}

#[test]
fn principal_vence_o_que_esta_em_tela() {
    let a = ambientes(Some("/local/scratch"), Some("/remote/scratch"));
    assert_eq!(scratch_environment_id(&a, Some("local"), Some("remote")).as_deref(), Some("local"));
    assert_eq!(scratch_environment_id(&a, Some("local"), None).as_deref(), Some("local"));
}

#[test]
fn recorre_ao_alternativo_quando_o_principal_nao_oferece_raiz() {
    let a = ambientes(None, Some("/remote/scratch"));
    assert_eq!(scratch_environment_id(&a, Some("local"), Some("remote")).as_deref(), Some("remote"));
    assert_eq!(scratch_environment_id(&a, None, Some("remote")).as_deref(), Some("remote"));
}

#[test]
fn sem_alternativo_so_serve_um_unico_candidato() {
    let a = ambientes(None, None);
    assert_eq!(scratch_environment_id(&a, None, Some("remote")).as_deref(), Some("other"));
    let b = ambientes(None, Some("/remote/scratch"));
    assert_eq!(scratch_environment_id(&b, Some("local"), None), None);
}
