// A âncora da lista para no primeiro id, mesmo quando ele não é o pedido.
use crate::contratos::lista_chat::{resolve_chat_list_anchored_end_space, CHAT_LIST_ANCHOR_OFFSET};

#[test]
fn primeiro_id_decide() {
    let items = [(None,), (Some("outra"),), (Some("alvo"),)];
    assert!(resolve_chat_list_anchored_end_space(&items, Some("alvo"), |item| item.0, None).is_none());
    let items = [(None,), (Some("alvo"),)];
    let space = resolve_chat_list_anchored_end_space(&items, Some("alvo"), |item| item.0, None).unwrap();
    assert_eq!(space.anchor_index, 1);
    assert_eq!(space.anchor_offset, CHAT_LIST_ANCHOR_OFFSET);
    assert!(resolve_chat_list_anchored_end_space(&items, None, |item| item.0, None).is_none());
}
