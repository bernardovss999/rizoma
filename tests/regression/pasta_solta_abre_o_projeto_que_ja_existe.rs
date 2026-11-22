// Porte de useOpenLocalWorkspace e usePreviewPanelInlineSize do T3: pasta que já é projeto abre (e desarquiva) mesmo com outra caixa/barra no Windows, a nova ganha o nome da pasta, e o teto do painel de prévia nunca fica abaixo do mínimo.
use crate::contratos::pasta_e_previa::*;

#[test]
fn pasta_conhecida_abre_e_desarquiva_e_a_nova_ganha_o_nome() {
    let projetos = [ProjetoComPasta { id: "p1".into(), pasta: "C:\\Users\\b\\Rizoma".into(), arquivado: true }];
    assert_eq!(abrir_pasta(&projetos, "c:/users/b/rizoma/", true), AbrirPasta::Existente { id: "p1".into(), desarquivar: true });
    assert_eq!(abrir_pasta(&projetos, "C:\\Users\\b\\Outro\\", true), AbrirPasta::Novo { titulo: "Outro".into(), pasta: "C:\\Users\\b\\Outro".into() });
    assert_eq!(abrir_pasta(&projetos, "C:\\Users\\b\\Rizoma", false), AbrirPasta::Esperar, "sem os projetos carregados não acrescenta");
    assert_eq!(abrir_pasta(&projetos, "   ", true), AbrirPasta::Esperar);
    // Fora do Windows a caixa conta.
    let unix = [ProjetoComPasta { id: "u".into(), pasta: "/home/b/App".into(), arquivado: false }];
    assert!(matches!(abrir_pasta(&unix, "/home/b/app", true), AbrirPasta::Novo { .. }));
    assert_eq!(caminho_para_comparar("C:\\"), "c:\\");
    assert_eq!(titulo_da_pasta("/srv/projetos/site/"), "site");
}

#[test]
fn teto_do_painel_de_previa() {
    assert_eq!(largura_maxima_previa(1280.0, None), 896.0);
    assert_eq!(largura_maxima_previa(1280.0, Some(900.0)), 540.0);
    assert_eq!(largura_maxima_previa(600.0, Some(500.0)), PREVIA_MIN, "nunca abaixo do mínimo");
}
