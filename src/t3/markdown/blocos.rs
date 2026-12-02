//! Leitura dos blocos do texto: títulos, parágrafos, listas, citações, tabelas, código cercado, `<details>` e fórmulas.

use super::*;

pub(super) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

pub(super) fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// Cerca de abertura: (caractere, tamanho, linguagem).
pub(super) fn fence_open(line: &str) -> Option<(char, usize, String)> {
    if indent_of(line) > 3 {
        return None;
    }
    let t = line.trim_start();
    let ch = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|c| *c == ch).count();
    if n < 3 {
        return None;
    }
    let info = t[n..].trim();
    if ch == '`' && info.contains('`') {
        return None;
    }
    // A info inteira fica no bloco (`ts title=notas.ts`). O primeiro token é a linguagem; o resto é título.
    Some((ch, n, info.to_string()))
}

pub(super) fn fence_close(line: &str, ch: char, n: usize) -> bool {
    let t = line.trim();
    indent_of(line) <= 3 && t.chars().all(|c| c == ch) && t.chars().count() >= n
}

pub(super) fn heading(line: &str) -> Option<(u8, &str)> {
    if indent_of(line) > 3 {
        return None;
    }
    let t = line.trim_start();
    let level = t.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = &t[level..];
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    // `## título ##`: os # do fim são decoração
    let rest = rest.trim();
    let rest = match rest.trim_end_matches('#') {
        r if r.is_empty() || r.ends_with(' ') => r.trim_end(),
        _ => rest,
    };
    Some((level as u8, rest))
}

pub(super) fn is_rule(line: &str) -> bool {
    if indent_of(line) > 3 {
        return false;
    }
    let t: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(ch) = t.chars().next() else { return false };
    matches!(ch, '-' | '*' | '_') && t.len() >= 3 && t.chars().all(|c| c == ch)
}

pub(super) struct Marker {
    indent: usize,
    ordered: bool,
    start: u64,
    /// Coluna onde o conteúdo do item começa (linhas seguintes com esse recuo são do item).
    content_col: usize,
    /// O texto da primeira linha do item, sem o marcador.
    rest: String,
}

pub(super) fn list_marker(line: &str) -> Option<Marker> {
    let indent = indent_of(line);
    let t = &line[indent..];
    let (ordered, start, mlen) = if t.starts_with(['-', '*', '+']) {
        (false, 1, 1)
    } else {
        let digits = t.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 || digits > 9 || !t[digits..].starts_with(['.', ')']) {
            return None;
        }
        (true, t[..digits].parse().ok()?, digits + 1)
    };
    let after = &t[mlen..];
    if !after.is_empty() && !after.starts_with(' ') {
        return None;
    }
    let spaces = after.len() - after.trim_start_matches(' ').len();
    // recuo exagerado depois do marcador (mais de 4 espaços): o conteúdo começa logo depois do marcador, e o texto é
    // texto do item, não código (markdownListIndentation do t3code)
    let content_col = if spaces == 0 || spaces > 4 { indent + mlen + 1 } else { indent + mlen + spaces };
    Some(Marker { indent, ordered, start, content_col, rest: after.trim_start().to_string() })
}

pub(super) fn is_quote(line: &str) -> bool {
    indent_of(line) <= 3 && line.trim_start().starts_with('>')
}

pub(super) fn split_row(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = if t.ends_with('|') && !t.ends_with("\\|") { &t[..t.len() - 1] } else { t };
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut in_code = false;
    let mut math: Option<(char, bool)> = None;
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && chars.get(i + 1).is_some_and(|x| *x == '(' || *x == ')') {
            let next = chars[i + 1];
            if math == Some(('(', false)) && next == ')' {
                math = None;
            } else if math.is_none() && next == '(' {
                math = Some(('(', false));
            }
            cell.push(c);
            cell.push(next);
            i += 2;
            continue;
        }
        if c == '\\' && chars.get(i + 1).is_some_and(|x| *x == '[' || *x == ']') {
            let next = chars[i + 1];
            if math == Some(('[', false)) && next == ']' {
                math = None;
            } else if math.is_none() && next == '[' {
                math = Some(('[', false));
            }
            cell.push(c);
            cell.push(next);
            i += 2;
            continue;
        }
        if c == '$' {
            let double = chars.get(i + 1) == Some(&'$');
            let close = (math == Some(('$', double))) || (math == Some(('$', false)) && !double);
            if close {
                math = None;
            } else if math.is_none() {
                math = Some(('$', double));
            }
            cell.push(c);
            i += 1;
            if double {
                cell.push('$');
                i += 1;
            }
            continue;
        }
        match c {
            '\\' if chars.get(i + 1) == Some(&'|') => {
                cell.push('|');
                i += 2;
            }
            '`' => {
                in_code = !in_code;
                cell.push(c);
                i += 1;
            }
            '|' if !in_code && math.is_none() => {
                cells.push(std::mem::take(&mut cell).trim().to_string());
                i += 1;
            }
            _ => { cell.push(c); i += 1; }
        }
    }
    cells.push(cell.trim().to_string());
    cells
}

pub(super) fn table_delimiter(line: &str) -> Option<Vec<Align>> {
    if !line.contains('-') {
        return None;
    }
    let cells = split_row(line);
    cells
        .iter()
        .map(|c| {
            let inner = c.trim_start_matches(':').trim_end_matches(':');
            if inner.is_empty() || !inner.chars().all(|ch| ch == '-') {
                return None;
            }
            Some(match (c.starts_with(':'), c.ends_with(':')) {
                (true, true) => Align::Center,
                (true, false) => Align::Left,
                (false, true) => Align::Right,
                _ => Align::None,
            })
        })
        .collect()
}

pub(super) fn table_start(lines: &[String], i: usize) -> Option<Vec<Align>> {
    let head = lines.get(i)?;
    let align = table_delimiter(lines.get(i + 1)?)?;
    (head.contains('|') && split_row(head).len() == align.len()).then_some(align)
}

/// Começa um bloco que interrompe um parágrafo.
pub(super) fn starts_block(line: &str) -> bool {
    fence_open(line).is_some() || math_block_open(line).is_some() || heading(line).is_some() || is_rule(line) || is_quote(line) || list_marker(line).is_some() || details_open(line).is_some()
}

pub(super) fn details_open(line: &str) -> Option<bool> {
    let t = line.trim().to_ascii_lowercase();
    if t.starts_with("<details>") {
        Some(false)
    } else if t.starts_with("<details open>") {
        Some(true)
    } else {
        None
    }
}

/// Lê de `<details>` até o `</details>` correspondente (ou o fim do texto, no streaming).
pub(super) fn parse_details(lines: &[String], start: usize, open: bool) -> (Block, usize) {
    let first = lines[start].trim();
    let tag_len = if open { "<details open>".len() } else { "<details>".len() };
    let mut inner: Vec<String> = Vec::new();
    let resto = first[tag_len..].trim();
    if !resto.is_empty() {
        inner.push(resto.to_string());
    }
    let mut depth = 1;
    let mut i = start + 1;
    while i < lines.len() {
        let t = lines[i].trim().to_ascii_lowercase();
        if details_open(&lines[i]).is_some() {
            depth += 1;
        }
        if t.ends_with("</details>") {
            depth -= 1;
            if depth == 0 {
                let linha = lines[i].trim();
                let antes = linha[..linha.len() - "</details>".len()].trim();
                if !antes.is_empty() {
                    inner.push(antes.to_string());
                }
                i += 1;
                break;
            }
        }
        inner.push(lines[i].clone());
        i += 1;
    }
    let juntas = inner.join("\n");
    let lower = juntas.to_ascii_lowercase();
    let mut summary = String::new();
    let mut corpo = juntas.clone();
    if let (Some(a), Some(b)) = (lower.find("<summary>"), lower.find("</summary>")) {
        if a < b && lower[..a].trim().is_empty() {
            summary = juntas[a + "<summary>".len()..b].trim().to_string();
            corpo = juntas[b + "</summary>".len()..].to_string();
        }
    }
    if summary.is_empty() {
        summary = "Detalhes".to_string();
    }
    let linhas: Vec<String> = corpo.split('\n').map(str::to_string).collect();
    (Block::Details { summary, open, body: parse_lines(&linhas) }, i)
}

pub(super) fn math_block_open(line: &str) -> Option<&'static str> {
    match line.trim() {
        "$$" => Some("$$"),
        "\\[" => Some("\\["),
        _ => None,
    }
}

/// `![alt](url)` sozinho no parágrafo (`ChatMarkdownMedia.tsx`): vira imagem em bloco, não link.
pub(super) fn so_imagem(text: &str) -> Option<(String, String)> {
    let t = text.trim();
    if !t.starts_with("![") || !t.ends_with(')') {
        return None;
    }
    match parse_inline(t).as_slice() {
        [Inline::Link { text, url }] if !url.is_empty() => Some((text.clone(), url.clone())),
        _ => None,
    }
}

pub(super) fn parse_lines(lines: &[String]) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        if is_blank(line) {
            i += 1;
            continue;
        }
        // ENCAIXE: c-polimento, bloco de código por recuo de 4 espaços.
        if let Some((code, next)) = crate::t3::polimento::codigo_por_recuo::ler(lines, i) {
            blocks.push(Block::CodeBlock { lang: String::new(), code, closed: true });
            i = next;
            continue;
        }
        if let Some((ch, n, lang)) = fence_open(line) {
            let indent = indent_of(line);
            let mut code = Vec::new();
            let mut closed = false;
            i += 1;
            while i < lines.len() {
                if fence_close(&lines[i], ch, n) {
                    closed = true;
                    i += 1;
                    break;
                }
                // o recuo da cerca sai de cada linha do código
                let l = &lines[i];
                code.push(l[indent_of(l).min(indent)..].to_string());
                i += 1;
            }
            if closed && lang.split_whitespace().next().unwrap_or("").eq_ignore_ascii_case("math") {
                blocks.push(Block::Math(code.join("\n")));
            } else {
                blocks.push(Block::CodeBlock { lang, code: code.join("\n"), closed });
            }
            continue;
        }
        if let Some(open) = math_block_open(line) {
            if let Some(close) = lines[i + 1..].iter().position(|candidate| {
                let t = candidate.trim();
                if open == "$$" { t == "$$" } else { t == "\\]" }
            }).map(|offset| i + 1 + offset) {
                blocks.push(Block::Math(lines[i + 1..close].join("\n")));
                i = close + 1;
                continue;
            }
        }
        if let Some(open) = details_open(line) {
            let (block, next) = parse_details(lines, i, open);
            blocks.push(block);
            i = next;
            continue;
        }
        if let Some((level, text)) = heading(line) {
            blocks.push(Block::Heading { level, text: parse_inline(text) });
            i += 1;
            continue;
        }
        // `- - -` e `* * *` são linha, não lista (a linha vence o item de lista)
        if is_rule(line) {
            blocks.push(Block::Rule);
            i += 1;
            continue;
        }
        if is_quote(line) {
            let mut inner = Vec::new();
            while i < lines.len() && !is_blank(&lines[i]) {
                let l = &lines[i];
                if is_quote(l) {
                    let t = l.trim_start()[1..].to_string();
                    inner.push(t.strip_prefix(' ').map(str::to_string).unwrap_or(t));
                } else if starts_block(l) {
                    break;
                } else {
                    inner.push(l.trim_start().to_string()); // continuação preguiçosa do parágrafo citado
                }
                i += 1;
            }
            blocks.push(Block::Quote(parse_lines(&inner)));
            continue;
        }
        if let Some(align) = table_start(lines, i) {
            let header = split_row(line).iter().map(|c| parse_inline(c)).collect();
            let cols = align.len();
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() && !is_blank(&lines[i]) && lines[i].contains('|') && !starts_block(&lines[i]) {
                let mut cells: Vec<Vec<Inline>> = split_row(&lines[i]).iter().map(|c| parse_inline(c)).collect();
                cells.resize(cols, Vec::new());
                rows.push(cells);
                i += 1;
            }
            blocks.push(Block::Table { header, align, rows });
            continue;
        }
        if let Some(first) = list_marker(line) {
            let (block, next) = parse_list(lines, i, first);
            blocks.push(block);
            i = next;
            continue;
        }
        // parágrafo
        let mut text = vec![line.trim_start().to_string()];
        i += 1;
        let mut setext = None;
        while i < lines.len() && !is_blank(&lines[i]) {
            let l = &lines[i];
            let t = l.trim();
            if indent_of(l) <= 3 && !t.is_empty() && t.chars().all(|c| c == '=') {
                setext = Some(1);
                i += 1;
                break;
            }
            if indent_of(l) <= 3 && !t.is_empty() && t.chars().all(|c| c == '-') {
                setext = Some(2);
                i += 1;
                break;
            }
            if starts_block(l) || table_start(lines, i).is_some() {
                break;
            }
            text.push(l.trim_start().to_string());
            i += 1;
        }
        let joined = text.join("\n");
        if setext.is_none()
            && let Some((alt, url)) = so_imagem(&joined)
        {
            blocks.push(Block::Image { alt, url });
            continue;
        }
        let inline = parse_inline(&joined);
        blocks.push(match setext {
            Some(level) => Block::Heading { level, text: inline },
            None => Block::Paragraph(inline),
        });
    }
    blocks
}

pub(super) fn same_list(a: &Marker, b: &Marker, first_content_col: usize) -> bool {
    a.ordered == b.ordered && b.indent < first_content_col && b.indent + 3 >= a.indent
}

pub(super) fn parse_list(lines: &[String], mut i: usize, first: Marker) -> (Block, usize) {
    let (ordered, start, content_limit) = (first.ordered, first.start, first.content_col);
    let mut items = Vec::new();
    let mut marker = first;
    loop {
        let content_col = marker.content_col;
        let mut item_lines = vec![marker.rest.clone()];
        i += 1;
        let mut next: Option<Marker> = None;
        while i < lines.len() {
            let l = &lines[i];
            if is_blank(l) {
                let Some(j) = (i..lines.len()).find(|k| !is_blank(&lines[*k])) else {
                    i = lines.len();
                    break;
                };
                if indent_of(&lines[j]) >= content_col {
                    item_lines.extend(std::iter::repeat_n(String::new(), j - i));
                    i = j;
                    continue;
                }
                if let Some(m) = list_marker(&lines[j]).filter(|m| same_list(&marker, m, content_limit)) {
                    i = j;
                    next = Some(m);
                }
                break;
            }
            if indent_of(l) >= content_col {
                item_lines.push(l[content_col..].to_string());
                i += 1;
                continue;
            }
            if let Some(m) = list_marker(l) {
                if same_list(&marker, &m, content_limit) {
                    next = Some(m);
                }
                break;
            }
            if starts_block(l) {
                break;
            }
            item_lines.push(l.trim_start().to_string()); // continuação preguiçosa
            i += 1;
        }
        let mut checked = None;
        if let Some(first_line) = item_lines.first_mut() {
            for (prefix, value) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] {
                if let Some(rest) = first_line.strip_prefix(prefix) {
                    checked = Some(value);
                    *first_line = rest.to_string();
                    break;
                }
            }
            if checked.is_none() && (first_line == "[ ]" || first_line == "[x]" || first_line == "[X]") {
                checked = Some(first_line != "[ ]");
                first_line.clear();
            }
        }
        items.push(ListItem { checked, blocks: parse_lines(&item_lines) });
        match next {
            Some(m) => marker = m,
            None => break,
        }
    }
    (Block::List { ordered, start, items }, i)
}
