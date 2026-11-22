// Bug: o erro do turno entrava como parágrafo "Erro: ..." na resposta; o T3 mostra banner à parte e resume os passos por categoria.
use crate::t3::conversa_extras::{resumo_agrupado, separar_erro};
use crate::t3::timeline::StepKind;

#[test]
fn erro_sai_do_texto_e_passos_viram_frase() {
    assert_eq!(separar_erro("Feito.\n\nErro: sem rede"), ("Feito.", Some("sem rede")));
    assert_eq!(resumo_agrupado(&[StepKind::Read, StepKind::Command]), "Leu 1 arquivo, rodou 1 comando");
}
