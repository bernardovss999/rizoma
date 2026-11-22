//! Passo com falha não dizia "A chamada da ferramenta falhou" e os ícones de PR, browser, device, computer, code, todo e zap caíam no genérico.
use super::*;

#[test]
fn falha_marca_o_ultimo_passo_e_os_icones_especiais_existem() {
    let mut passos = vec![Passo { name: "Bash".into(), detail: "cargo test".into(), ..Passo::default() }];
    marcar_falha(&mut passos);
    assert!(passos[0].failed);
    assert_eq!(FALHA_DA_FERRAMENTA, "A chamada da ferramenta falhou");
    assert_eq!(icone_do_passo("pull_request", StepKind::Other), IconePasso::PullRequest);
    assert_eq!(icone_do_passo("browser_navigate", StepKind::Web), IconePasso::Browser);
    assert_eq!(icone_do_passo("device_screenshot", StepKind::Other), IconePasso::Device);
    assert_eq!(icone_do_passo("computer", StepKind::Other), IconePasso::Computer);
    assert_eq!(icone_do_passo("javascript_repl", StepKind::Other), IconePasso::Code);
    assert_eq!(icone_do_passo("TodoWrite", StepKind::Plan), IconePasso::Todo);
    assert_eq!(icone_do_passo("notify", StepKind::Note), IconePasso::Zap);
    assert_eq!(icone_do_passo("Bash", StepKind::Command), IconePasso::Terminal);
}
