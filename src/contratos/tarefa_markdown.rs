//! Marca `[ ]` de uma tarefa e o deslocamento dela na primeira linha (`markdownTaskList.ts`).

pub fn task_list_marker_offset(markdown: &str, list_item_start: usize) -> Option<usize> {
    let tail = markdown.get(list_item_start..)?;
    let line = tail.split('\n').next().unwrap_or(tail);
    let bytes = line.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    let marker = if bytes.get(index).is_some_and(|c| matches!(c, b'-' | b'+' | b'*')) {
        index + 1
    } else {
        let digits = bytes[index..].iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 || !matches!(bytes.get(index + digits), Some(b'.' | b')')) {
            return None;
        }
        index + digits + 1
    };
    while marker < bytes.len() && index < bytes.len() && bytes.get(marker).is_some_and(|c| c.is_ascii_whitespace()) {
        break;
    }
    let mut cursor = marker;
    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    if bytes.get(cursor) == Some(&b'[')
        && bytes.get(cursor + 1).is_some_and(|c| matches!(c, b' ' | b'x' | b'X'))
        && bytes.get(cursor + 2) == Some(&b']')
    {
        Some(list_item_start + cursor)
    } else {
        None
    }
}

pub fn set_markdown_task_checked(markdown: &str, marker_offset: usize, checked: bool) -> String {
    let bytes = markdown.as_bytes();
    if bytes.get(marker_offset) != Some(&b'[')
        || !bytes.get(marker_offset + 1).is_some_and(|c| matches!(c, b' ' | b'x' | b'X'))
        || bytes.get(marker_offset + 2) != Some(&b']')
    {
        return markdown.to_owned();
    }
    let mut out = String::with_capacity(markdown.len());
    out.push_str(&markdown[..marker_offset + 1]);
    out.push(if checked { 'x' } else { ' ' });
    out.push_str(&markdown[marker_offset + 2..]);
    out
}
