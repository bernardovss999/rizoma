// O nome do projeto ajuda o reconhecimento do ditado mas não troca a caixa de palavras comuns (T3 #39884).
use crate::t3::voz::limpeza::{corrigir, vocabulario, vocabulario_para_corrigir, Termo};

#[test]
fn dica_do_projeto_fica_fora_do_corretor() {
    let pessoal = vec![Termo { termo: "effect".into(), apelidos: vec!["affect".into()] }];
    let para_o_modelo = vocabulario(&pessoal, &[], &["Acme App"]);
    assert!(para_o_modelo.iter().any(|t| t.termo == "Acme App"), "a dica vai para o reconhecimento");
    let para_corrigir = vocabulario_para_corrigir(&pessoal, &[]);
    assert!(para_corrigir.iter().all(|t| t.termo != "Acme App"));
    assert_eq!(corrigir("open the app and fix the affect", &para_corrigir), "open the app and fix the effect");
}
