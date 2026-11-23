// T3 #40998 (`notebook-shows-visible-saved-output.e2e.ts`): num notebook com 17 saídas gravadas só em text/html, a
// última ("Saved result 17") aparece. Antes o Rizoma só lia text/plain e essas saídas ficavam em branco.
use crate::contratos::saida_notebook::{dados, html_em_texto};
use crate::t3::paineis::arquivos::{CelulaNb, analisar_notebook};

#[test]
fn dezessete_saidas_html_aparecem_todas() {
    let saidas: Vec<serde_json::Value> = (1..=17)
        .map(|n| serde_json::json!({"output_type": "display_data", "metadata": {}, "data": {"text/html": format!("<span>Saved result {n}</span>")}}))
        .collect();
    let nb = serde_json::json!({
        "nbformat": 4, "nbformat_minor": 5, "metadata": {"language_info": {"name": "python"}},
        "cells": [{"id": "results", "cell_type": "code", "source": [], "metadata": {}, "execution_count": 1, "outputs": saidas}],
    });
    // Arquivo real, como a aba Arquivos lê.
    let raiz = std::env::temp_dir().join(format!("rizoma-nb-html-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&raiz).unwrap();
    let caminho = raiz.join("results.ipynb");
    std::fs::write(&caminho, nb.to_string()).unwrap();
    let celulas = analisar_notebook(&std::fs::read_to_string(&caminho).unwrap()).unwrap();
    let CelulaNb::Codigo { saida, .. } = &celulas[0] else { panic!("{celulas:?}") };
    let linhas: Vec<&str> = saida.lines().collect();
    assert_eq!(linhas.len(), 17, "{saida}");
    assert_eq!(linhas[16], "Saved result 17");
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn texto_simples_vence_html_e_imagem_vira_marcador() {
    let tabela = serde_json::json!({"text/plain": ["   a\n", "0  1"], "text/html": "<table><tr><td>a</td></tr></table>"});
    assert_eq!(dados(&tabela), "   a\n0  1", "o texto fixo do pandas continua");
    assert_eq!(dados(&serde_json::json!({"image/png": "iVBOR"})), "[imagem]\n");
    assert_eq!(dados(&serde_json::json!({})), "");
}

#[test]
fn html_vira_texto_legivel() {
    let html = "<style>td{color:red}</style><table><tr><th>Nome</th><th>Idade</th></tr><tr><td>Ana &amp; Bia</td><td>30</td></tr></table><script>alert(1)</script><p>fim&nbsp;&lt;ok&gt;</p>";
    assert_eq!(html_em_texto(html), "Nome\tIdade\nAna & Bia\t30\nfim <ok>");
}
