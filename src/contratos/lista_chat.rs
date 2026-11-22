//! Espaço no fim da lista de conversas, ancorado no primeiro id.
//! Espelha `packages/shared/src/chatList.ts`.

pub const CHAT_LIST_ANCHOR_OFFSET: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnchoredEndSpace {
    pub anchor_index: usize,
    pub anchor_offset: usize,
}

pub fn resolve_chat_list_anchored_end_space<Item, Anchor>(
    items: &[Item],
    anchor_id: Option<Anchor>,
    get_anchor_id: impl Fn(&Item) -> Option<Anchor>,
    anchor_offset: Option<usize>,
) -> Option<AnchoredEndSpace>
where
    Anchor: PartialEq,
{
    let anchor_id = anchor_id?;
    for (index, item) in items.iter().enumerate() {
        let Some(item_anchor) = get_anchor_id(item) else {
            continue;
        };
        return (item_anchor == anchor_id).then_some(AnchoredEndSpace {
            anchor_index: index,
            anchor_offset: anchor_offset.unwrap_or(CHAT_LIST_ANCHOR_OFFSET),
        });
    }
    None
}
