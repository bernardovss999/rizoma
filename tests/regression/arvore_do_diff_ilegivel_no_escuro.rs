//! Regressão v0.1.5: no painel de diff, o arquivo escolhido na árvore ganhava menta a 45 % por baixo do nome; no tema
//! escuro a tinta clara sobre essa menta ficava em 4,7:1, abaixo dos 7:1 que o app exige da tinta principal
//! (`tema::as_duas_paletas_tem_contraste_de_leitura`), e a menta cheia saía do seu papel de destaque.

use super::*;
use crate::tema::{contraste, definir_escuro, sobre};

#[test]
fn regressao_v015_arquivo_escolhido_no_diff_le_nos_dois_temas() {
    for escuro in [false, true] {
        definir_escuro(escuro);
        let fundo = sobre(fundo_da_linha_escolhida(), c_paper());
        let razao = contraste(c_ink(), fundo);
        assert!(razao >= 7.0, "nome do arquivo escolhido com contraste {razao:.1} (escuro={escuro})");
    }
    // O caso do defeito: a menta a 45 % no escuro, sobre o papel do painel.
    definir_escuro(true);
    let antiga = contraste(c_ink(), sobre(MINT.gamma_multiply(0.45), c_paper()));
    assert!(antiga < 7.0, "a cor antiga ficava abaixo do padrão de leitura no escuro ({antiga:.1})");
    definir_escuro(false);
}
