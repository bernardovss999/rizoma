//! Leitura dos trechos de um parágrafo, título ou célula: negrito, itálico, código, fórmulas, links e riscado.

use super::*;

/// Lê o texto de um parágrafo, título ou célula.
pub fn parse_inline(text: &str) -> Vec<Inline> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    inline_into(&chars, &mut out);
    merge_text(out)
}

pub(super) fn merge_text(items: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::new();
    for item in items {
        match (out.last_mut(), item) {
            (Some(Inline::Text(prev)), Inline::Text(t)) => prev.push_str(&t),
            (_, Inline::Text(t)) if t.is_empty() => {}
            (_, other) => out.push(other),
        }
    }
    out
}

pub(super) fn run_len(c: &[char], i: usize, ch: char) -> usize {
    c[i..].iter().take_while(|x| **x == ch).count()
}

/// Fim do código que começa em `i` (`n` crases): índice da crase de fechamento.
pub(super) fn code_close(c: &[char], i: usize, n: usize) -> Option<usize> {
    let mut j = i + n;
    while j < c.len() {
        if c[j] == '`' {
            let m = run_len(c, j, '`');
            if m == n {
                return Some(j);
            }
            j += m;
        } else {
            j += 1;
        }
    }
    None
}

pub(super) fn shell_variable(text: &str) -> bool {
    let name = text.trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    name.len() > 1
        && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && text[name.len()..].chars().all(|c| !c.is_ascii_alphanumeric() && c != '_')
}

/// Posição do fechamento de um delimitador matemático, sem atravessar código inline ou escapes.
pub(super) fn math_close(c: &[char], from: usize, delimiter: &str) -> Option<usize> {
    let mut j = from;
    while j < c.len() {
        if c[j] == '`' {
            let n = run_len(c, j, '`');
            j = code_close(c, j, n).map(|k| k + n).unwrap_or(j + n);
            continue;
        }
        if c[j] == '\\' {
            let next = c.get(j + 1).copied().unwrap_or('\0');
            if delimiter == "\\)" && next == ')' { return Some(j); }
            if delimiter == "\\]" && next == ']' { return Some(j); }
            j += 2;
            continue;
        }
        if delimiter.starts_with('$') && c[j] == '$' {
            let n = run_len(c, j, '$');
            if n == delimiter.len() {
                if delimiter == "$" {
                    if j == from || c[j - 1].is_whitespace() || c.get(j + 1).is_some_and(|x| x.is_ascii_digit()) {
                        return None;
                    }
                    let content: String = c[from..j].iter().collect();
                    if shell_variable(&content) { return None; }
                }
                return Some(j);
            }
            j += n;
            continue;
        }
        j += 1;
    }
    None
}

pub(super) fn valid_math(tex: &str) -> bool {
    !tex.trim().is_empty()
        && !tex.chars().next().is_some_and(char::is_whitespace)
        && !tex.chars().last().is_some_and(char::is_whitespace)
}

/// Procura o delimitador de fechamento (`count` vezes `ch`) a partir de `from`, pulando trechos de código e, para o
/// delimitador simples, os duplos (que são negrito aninhado). Devolve o início do fechamento.
pub(super) fn find_closer(c: &[char], from: usize, ch: char, count: usize) -> Option<usize> {
    let mut j = from;
    while j < c.len() {
        if c[j] == '`' {
            let n = run_len(c, j, '`');
            j = code_close(c, j, n).map(|k| k + n).unwrap_or(j + n);
            continue;
        }
        if c[j] == '\\' {
            j += 2;
            continue;
        }
        if c[j] == ch {
            let n = run_len(c, j, ch);
            let before_ok = j > from && !c[j - 1].is_whitespace();
            let after = c.get(j + n);
            let after_ok = ch != '_' || after.is_none_or(|a| !a.is_alphanumeric());
            if before_ok && after_ok && (n == count || (count == 2 && n > 2) || (count == 1 && n == 3)) {
                // num `***` de fechamento, o delimitador pedido fica no fim da sequência
                return Some(j + n - count);
            }
            j += n;
            continue;
        }
        j += 1;
    }
    None
}

pub(super) fn find_char(c: &[char], from: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut j = from;
    while j < c.len() {
        match c[j] {
            '\\' => j += 1,
            '`' => {
                let n = run_len(c, j, '`');
                if let Some(k) = code_close(c, j, n) {
                    j = k + n - 1;
                }
            }
            x if x == open => depth += 1,
            x if x == close => {
                if depth == 0 {
                    return Some(j);
                }
                depth -= 1;
            }
            _ => {}
        }
        j += 1;
    }
    None
}

pub(super) fn trim_url_end(url: &str) -> &str {
    let mut end = url.len();
    loop {
        let s = &url[..end];
        let Some(last) = s.chars().last() else { break };
        let unbalanced_paren = last == ')' && s.matches('(').count() < s.matches(')').count();
        if matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' | '*' | '_' | '~') || unbalanced_paren {
            end -= last.len_utf8();
        } else {
            break;
        }
    }
    &url[..end]
}

pub(super) fn inline_into(c: &[char], out: &mut Vec<Inline>) {
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut Vec<Inline>| {
        if !buf.is_empty() {
            out.push(Inline::Text(std::mem::take(buf)));
        }
    };
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch == '$' {
            let n = run_len(c, i, '$');
            if n <= 2 && c.get(i + n).is_some_and(|next| !next.is_whitespace()) {
                let delimiter = if n == 2 { "$$" } else { "$" };
                if let Some(close) = math_close(c, i + n, delimiter) {
                    let tex: String = c[i + n..close].iter().collect();
                    if valid_math(&tex) {
                        flush(&mut buf, out);
                        out.push(Inline::Math { tex, display: n == 2 });
                        i = close + n;
                        continue;
                    }
                }
            }
        }
        if ch == '\\' && matches!(c.get(i + 1), Some('(') | Some('[')) {
            let opening = c[i + 1];
            let delimiter = if opening == '(' { "\\)" } else { "\\]" };
            if let Some(close) = math_close(c, i + 2, delimiter) {
                let tex: String = c[i + 2..close].iter().collect();
                if valid_math(&tex) {
                    flush(&mut buf, out);
                    out.push(Inline::Math { tex, display: opening == '[' });
                    i = close + 2;
                    continue;
                }
            }
        }
        match ch {
            '\\' if c.get(i + 1).is_some_and(|n| n.is_ascii_punctuation()) => {
                buf.push(c[i + 1]);
                i += 2;
            }
            '\\' if c.get(i + 1) == Some(&'\n') => {
                flush(&mut buf, out);
                out.push(Inline::LineBreak);
                i += 2;
            }
            '\n' => {
                let hard = buf.ends_with("  ");
                let kept = buf.trim_end_matches(' ').len();
                buf.truncate(kept);
                if hard {
                    flush(&mut buf, out);
                    out.push(Inline::LineBreak);
                } else {
                    buf.push(' ');
                }
                i += 1;
                while c.get(i) == Some(&' ') {
                    i += 1;
                }
            }
            '`' => {
                let n = run_len(c, i, '`');
                match code_close(c, i, n) {
                    Some(j) => {
                        let mut code: String = c[i + n..j].iter().map(|x| if *x == '\n' { ' ' } else { *x }).collect();
                        if code.len() >= 2 && code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty() {
                            code = code[1..code.len() - 1].to_string();
                        }
                        flush(&mut buf, out);
                        out.push(Inline::Code(code));
                        i = j + n;
                    }
                    None => {
                        buf.extend(&c[i..i + n]);
                        i += n;
                    }
                }
            }
            '~' => {
                let n = run_len(c, i, '~');
                let opens = n >= 2 && c.get(i + n).is_some_and(|x| !x.is_whitespace());
                match find_closer(c, i + 2, '~', 2).filter(|_| opens && n == 2) {
                    Some(j) => {
                        flush(&mut buf, out);
                        let mut inner = Vec::new();
                        inline_into(&c[i + 2..j], &mut inner);
                        out.push(Inline::Strike(merge_text(inner)));
                        i = j + 2;
                    }
                    None => {
                        buf.extend(&c[i..i + n]);
                        i += n;
                    }
                }
            }
            '*' | '_' => {
                let n = run_len(c, i, ch);
                let next = c.get(i + n);
                let intraword = ch == '_' && i > 0 && c[i - 1].is_alphanumeric();
                let opens = next.is_some_and(|x| !x.is_whitespace()) && !intraword;
                if !opens {
                    buf.extend(&c[i..i + n]);
                    i += n;
                    continue;
                }
                let take = if n >= 2 { 2 } else { 1 };
                match find_closer(c, i + take, ch, take) {
                    Some(j) => {
                        flush(&mut buf, out);
                        let mut inner = Vec::new();
                        inline_into(&c[i + take..j], &mut inner);
                        let inner = merge_text(inner);
                        out.push(if take == 2 { Inline::Bold(inner) } else { Inline::Italic(inner) });
                        i = j + take;
                    }
                    None if take == 2 => {
                        // streaming: o negrito ainda não fechou; o resto fica em negrito, sem os asteriscos
                        flush(&mut buf, out);
                        let mut inner = Vec::new();
                        inline_into(&c[i + 2..], &mut inner);
                        out.push(Inline::Bold(merge_text(inner)));
                        i = c.len();
                    }
                    None => {
                        buf.push(ch);
                        i += 1;
                    }
                }
            }
            '!' | '[' => {
                let image = ch == '!';
                let open = if image { i + 1 } else { i };
                if c.get(open) != Some(&'[') {
                    buf.push(ch);
                    i += 1;
                    continue;
                }
                let link = find_char(c, open + 1, '[', ']').and_then(|close| {
                    if c.get(close + 1) != Some(&'(') {
                        return None;
                    }
                    // T3 #40781 / CommonMark: link não contém outro link; o de fora vira texto e o de dentro vale.
                    if !image && crate::t3::paridade_b::links_aninhados::tem_link_dentro(&c[open + 1..close]) {
                        return None;
                    }
                    let end = find_char(c, close + 2, '(', ')')?;
                    // T3 #40464: título com aspas que não fecham invalida o link.
                    let destino: String = c[close + 2..end].iter().collect();
                    if !crate::t3::paridade_b::links_aninhados::destino_valido(&destino) {
                        return None;
                    }
                    Some((close, end))
                });
                match link {
                    Some((close, end)) => {
                        let label: String = c[open + 1..close].iter().collect();
                        let target: String = c[close + 2..end].iter().collect();
                        let target = target.trim();
                        // `(url "título")`: o título fica de fora
                        let url = target.split_once(|x: char| x.is_whitespace()).map(|(u, _)| u).unwrap_or(target);
                        let url = url.trim_start_matches('<').trim_end_matches('>').to_string();
                        let text = if image { label } else { to_plain(&parse_inline(&label)) };
                        flush(&mut buf, out);
                        out.push(Inline::Link { text, url });
                        i = end + 1;
                    }
                    None => {
                        buf.push(ch);
                        i += 1;
                    }
                }
            }
            '<' => {
                let close = c[i + 1..].iter().position(|x| *x == '>' || x.is_whitespace()).map(|p| p + i + 1);
                let inner: String = close.filter(|j| c[*j] == '>').map(|j| c[i + 1..j].iter().collect()).unwrap_or_default();
                if inner.starts_with("http://") || inner.starts_with("https://") || inner.starts_with("mailto:") {
                    flush(&mut buf, out);
                    out.push(Inline::Link { text: inner.clone(), url: inner.clone() });
                    i += inner.chars().count() + 2;
                } else {
                    buf.push(ch);
                    i += 1;
                }
            }
            'h' | 'w' if i == 0 || !(c[i - 1].is_alphanumeric() || c[i - 1] == '/' || c[i - 1] == '.') => {
                let rest: String = c[i..].iter().take_while(|x| !x.is_whitespace() && **x != '<').collect();
                let is_url = rest.starts_with("https://") || rest.starts_with("http://") || (rest.starts_with("www.") && rest.len() > 4);
                let url = trim_url_end(&rest);
                if is_url && url.len() > 8.min(url.len()) && url.contains('.') {
                    flush(&mut buf, out);
                    let href = if url.starts_with("www.") { format!("http://{url}") } else { url.to_string() };
                    out.push(Inline::Link { text: url.to_string(), url: href });
                    i += url.chars().count();
                } else {
                    buf.push(ch);
                    i += 1;
                }
            }
            _ => {
                buf.push(ch);
                i += 1;
            }
        }
    }
    flush(&mut buf, out);
}
