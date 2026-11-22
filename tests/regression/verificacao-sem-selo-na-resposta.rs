//! O resultado da verificação ficava só no dado da mensagem, sem selo na resposta.
use super::*;

#[test]
fn selo_mostra_sucesso_e_o_motivo_da_reprovacao() {
    let ok = crate::verify::Result { diff_ok: Some(true), tests_ok: None, detail: String::new(), words_ok: None };
    assert_eq!(selo_verificacao(&ok), "Git conferido");
    let ruim = crate::verify::Result {
        diff_ok: None,
        tests_ok: Some(false),
        detail: "cargo test falhou na linha 12\nresto".into(),
        words_ok: None,
    };
    let selo = selo_verificacao(&ruim);
    assert!(selo.starts_with("Verificação falhou"), "{selo}");
    assert!(selo.contains("cargo test falhou"), "{selo}");
}
