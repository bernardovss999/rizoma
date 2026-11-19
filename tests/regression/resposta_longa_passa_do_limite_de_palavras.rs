// Bug (benchmark da v0.0.10): o pedido dizia "450 a 750 palavras", a resposta vinha com ~800 e o Rizoma a aceitava
// como pronta (1/4 aprovadas, contra 3/4 do Claude nativo). Agora a faixa é conferida e reprovada vira autocorreção.
use crate::verify::{self, Checks};

const PEDIDO: &str = "Leia dados.md. Escreva uma resposta longa em português para os sócios com 450 a 750 palavras. Estruture em quatro seções markdown: Diagnóstico, Causas, Plano e Validação. Use os números 1.240, 18%, 42 s e 7% no contexto correto.";

#[test]
fn faixa_de_palavras_do_pedido_e_conferida_na_resposta() {
    assert_eq!(verify::word_range(PEDIDO), Some((450, 750)));
    let checks = Checks { words: verify::word_range(PEDIDO), ..Default::default() };
    let longa = "palavra ".repeat(798);
    let (result, _) = verify::run(&checks, &std::env::temp_dir(), Some(&longa), || false);
    assert!(result.failed(), "798 palavras passam de 750");
    assert_eq!(result.words_ok, Some(false));
    assert!(result.detail.contains("798 palavras") && result.detail.contains("cerca de 600"), "{}", result.detail);
    assert_eq!(result.label(), "Tamanho fora do pedido");
    let certa = "palavra ".repeat(600);
    let (result, _) = verify::run(&checks, &std::env::temp_dir(), Some(&certa), || false);
    assert!(!result.failed());
    assert_eq!(result.words_ok, Some(true));
}

#[test]
fn pedido_com_faixa_avisa_o_alvo_antes_da_resposta() {
    let mut req = crate::sessions::Request::new(crate::sessions::Provider::ClaudeCode, "claude.exe".into(), PEDIDO, std::env::temp_dir());
    assert!(!req.effective_prompt().contains("Mire cerca de"), "sem verificação, sem aviso");
    req.verification = Some(Checks { words: verify::word_range(PEDIDO), ..Default::default() });
    let prompt = req.effective_prompt();
    assert!(prompt.starts_with(PEDIDO) && prompt.contains("de 450 a 750") && prompt.contains("Mire cerca de 600 palavras"), "{prompt}");
    req.plan = true;
    assert!(!req.effective_prompt().contains("Mire cerca de"), "no modo Planejar não há resposta longa a medir");
}

#[test]
fn turno_de_autocorrecao_herda_a_faixa_do_pedido_original() {
    let raw = serde_json::json!({
        "id": "t", "title": "t", "target": {"kind": "cli", "label": "Claude Code"},
        "messages": [{"role": "user", "text": PEDIDO}, {"role": "agent", "text": "…", "ok": false}],
    });
    let thread: crate::threads::Thread = serde_json::from_value(raw).unwrap();
    let fix = crate::sessions::autofix_prompt("A resposta tem 798 palavras; o pedido pede de 450 a 750. Reescreva a resposta inteira com cerca de 600 palavras.");
    assert_eq!(crate::threads::requested_words(&thread, &fix), Some((450, 750)));
    assert_eq!(crate::threads::requested_words(&thread, "agora resuma"), None, "pedido novo sem faixa não herda");
}
