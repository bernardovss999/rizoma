// `env` não recebe comando vazio, `-` nem `NOME=valor`.
use crate::contratos::trampolim_env::{env_trampoline, ENV_BIN};

#[test]
fn trampolim_coloca_o_diretorio_antes_do_separador() {
    let (command, args) = env_trampoline("rg", &["-n", "foo"], Some("/repo")).unwrap();
    assert_eq!(command, ENV_BIN);
    assert_eq!(args, vec!["-C", "/repo", "--", "rg", "-n", "foo"]);
    assert!(env_trampoline("PATH=x", &[], None).is_none());
    assert!(env_trampoline("-", &[], None).is_none());
    assert!(env_trampoline("", &[], None).is_none());
}
