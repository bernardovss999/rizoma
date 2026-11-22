// Abrir a conversa pai, a conversa do subagente e a aprovação da thread filha.
use super::{PedidoFilha, e_filha_de_subagente, id_da_filha, id_do_pai, meta_de_filha, nota_de_filha, pedido_da_meta, rotulo_abrir_filha, rotulo_abrir_pai, rotulo_subagente_de};

#[test]
fn rotulos_de_abrir_pai_filha_e_aprovacao() {
    assert_eq!(rotulo_abrir_pai(), "Abrir conversa pai");
    assert_eq!(rotulo_abrir_filha(PedidoFilha::Nenhum), "Abrir conversa do subagente");
    assert_eq!(rotulo_abrir_filha(PedidoFilha::Aprovacao), "Abrir aprovação");
    assert_eq!(rotulo_abrir_filha(PedidoFilha::Pergunta), "Abrir pergunta");
    assert_eq!(rotulo_subagente_de("Menu"), "Subagente de Menu");
}

#[test]
fn filha_guarda_o_pai_e_a_aprovacao() {
    let meta = meta_de_filha("pai-1");
    assert!(e_filha_de_subagente("pai-1", Some(&meta)));
    assert!(!e_filha_de_subagente("", Some(&meta)));
    assert!(!e_filha_de_subagente("pai-1", None));
    assert_eq!(id_do_pai(Some(&meta), "outro"), "pai-1");
    assert_eq!(pedido_da_meta(Some(&serde_json::json!({"pedido":"aprovacao"})), false), PedidoFilha::Aprovacao);
    assert_eq!(pedido_da_meta(None, true), PedidoFilha::Pergunta);
    assert_eq!(pedido_da_meta(None, false), PedidoFilha::Nenhum);
    assert_eq!(id_da_filha("pai/1", "toolu_A"), "pai-1-sub-toolu_A");
    assert!(nota_de_filha("Menu").contains("Menu"));
}
