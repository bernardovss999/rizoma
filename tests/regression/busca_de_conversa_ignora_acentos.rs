// A busca de conversa para ligar/mencionar acha "Café planning" digitando "cafe" (T3 #39557).
use crate::t3::composer::{casa_titulo_de_conversa, conversas_para_mencao};

#[test]
fn casa_com_e_sem_acento() {
    assert!(casa_titulo_de_conversa("cafe", "Café planning"));
    assert!(casa_titulo_de_conversa("café", "Café planning"));
    assert!(casa_titulo_de_conversa("CAFÉ PLAN", "Café planning"));
    assert!(casa_titulo_de_conversa("cafe", "Cafe\u{301} planning"), "título em NFD");
    assert!(!casa_titulo_de_conversa("chá", "Café planning"));
}

#[test]
fn menu_de_mencao_acha_a_conversa_acentuada() {
    let itens = [("a", "Café planning", false), ("b", "Outra", false), ("c", "Cafe arquivado", true)];
    assert_eq!(conversas_para_mencao(None, itens, "cafe"), vec!["a"]);
}
