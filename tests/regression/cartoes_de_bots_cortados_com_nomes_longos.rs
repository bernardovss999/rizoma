// Bug do Bernardo (1920 px, bots reais): nomes e rotinas longos, sem espaços, estouravam o cartão "Seus bots" à direita.
use crate::desktop::testes_cartoes::cartoes_de_bots_com_texto_longo;

#[test]
fn cartoes_de_bots_com_nomes_longos_cabem_em_todas_as_larguras() {
    cartoes_de_bots_com_texto_longo();
}
