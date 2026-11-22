//! Número escrito do item, quando foge da sequência (`markdownOrderedListNumbers.ts`).

#[derive(Clone, Debug)]
pub struct ListNode {
    pub kind: &'static str,
    pub ordered: bool,
    pub start: Option<u32>,
    pub offset: Option<usize>,
    pub value: Option<String>,
    pub children: Vec<ListNode>,
}

fn written_number(source: &str, offset: usize) -> Option<u32> {
    let tail = source.get(offset..)?;
    let tail = tail.trim_start_matches([' ', '\t']);
    let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).take(9).collect();
    if digits.is_empty() || digits.len() > 9 {
        return None;
    }
    let after = &tail[digits.len()..];
    if !after.starts_with(['.', ')']) {
        return None;
    }
    digits.parse().ok()
}

pub fn keep_ordered_list_numbers(node: &mut ListNode, source: &str) {
    if node.kind == "list" && node.ordered {
        let mut expected = node.start.unwrap_or(1);
        for item in &mut node.children {
            let value = item.offset.and_then(|offset| written_number(source, offset)).unwrap_or(expected);
            if value != expected {
                item.value = Some(value.to_string());
            }
            expected = value.saturating_add(1);
        }
    }
    for child in &mut node.children {
        keep_ordered_list_numbers(child, source);
    }
}
