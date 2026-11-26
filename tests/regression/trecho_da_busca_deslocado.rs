// Bug: o trecho da busca da barra lateral era cortado fora do lugar (posição contada no texto sem espaços repetidos).
use super::*;

fn conversa(texto: &str) -> Thread {
    let mut t: Thread = serde_json::from_value(serde_json::json!({
        "id": "a", "title": "Outro assunto", "project": "p", "target": {"kind": "cli", "label": "Claude Code"}
    }))
    .unwrap();
    t.messages = serde_json::from_value(serde_json::json!([{"role": "user", "text": texto, "at": "x"}])).unwrap();
    t
}

#[test]
fn trecho_contem_o_termo_depois_de_muita_indentacao() {
    let codigo = format!("{}fn orçamento_total() {{}}\nfim", "bloco {\n        passo();\n".repeat(10));
    let trecho = snippet(&conversa(&codigo), "orcamento").unwrap();
    assert!(trecho.contains("fn orçamento_total"), "{trecho}");
}

#[test]
fn trecho_acha_busca_de_duas_palavras_separadas_por_varios_espacos() {
    let texto = format!("\"{}\n\n\n      Plano   \n   Anual      aprovado ontem\"", "a    ".repeat(40));
    let trecho = snippet(&conversa(&texto), "plano anual").unwrap();
    assert!(trecho.contains("Plano Anual aprovado"), "{trecho}");
    assert!(trecho.starts_with('…'), "{trecho}");
}
