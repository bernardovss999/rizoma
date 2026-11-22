//! Links clicáveis no terminal (`terminal-links.ts` do T3): URLs e caminhos de arquivo (`src/a.ts:12:3`) numa linha
//! de saída. Ctrl+clique abre; a URL vai para a prévia/navegador e o caminho para o painel de arquivos.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT (apps/web/src/terminal-links.ts).
//! Sem `regex`: o varredor abaixo reproduz os padrões do T3. Posições são em caracteres (colunas do terminal).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum LinkKind {
    Url,
    Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct Link {
    pub kind: LinkKind,
    pub text: String,
    pub start: usize,
    pub end: usize,
}

const DELIMS: [char; 5] = ['"', '\'', '`', '<', '>'];

fn is_delim(c: char) -> bool {
    c.is_whitespace() || DELIMS.contains(&c)
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || "._$+@-".contains(c)
}

fn is_sep(c: char) -> bool {
    c == '/' || c == '\\'
}

fn overlaps(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

fn is_drive_prefix(c: &[char], i: usize) -> bool {
    c.get(i).is_some_and(|x| x.is_ascii_alphabetic()) && c.get(i + 1) == Some(&':') && c.get(i + 2).is_some_and(|x| is_sep(*x))
}

/// Tamanho do prefixo de caminho absoluto/relativo em `i` (`~/`, `./`, `../`, `/`, `C:\`, `\\`), ou 0.
fn path_prefix(c: &[char], i: usize) -> usize {
    let at = |k: usize| c.get(i + k).copied();
    match at(0) {
        Some('~') if at(1).is_some_and(is_sep) => 2,
        Some('.') if at(1).is_some_and(is_sep) => 2,
        Some('.') if at(1) == Some('.') && at(2).is_some_and(is_sep) => 3,
        Some('/') => 1,
        Some('\\') if at(1) == Some('\\') => 2,
        _ if is_drive_prefix(c, i) => 3,
        _ => 0,
    }
}

/// Tira pontuação final e fechamentos sem par (`)`, `]`, `}`), como o T3.
fn trim_closing(value: &[char], path: bool) -> usize {
    let mut end = value.len();
    while end > 0 && (if path { ".,;:!?" } else { ".,;!?" }).contains(value[end - 1]) {
        end -= 1;
    }
    let output = &value[..end];
    let mut end = output.len();
    for (open, close) in [('(', ')'), (']', ']'), ('{', '}')].map(|(o, c)| if o == ']' { ('[', c) } else { (o, c) }) {
        if end == 0 || output[end - 1] != close {
            continue;
        }
        let closes = output.iter().filter(|x| **x == close).count() as isize;
        let opens = output.iter().filter(|x| **x == open).count() as isize;
        let mut excess = closes - opens;
        while excess > 0 && end > 0 && output[end - 1] == close {
            end -= 1;
            excess -= 1;
        }
    }
    end
}

fn collect_urls(c: &[char], taken: &[(usize, usize)]) -> Vec<Link> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let rest: String = c[i..c.len().min(i + 8)].iter().collect::<String>().to_ascii_lowercase();
        if rest.starts_with("http://") || rest.starts_with("https://") {
            let mut j = i;
            while j < c.len() && !is_delim(c[j]) {
                j += 1;
            }
            let end = i + trim_closing(&c[i..j], false);
            if end > i && !taken.iter().any(|t| overlaps((i, end), *t)) {
                found.push(Link { kind: LinkKind::Url, text: c[i..end].iter().collect(), start: i, end });
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    found
}

fn digits(c: &[char], mut i: usize) -> usize {
    let s = i;
    while c.get(i).is_some_and(|x| x.is_ascii_digit()) {
        i += 1;
    }
    i - s
}

/// `(:\d+){0,2}` a partir de `i`; devolve o fim.
fn position_end(c: &[char], mut i: usize, max: usize) -> usize {
    for _ in 0..max {
        if c.get(i) == Some(&':') && digits(c, i + 1) > 0 {
            i += 1 + digits(c, i + 1);
        } else {
            break;
        }
    }
    i
}

fn quoted_inner_is_path(inner: &[char]) -> bool {
    if inner.is_empty() {
        return false;
    }
    if path_prefix(inner, 0) > 0 {
        return true;
    }
    let plain = |x: char| x.is_alphanumeric() || "._ -".contains(x);
    // `nome com espaço/arquivo`: caracteres comuns e depois uma barra.
    if let Some(sep) = inner.iter().position(|x| is_sep(*x)) {
        if sep > 0 && inner[..sep].iter().all(|x| plain(*x)) {
            return true;
        }
    }
    // `arquivo.ext` com posição opcional.
    let mut stem_end = inner.len();
    let mut k = inner.len();
    for _ in 0..2 {
        let mut d = k;
        while d > 0 && inner[d - 1].is_ascii_digit() {
            d -= 1;
        }
        if d < k && d > 0 && inner[d - 1] == ':' {
            k = d - 1;
            stem_end = k;
        } else {
            break;
        }
    }
    let stem = &inner[..stem_end];
    let Some(dot) = stem.iter().rposition(|x| *x == '.') else { return false };
    dot > 0 && stem[..dot].iter().all(|x| plain(*x)) && stem.len() > dot + 1 && stem[dot + 1..].iter().all(|x| x.is_alphanumeric() || *x == '_' || *x == '-')
}

fn collect_quoted(c: &[char], taken: &[(usize, usize)]) -> Vec<Link> {
    let mut found: Vec<Link> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let q = c[i];
        if !matches!(q, '"' | '\'' | '`') {
            i += 1;
            continue;
        }
        // Fecha na primeira aspa igual cujo conteúdo é um caminho; senão segue.
        let mut closed = None;
        let mut j = i + 1;
        while j < c.len() {
            if c[j] == q {
                if quoted_inner_is_path(&c[i + 1..j]) {
                    closed = Some(j);
                }
                break;
            }
            j += 1;
        }
        let Some(j) = closed else {
            i += 1;
            continue;
        };
        let pos_end = position_end(c, j + 1, 2);
        let mut text: String = c[i + 1..j].iter().collect();
        text.extend(&c[j + 1..pos_end]);
        let start = i + 1;
        let end = start + (j - i - 1) + (pos_end - j - 1) + usize::from(pos_end > j + 1);
        if !taken.iter().any(|t| overlaps((start, end), *t)) && !found.iter().any(|f| overlaps((start, end), (f.start, f.end))) {
            found.push(Link { kind: LinkKind::Path, text, start, end });
        }
        i = pos_end.max(j + 1);
    }
    found
}

fn ts_location_follows(c: &[char], i: usize) -> bool {
    // `: error TS1234:` ou `: warning TS1234:` logo depois de `(l,c)`.
    let rest: String = c[i..].iter().take(40).collect();
    let Some(r) = rest.strip_prefix(':') else { return false };
    let r = r.trim_start();
    let Some(r) = r.strip_prefix("error TS").or_else(|| r.strip_prefix("warning TS")) else { return false };
    let n = r.chars().take_while(char::is_ascii_digit).count();
    n > 0 && r[n..].starts_with(':')
}

fn paren_position(c: &[char], i: usize) -> Option<usize> {
    if c.get(i) != Some(&'(') {
        return None;
    }
    let a = digits(c, i + 1);
    if a == 0 || c.get(i + 1 + a) != Some(&',') {
        return None;
    }
    let b = digits(c, i + 2 + a);
    if b == 0 || c.get(i + 2 + a + b) != Some(&')') {
        return None;
    }
    let end = i + 3 + a + b;
    ts_location_follows(c, end).then_some(end)
}

/// Caminho que começa em `i`, ou `None`.
fn path_at(c: &[char], i: usize) -> Option<usize> {
    let prefix = path_prefix(c, i);
    if prefix > 0 {
        let mut j = i + prefix;
        while j < c.len() && !is_delim(c[j]) {
            j += 1;
        }
        if j == i + prefix {
            return None;
        }
        return Some(j);
    }
    if i > 0 && is_name(c[i - 1]) {
        return None;
    }
    let mut j = i;
    while j < c.len() && is_name(c[j]) {
        j += 1;
    }
    if j == i {
        return None;
    }
    let name_end = j;
    // Segmentos `/seg`, com `[id]`, `[[...id]]` e `(grupo)/`.
    let mut segments = 0;
    while j < c.len() && is_sep(c[j]) {
        let mut k = j + 1;
        let mut got = false;
        loop {
            if k < c.len() && is_name(c[k]) {
                k += 1;
                got = true;
            } else if k < c.len() && c[k] == '[' {
                let mut m = k + 1;
                while m < c.len() && c[m] == '[' {
                    m += 1;
                }
                let s = m;
                while m < c.len() && (c[m].is_alphanumeric() || "._-".contains(c[m])) {
                    m += 1;
                }
                let mut e = m;
                while e < c.len() && c[e] == ']' {
                    e += 1;
                }
                if m > s && e > m && e - m <= 2 {
                    k = e;
                    got = true;
                } else {
                    break;
                }
            } else if k < c.len() && c[k] == '(' {
                let mut m = k + 1;
                while m < c.len() && (c[m].is_alphanumeric() || "._-".contains(c[m])) {
                    m += 1;
                }
                if m > k + 1 && c.get(m) == Some(&')') && c.get(m + 1).is_some_and(|x| is_sep(*x)) {
                    k = m + 1;
                    got = true;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        if !got {
            break;
        }
        j = k;
        segments += 1;
    }
    if segments == 0 {
        // `arquivo.ext` solto só com `:linha:coluna` ou local de erro do TypeScript.
        let run = &c[i..name_end];
        let dot = run.iter().rposition(|x| *x == '.')?;
        let ext = &run[dot + 1..];
        let ok_ext = ext.first().is_some_and(|x| x.is_alphabetic()) && ext.iter().all(|x| x.is_alphanumeric() || *x == '_' || *x == '-');
        if dot == 0 || !ok_ext {
            return None;
        }
        let pos_follows = c.get(name_end) == Some(&':') && digits(c, name_end + 1) > 0 && {
            let after = name_end + 1 + digits(c, name_end + 1);
            c.get(after) == Some(&':') && digits(c, after + 1) > 0
        };
        if !pos_follows && paren_position(c, name_end).is_none() {
            return None;
        }
        j = name_end;
    }
    if let Some(e) = paren_position(c, j) {
        return Some(e);
    }
    Some(position_end(c, j, 2))
}

fn collect_paths(c: &[char], taken: &[(usize, usize)]) -> Vec<Link> {
    let mut found: Vec<Link> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if is_delim(c[i]) {
            i += 1;
            continue;
        }
        let Some(raw_end) = path_at(c, i) else {
            i += 1;
            continue;
        };
        let end = i + trim_closing(&c[i..raw_end], true);
        let mut text: String = c[i..end].iter().collect();
        if end <= i || text.starts_with("http://") || text.starts_with("https://") {
            i = raw_end.max(i + 1);
            continue;
        }
        if text.ends_with(')') && ts_location_follows(c, end) {
            // `(l,c)` do TypeScript vira `:l:c`.
            if let Some(open) = text.rfind('(') {
                let inner = text[open + 1..text.len() - 1].replace(',', ":");
                text = format!("{}:{inner}", &text[..open]);
            }
        }
        if !taken.iter().any(|t| overlaps((i, end), *t)) && !found.iter().any(|f| overlaps((i, end), (f.start, f.end))) {
            found.push(Link { kind: LinkKind::Path, text, start: i, end });
        }
        i = raw_end.max(i + 1);
    }
    found
}

/// Trechos que não são caminhos: `redis://host/0` e `GET /rota?x=1`.
fn non_path_ranges(c: &[char]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut i = 0;
    while i + 2 < c.len() {
        if c[i] == ':' && c[i + 1] == '/' && c[i + 2] == '/' {
            let mut s = i;
            while s > 0 && (c[s - 1].is_ascii_alphanumeric() || "+.-".contains(c[s - 1])) {
                s -= 1;
            }
            let mut a = s;
            while a < i && matches!(c[a], '+' | '-') {
                a += 1;
            }
            if i - a >= 2 && c[a].is_ascii_alphabetic() {
                let mut e = i + 3;
                while e < c.len() && !is_delim(c[e]) {
                    e += 1;
                }
                ranges.push((s, e));
                i = e;
                continue;
            }
        }
        i += 1;
    }
    for method in ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "CONNECT", "TRACE", "proxying"] {
        let m: Vec<char> = method.chars().collect();
        for at in 0..c.len() {
            if c[at..].len() < m.len() || c[at..at + m.len()] != m[..] || (at > 0 && !is_delim(c[at - 1])) {
                continue;
            }
            let mut j = at + m.len();
            let spaces = j;
            while j < c.len() && c[j].is_whitespace() {
                j += 1;
            }
            if j == spaces {
                continue;
            }
            if c.get(j).is_some_and(|x| matches!(x, '"' | '\'' | '`')) {
                j += 1;
            }
            let mut e = j;
            while e < c.len() && !c[e].is_whitespace() {
                e += 1;
            }
            let token = &c[j..e];
            let head = token.iter().position(|x| *x == '/');
            let route = head == Some(0) || head.is_some_and(|h| h > 0 && token[..h].iter().all(|x| x.is_ascii_alphanumeric() || "_-".contains(*x)));
            if route && token.contains(&'?') {
                ranges.push((at.saturating_sub(usize::from(at > 0)), e));
            }
        }
    }
    ranges
}

/// A cauda de um remoto SCP (`git@github.com:acme/x.git`) não é caminho.
fn scp_tails(c: &[char]) -> Vec<(usize, usize)> {
    let word = |x: char| x.is_alphanumeric() || x == '_' || x == '.' || x == '-';
    let mut tails = Vec::new();
    for (at, ch) in c.iter().enumerate() {
        if *ch != '@' {
            continue;
        }
        let mut s = at;
        while s > 0 && word(c[s - 1]) {
            s -= 1;
        }
        if s == at || (s > 0 && c[s - 1] == '@') {
            continue;
        }
        let mut h = at + 1;
        while h < c.len() && word(c[h]) {
            h += 1;
        }
        if h == at + 1 || c.get(h) != Some(&':') {
            continue;
        }
        let mut e = h + 1;
        while e < c.len() && !is_delim(c[e]) {
            e += 1;
        }
        if e > h + 1 {
            tails.push((h + 1, e));
        }
    }
    tails
}

pub(in crate::desktop) fn extract_links(line: &str) -> Vec<Link> {
    let c: Vec<char> = line.chars().collect();
    let mut taken: Vec<(usize, usize)> = Vec::new();
    let mut out: Vec<Link> = Vec::new();
    // O prompt do PowerShell (`PS C:\a b>`) delimita o caminho com `PS ` e `>`.
    if line.starts_with("PS ") {
        let close = c.iter().position(|x| *x == '>');
        if let Some(close) = close
            && close > 3
            && (is_drive_prefix(&c, 3) || (c.get(3) == Some(&'\\') && c.get(4) == Some(&'\\')) || c.get(3) == Some(&'/'))
            && !c[3..close].iter().any(|x| *x == '\r' || *x == '\n')
        {
            out.push(Link { kind: LinkKind::Path, text: c[3..close].iter().collect(), start: 3, end: close });
            taken.push((0, close + 1));
        }
    }
    let urls = collect_urls(&c, &taken);
    taken.extend(urls.iter().map(|l| (l.start, l.end)));
    let quoted = collect_quoted(&c, &taken);
    taken.extend(quoted.iter().map(|l| (l.start, l.end)));
    let paths = collect_paths(&c, &taken);
    let non_path = non_path_ranges(&c);
    let tails = scp_tails(&c);
    out.extend(urls);
    out.extend(quoted.into_iter().chain(paths).filter(|l| !non_path.iter().any(|r| overlaps((l.start, l.end), *r)) && !tails.iter().any(|t| l.start >= t.0 && l.end <= t.1)));
    out.sort_by_key(|l| l.start);
    out
}

pub(in crate::desktop) fn is_url(value: &str) -> bool {
    let v = value.to_ascii_lowercase();
    v.starts_with("http://") || v.starts_with("https://")
}

/// Um alvo `caminho[:linha[:coluna]]` separado em partes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct Alvo {
    pub path: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

pub(in crate::desktop) fn parse_target(text: &str) -> Alvo {
    let mut rest = text;
    let mut nums: Vec<u32> = Vec::new();
    for _ in 0..2 {
        if let Some(i) = rest.rfind(':')
            && let Ok(n) = rest[i + 1..].parse::<u32>()
            && i > 1
        {
            nums.insert(0, n);
            rest = &rest[..i];
        } else {
            break;
        }
    }
    Alvo { path: rest.to_owned(), line: nums.first().copied(), column: nums.get(1).copied() }
}

/// O caminho absoluto de um alvo relativo à pasta `cwd` do terminal.
pub(in crate::desktop) fn resolve_path(path: &str, cwd: &str) -> String {
    let path = path.replace('\\', "/");
    let abs = path.starts_with('/') || path.starts_with("//") || path.as_bytes().get(1) == Some(&b':');
    if abs {
        return path;
    }
    let path = path.strip_prefix("./").unwrap_or(&path);
    format!("{}/{}", cwd.replace('\\', "/").trim_end_matches('/'), path)
}

/// Ctrl+clique (Cmd no Mac) abre o link.
pub(in crate::desktop) fn is_activation(ctrl: bool, command: bool, mac: bool) -> bool {
    if mac { command && !ctrl } else { ctrl && !command }
}

/// O link sob a coluna `col` de uma linha da tela do terminal (cada célula traz seu texto; vazia conta como espaço).
pub(in crate::desktop) fn link_na_coluna(celulas: &[String], col: usize) -> Option<Link> {
    let mut linha = String::new();
    let mut char_da_coluna = vec![0usize; celulas.len()];
    let mut n = 0usize;
    for (i, t) in celulas.iter().enumerate() {
        char_da_coluna[i] = n;
        let t = if t.is_empty() { " " } else { t.as_str() };
        n += t.chars().count();
        linha.push_str(t);
    }
    let alvo = *char_da_coluna.get(col)?;
    extract_links(linha.trim_end()).into_iter().find(|l| alvo >= l.start && alvo < l.end)
}

/// Abre um link do terminal: URL no navegador, caminho (sem `:linha:coluna`) no programa padrão.
pub(in crate::desktop) fn abrir_link(link: &Link, cwd: &str) {
    if link.kind == LinkKind::Url || is_url(&link.text) {
        super::painel_direito::abrir_no_sistema(std::path::Path::new(&link.text));
    } else {
        let alvo = parse_target(&link.text);
        super::painel_direito::abrir_no_sistema(std::path::Path::new(&resolve_path(&alvo.path, cwd)));
    }
}

#[cfg(test)]
#[path = "../../../tests/regression/terminal-links-clicaveis.rs"]
mod terminal_links_clicaveis;

#[cfg(test)]
#[path = "../../../tests/regression/terminal-link-na-coluna.rs"]
mod terminal_link_na_coluna;
