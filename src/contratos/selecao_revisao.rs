//! Rascunho de seleção do pull request (`packages/client-runtime/src/pullRequestSelection.ts`).
//! Nada é enviado até o seletor fechar, e o diff usa o host nesse instante.

pub const PULL_REQUEST_CHANGE_BATCH_LIMIT: usize = 25;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionDraft<T> {
    entries: Vec<(String, T, bool)>,
}

impl<T> SelectionDraft<T> {
    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
}

pub fn empty_selection<T>() -> SelectionDraft<T> {
    SelectionDraft { entries: Vec::new() }
}

pub fn is_selected<T>(draft: &SelectionDraft<T>, key: &str, host_selected: bool) -> bool {
    draft.entries.iter().find(|(entry, _, _)| entry == key).map(|(_, _, selected)| *selected).unwrap_or(host_selected)
}

pub fn toggle_selection<T: Clone>(draft: &SelectionDraft<T>, key: &str, item: T, host_selected: bool) -> SelectionDraft<T> {
    let mut next = draft.clone();
    let selected = !is_selected(draft, key, host_selected);
    if selected == host_selected {
        next.entries.retain(|(entry, _, _)| entry != key);
    } else if let Some(slot) = next.entries.iter_mut().find(|(entry, _, _)| entry == key) {
        *slot = (key.to_owned(), item, selected);
    } else {
        next.entries.push((key.to_owned(), item, selected));
    }
    next
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionChanges<T> {
    pub add: Vec<T>,
    pub remove: Vec<T>,
}

pub fn selection_changes<T: Clone>(draft: &SelectionDraft<T>, host_selected: impl Fn(&str, &T) -> bool) -> SelectionChanges<T> {
    let mut add = Vec::new();
    let mut remove = Vec::new();
    for (key, item, selected) in &draft.entries {
        if *selected == host_selected(key, item) { continue; }
        if *selected { add.push(item.clone()); } else { remove.push(item.clone()); }
    }
    SelectionChanges { add, remove }
}

pub fn change_batches<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
    if items.is_empty() { return Vec::new(); }
    items.chunks(PULL_REQUEST_CHANGE_BATCH_LIMIT).map(|chunk| chunk.to_vec()).collect()
}
