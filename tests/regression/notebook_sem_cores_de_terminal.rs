// A prévia do notebook mostra a saída gravada sem os códigos de cor do terminal, mesmo partidos entre linhas (T3 #39643).
use crate::t3::paineis::arquivos::{analisar_notebook, CelulaNb};

#[test]
fn saida_de_stream_e_texto_puro_sem_ansi() {
    let nb = serde_json::json!({"cells": [
        {"cell_type": "code", "source": ["print(42)"], "outputs": [
            {"output_type": "stream", "text": ["\u{1b}[", "32m42\u{1b}[0m\n"]},
            {"output_type": "execute_result", "data": {"text/html": "", "text/plain": "\u{1b}[1mstring fallback\u{1b}[0m"}}
        ]}
    ]});
    let celulas = analisar_notebook(&nb.to_string()).unwrap();
    match &celulas[0] {
        CelulaNb::Codigo { saida, .. } => assert_eq!(saida, "42\nstring fallback"),
        outra => panic!("esperava código: {outra:?}"),
    }
}
