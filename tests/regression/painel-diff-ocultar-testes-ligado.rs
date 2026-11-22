// Ocultar testes no painel de diff: o filtro esconde testes, mas mantém o arquivo escolhido visível.
use crate::desktop::paineis::visible_with_hide_tests;

#[test]
fn oculta_teste_e_mantem_escolhido() {
    assert!(!visible_with_hide_tests(true, "src/a.test.ts", None));
    assert!(visible_with_hide_tests(true, "src/a.test.ts", Some("src/a.test.ts")));
    assert!(visible_with_hide_tests(true, "src/a.ts", None));
    assert!(visible_with_hide_tests(false, "src/a.test.ts", None));
}
