//! Bug: na lista de commits do painel de diff, o commit escolhido ganhava menta a 45 % e o texto claro ficava ilegível no escuro.

use super::*;
use crate::tema::{contraste, definir_escuro, sobre};

#[test]
fn commit_escolhido_le_nos_dois_temas() {
    let _trava = crate::tema::TRAVA_DE_TESTE.lock().unwrap_or_else(|e| e.into_inner());
    for escuro in [false, true] {
        definir_escuro(escuro);
        let razao = contraste(c_ink(), sobre(fundo_do_commit_escolhido(), c_paper()));
        assert!(razao >= 7.0, "commit escolhido com contraste {razao:.1} (escuro={escuro})");
    }
    definir_escuro(true);
    assert!(contraste(c_ink(), sobre(MINT.gamma_multiply(0.45), c_paper())) < 7.0, "a cor antiga não passava");
    definir_escuro(false);
}
