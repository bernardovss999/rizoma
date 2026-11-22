//! A busca (Ctrl+F) achava a mensagem, mas não realçava o trecho da consulta dentro do texto.
use super::{faixas, trecho};

#[test]
fn realce_marca_o_trecho_sem_ligar_para_maiusculas() {
    assert!(faixas("Olá mundo", "  ").is_empty());
    assert_eq!(faixas("Olá Mundo novo", "mundo"), vec![("Olá ".len(), "Olá Mundo".len())]);
    assert_eq!(faixas("aa aa", "aa").len(), 2);
    let janela = trecho("antes do ponto importante segue o resto do paragrafo", "importante").unwrap();
    assert!(janela.to_lowercase().contains("importante"));
    assert!(trecho("nada aqui", "xyz").is_none());
}
