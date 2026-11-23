// Uma nota da linha do tempo só abre quando a linha corta o texto; os outros passos abrem com detalhe (T3 #40076).
use crate::desktop::t3::atividade_ui::passo_expande;
use crate::t3::timeline::StepKind;

#[test]
fn nota_inteira_na_linha_nao_abre() {
    assert!(!passo_expande(StepKind::Note, "Vou criar nota.txt.", "Vou criar nota.txt.", false));
    assert!(!passo_expande(StepKind::Note, "Vou criar nota.txt.", "Vou criar\n nota.txt.", false), "espaços e quebras não contam como corte");
}

#[test]
fn nota_cortada_abre() {
    assert!(passo_expande(StepKind::Note, "Vou criar um arquivo…", "Vou criar um arquivo bem comprido com muitas notas.", false));
}

#[test]
fn nota_que_falhou_abre_e_outros_passos_seguem_o_detalhe() {
    assert!(passo_expande(StepKind::Note, "x", "x", true));
    assert!(passo_expande(StepKind::Command, "Rodou ls", "Rodou ls", false));
    assert!(!passo_expande(StepKind::Command, "Rodou ls", "", false));
    assert!(passo_expande(StepKind::Command, "Rodou ls", "", true));
}
