//! Caminhos do compositor e de projetos (`packages/shared/src/path.ts`): Windows/UNC/WSL, nome de pasta,
//! caminho colado com aspas do Finder/Explorer e caminho relativo ao projeto.
//! `foldLatinDiacritics` cobre Latin-1, Latin Estendido-A e o vietnamita (tabela própria, sem NFKD completo).

pub fn is_windows_drive_path(value: &str) -> bool {
    let mut c = value.chars();
    match (c.next(), c.next()) {
        (Some(d), Some(':')) if d.is_ascii_alphabetic() => matches!(c.next(), None | Some('/') | Some('\\')),
        _ => false,
    }
}

pub fn is_unc_path(value: &str) -> bool {
    value.starts_with("\\\\")
}

pub fn is_network_path(value: &str) -> bool {
    let mut c = value.chars();
    matches!((c.next(), c.next()), (Some('/' | '\\'), Some('/' | '\\')))
}

fn is_sep(c: char) -> bool {
    c == '/' || c == '\\'
}

pub fn is_wsl_share_path(value: &str) -> bool {
    let lower = value.trim().to_lowercase();
    let mut chars = lower.chars();
    if !(chars.next().is_some_and(is_sep) && chars.next().is_some_and(is_sep)) {
        return false;
    }
    let mut rest = chars.as_str();
    let mut probe = rest.chars();
    if matches!(probe.next(), Some('?' | '.')) && probe.next().is_some_and(is_sep) {
        if let Some(after) = probe.as_str().strip_prefix("unc") {
            let mut a = after.chars();
            if a.next().is_some_and(is_sep) {
                rest = a.as_str();
            }
        }
    }
    let Some(rest) = rest.strip_prefix("wsl") else { return false };
    let rest = rest.strip_prefix(".localhost").or_else(|| rest.strip_prefix('$'));
    rest.is_some_and(|r| r.chars().next().is_some_and(is_sep))
}

pub fn is_windows_absolute_path(value: &str) -> bool {
    is_unc_path(value) || is_windows_drive_path(value)
}

pub fn is_explicit_relative_path(value: &str) -> bool {
    value == "." || value == ".." || ["./", "../", ".\\", "..\\"].iter().any(|p| value.starts_with(p))
}

fn is_root_path(value: &str) -> bool {
    if value == "/" || value == "\\" {
        return true;
    }
    let b: Vec<char> = value.chars().collect();
    b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == ':' && is_sep(b[2])
}

fn trim_trailing_path_separators(value: &str) -> String {
    if value.is_empty() || is_root_path(value) {
        return value.to_string();
    }
    let trimmed = if value.starts_with('/') {
        value.trim_end_matches('/')
    } else {
        value.trim_end_matches(is_sep)
    };
    if trimmed.is_empty() {
        return value.to_string();
    }
    let b: Vec<char> = trimmed.chars().collect();
    if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == ':' {
        return format!("{trimmed}\\");
    }
    trimmed.to_string()
}

pub fn normalize_project_path_for_dispatch(value: &str) -> String {
    trim_trailing_path_separators(value.trim())
}

pub fn normalize_project_path_for_comparison(value: &str) -> String {
    let n = normalize_project_path_for_dispatch(value);
    if is_windows_drive_path(&n) || is_unc_path(&n) {
        return n.replace('/', "\\").to_lowercase();
    }
    n
}

const LATIN_FOLDS: &[(char, &str)] = &[
    ('Ŀ', "L"), ('ŀ', "l"), ('ŉ', "n"), ('Đ', "D"), ('đ', "d"), ('Ð', "D"), ('ð', "d"), ('ß', "ss"),
    ('ẞ', "SS"), ('Ł', "L"), ('ł', "l"), ('Ø', "O"), ('ø', "o"), ('Æ', "AE"), ('æ', "ae"), ('Œ', "OE"),
    ('œ', "oe"), ('Þ', "TH"), ('þ', "th"), ('Ħ', "H"), ('ħ', "h"), ('ı', "i"), ('ĸ', "q"), ('Ŋ', "N"),
    ('ŋ', "n"), ('Ŧ', "T"), ('ŧ', "t"),
];

const ACCENTED: &[(char, &str)] = &[
    ('A', "ÀÁÂÃÄÅĀĂĄǍǞǠǺȀȂȦẠẢẤẦẨẪẬẮẰẲẴẶ"), ('a', "àáâãäåāăąǎǟǡǻȁȃȧạảấầẩẫậắằẳẵặ"),
    ('C', "ÇĆĈĊČ"), ('c', "çćĉċč"), ('D', "Ď"), ('d', "ď"),
    ('E', "ÈÉÊËĒĔĖĘĚȄȆȨẸẺẼẾỀỂỄỆ"), ('e', "èéêëēĕėęěȅȇȩẹẻẽếềểễệ"),
    ('G', "ĜĞĠĢǦǴ"), ('g', "ĝğġģǧǵ"), ('H', "ĤȞ"), ('h', "ĥȟ"),
    ('I', "ÌÍÎÏĨĪĬĮİǏȈȊỈỊ"), ('i', "ìíîïĩīĭįǐȉȋỉị"), ('J', "Ĵ"), ('j', "ĵ"), ('K', "ĶǨ"), ('k', "ķǩ"),
    ('L', "ĹĻĽ"), ('l', "ĺļľ"), ('N', "ÑŃŅŇǸ"), ('n', "ñńņňǹ"),
    ('O', "ÒÓÔÕÖŌŎŐƠǑǪȌȎȮȰỌỎỐỒỔỖỘỚỜỞỠỢ"), ('o', "òóôõöōŏőơǒǫȍȏȯȱọỏốồổỗộớờởỡợ"),
    ('R', "ŔŖŘȐȒ"), ('r', "ŕŗřȑȓ"), ('S', "ŚŜŞŠȘ"), ('s', "śŝşšș"), ('T', "ŢŤȚ"), ('t', "ţťț"),
    ('U', "ÙÚÛÜŨŪŬŮŰŲƯǓǕǗǙǛȔȖỤỦỨỪỬỮỰ"), ('u', "ùúûüũūŭůűųưǔǖǘǚǜȕȗụủứừửữự"),
    ('W', "Ŵ"), ('w', "ŵ"), ('Y', "ÝŶŸȲỲỴỶỸ"), ('y', "ýÿŷȳỳỵỷỹ"), ('Z', "ŹŻŽ"), ('z', "źżž"),
];

/// Letras latinas acentuadas viram ASCII ("tìm" -> "tim"); outros alfabetos passam.
pub fn fold_latin_diacritics(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if let Some((_, to)) = LATIN_FOLDS.iter().find(|(f, _)| *f == c) {
            out.push_str(to);
        } else if let Some((base, _)) = ACCENTED.iter().find(|(_, set)| set.contains(c)) {
            out.push(*base);
        } else if !('\u{0300}'..='\u{036f}').contains(&c) {
            out.push(c);
        }
    }
    out
}

pub fn new_project_folder_name(name: &str) -> String {
    let lowered = fold_latin_diacritics(name).to_lowercase();
    let mut slug = String::new();
    let mut in_run = false;
    for c in lowered.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
            in_run = false;
        } else if !in_run {
            slug.push('-');
            in_run = true;
        }
    }
    let slug: String = slug.trim_start_matches('-').chars().take(64).collect();
    let slug = slug.trim_end_matches('-').to_string();
    if slug.is_empty() {
        return "project".to_string();
    }
    let reserved = ["con", "prn", "aux", "nul"].contains(&slug.as_str())
        || ["com", "lpt"].iter().any(|p| {
            slug.strip_prefix(p).is_some_and(|d| d.len() == 1 && matches!(d.as_bytes()[0], b'1'..=b'9'))
        });
    if reserved { format!("{slug}-project") } else { slug }
}

/// Parsers de URL escrevem `C:/foo` como `/C:/foo` em URL de arquivo.
pub fn strip_slash_prefixed_windows_drive(path: &str) -> &str {
    let b: Vec<char> = path.chars().take(4).collect();
    if b.len() == 4 && b[0] == '/' && b[1].is_ascii_alphabetic() && b[2] == ':' && is_sep(b[3]) {
        &path[1..]
    } else {
        path
    }
}

pub fn file_basename(path: &str) -> String {
    let trimmed = path.trim_end_matches(is_sep);
    if trimmed.is_empty() {
        return path.to_string();
    }
    match trimmed.rfind(is_sep) {
        Some(i) => trimmed[i + 1..].to_string(),
        None => trimmed.to_string(),
    }
}

pub fn workspace_relative_file_path(path: &str, workspace_root: Option<&str>) -> Option<String> {
    let root = workspace_root.filter(|r| !r.is_empty())?;
    let case_insensitive = is_windows_absolute_path(strip_slash_prefixed_windows_drive(root))
        || (is_network_path(root) && is_unc_path(path));
    let normalized_path = if case_insensitive {
        strip_slash_prefixed_windows_drive(&path.replace('\\', "/")).to_string()
    } else {
        path.to_string()
    };
    let normalized_root = if case_insensitive {
        strip_slash_prefixed_windows_drive(&root.replace('\\', "/")).to_string()
    } else {
        root.to_string()
    };
    let normalized_root = normalized_root.trim_end_matches('/').to_string();
    let (path_cmp, root_cmp) = if case_insensitive {
        (normalized_path.to_lowercase(), normalized_root.to_lowercase())
    } else {
        (normalized_path.clone(), normalized_root.clone())
    };
    if path_cmp.trim_end_matches('/') == root_cmp {
        return Some(".".to_string());
    }
    if !path_cmp.starts_with(&format!("{root_cmp}/")) {
        return None;
    }
    let relative = normalized_path.get(normalized_root.len() + 1..)?;
    let mut depth: i64 = 0;
    for segment in relative.split('/') {
        if segment == ".." {
            depth -= 1;
        } else if !segment.is_empty() && segment != "." {
            depth += 1;
        }
        if depth < 0 {
            return None;
        }
    }
    Some(relative.to_string())
}

pub fn is_absolute_path(value: &str) -> bool {
    value.starts_with('/') || is_windows_absolute_path(value)
}

/// `~/` e `~\` são expandidos pelo destino.
pub fn is_host_path(value: &str) -> bool {
    is_absolute_path(value) || value.starts_with("~/") || value.starts_with("~\\")
}

fn is_pasted_folder_path(value: &str) -> bool {
    is_absolute_path(value) || value.starts_with("~/")
}

/// Aspas no fim do texto (`'..'` do Finder, `".."` do Explorer): índice de início e conteúdo.
fn quoted_path_at_end(chars: &[char]) -> Option<(usize, String)> {
    let mut end = chars.len();
    while end > 0 && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    if end < 3 {
        return None;
    }
    let close = chars[end - 1];
    for i in 0..end - 2 {
        if chars[i] != close || !(close == '\'' || close == '"') {
            continue;
        }
        let body = &chars[i + 1..end - 1];
        if close == '"' {
            if !body.contains(&'"') {
                return Some((i, body.iter().collect()));
            }
            continue;
        }
        let mut j = 0;
        let mut valid = true;
        while j < body.len() {
            if body[j] != '\'' {
                j += 1;
            } else if body[j..].starts_with(&['\'', '\\', '\'', '\'']) {
                j += 4;
            } else {
                valid = false;
                break;
            }
        }
        if valid {
            let text: String = body.iter().collect();
            return Some((i, text.replace("'\\''", "'")));
        }
    }
    None
}

fn unescape_shell(path: &str) -> String {
    const ESCAPABLE: &str = "'\"\\()[]{}<>|&;$`!*?#~^=";
    let chars: Vec<char> = path.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && chars.get(i + 1).is_some_and(|c| c.is_whitespace() || ESCAPABLE.contains(*c)) {
            out.push(chars[i + 1]);
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// O que a caixa de pasta guarda depois de uma mudança; caminho completo colado a substitui.
pub fn resolve_pasted_path(previous: &str, next: &str) -> String {
    let (plen, nlen) = (previous.chars().count(), next.chars().count());
    let is_typing = if next.starts_with(previous) { nlen == plen + 1 } else { previous.starts_with(next) };
    if is_typing {
        return next.to_string();
    }
    let next_chars: Vec<char> = next.chars().collect();
    if let Some((index, quoted)) = quoted_path_at_end(&next_chars) {
        let before: String = next_chars[..index].iter().collect();
        if previous.starts_with(before.trim_end()) && is_pasted_folder_path(&quoted) {
            return quoted;
        }
    }
    let after_folder = previous.ends_with(is_sep) && next.starts_with(previous);
    let path = if after_folder { &next[previous.len()..] } else { next };
    if !is_pasted_folder_path(path) {
        return next.to_string();
    }
    if is_windows_absolute_path(path) { path.to_string() } else { unescape_shell(path) }
}

pub fn resolve_workspace_file_path(path: &str, workspace_root: &str) -> String {
    if is_absolute_path(path) || path.starts_with("~/") || path.starts_with("~\\") {
        return path.to_string();
    }
    let base = workspace_root.trim_end_matches(is_sep);
    if is_windows_absolute_path(workspace_root) {
        format!("{base}\\{}", path.replace('/', "\\"))
    } else {
        format!("{base}/{path}")
    }
}
