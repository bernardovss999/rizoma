//! Caminhos do Windows no markdown (`packages/shared/src/markdownWindowsPaths.ts`).
//!
//! O CommonMark lê o `\.` de `C:\me\.t3\shot.png` como escape. No T3, toda barra de um caminho do Windows é
//! separador: destinos de link, imagem e definição que são caminhos do Windows ficam como escritos (as
//! referências `&...;` são decodificadas uma vez só), e escapes dentro de um caminho de unidade na prosa também.
//! Um caminho na prosa termina no espaço: depois dele, `C:\x and \*isto\*` volta a ler `*isto*`.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::caminhos::is_windows_absolute_path;

/// Espaço como o `\s` do JavaScript (inclui U+FEFF, que o `char::is_whitespace` do Rust não inclui).
fn espaco_js(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn palavra(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `UNFINISHED_DRIVE_PATH` (`/(?:^|\W)[A-Za-z]:(?:[\\/]\S*)?$/`): um caminho de unidade que ainda não chegou ao
/// espaço, como `C:`, `C:\Users\eu` ou `C:/obra`.
pub fn unfinished_drive_path(texto: &str) -> bool {
    let cs: Vec<char> = texto.chars().collect();
    (0..cs.len().saturating_sub(1)).any(|i| {
        cs[i].is_ascii_alphabetic()
            && cs[i + 1] == ':'
            && (i == 0 || !palavra(cs[i - 1]))
            && match cs.get(i + 2) {
                None => true,
                Some('\\' | '/') => !cs[i + 2..].iter().any(|&c| espaco_js(c)),
                Some(_) => false,
            }
    })
}

/// Decodifica uma referência `&nome;`/`&#n;`/`&#xh;` no começo de `resto` (sem o `&`).
fn referencia(resto: &str) -> Option<(char, usize)> {
    let n = resto.find(';').filter(|&n| n > 0 && n <= 10)?;
    let nome = &resto[..n];
    let c = match nome {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some('\u{a0}'),
        _ => nome
            .strip_prefix("#x")
            .or_else(|| nome.strip_prefix("#X"))
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .or_else(|| nome.strip_prefix('#').and_then(|d| d.parse().ok()))
            .and_then(char::from_u32),
    }?;
    Some((c, n + 1))
}

/// Resolve escapes e referências de um trecho de prosa como o CommonMark. Com `manter_caminhos`, o escape cujo
/// texto anterior na mesma palavra é um caminho de unidade inacabado fica com a barra (`remarkKeepWindowsPaths`
/// e `remarkKeepWindowsProsePaths` fazem isso na prosa).
pub fn resolve_prose_escapes(texto: &str, manter_caminhos: bool) -> String {
    let mut out = String::with_capacity(texto.len());
    let mut inicio_palavra = 0usize;
    let mut it = texto.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        match c {
            '\\' => match it.peek() {
                Some(&(_, p)) if p.is_ascii_punctuation() => {
                    it.next();
                    if manter_caminhos && unfinished_drive_path(&out[inicio_palavra..]) {
                        out.push('\\');
                    }
                    out.push(p);
                }
                _ => out.push('\\'),
            },
            '&' => match referencia(&texto[i + 1..]) {
                Some((r, n)) => {
                    out.push(r);
                    for _ in 0..n {
                        it.next();
                    }
                    if espaco_js(r) {
                        inicio_palavra = out.len();
                    }
                }
                None => out.push('&'),
            },
            _ => {
                out.push(c);
                if espaco_js(c) {
                    inicio_palavra = out.len();
                }
            }
        }
    }
    out
}

/// Destino de link, imagem ou definição (`<...>` já sem os sinais). Caminho do Windows: barras ficam, referências
/// decodificadas uma vez. Outro destino: escapes e referências como o CommonMark.
pub fn link_destination(escrito: &str) -> String {
    if is_windows_absolute_path(escrito) {
        let mut out = String::new();
        let mut i = 0;
        while i < escrito.len() {
            let c = escrito[i..].chars().next().unwrap_or('\0');
            if c == '&' {
                if let Some((r, n)) = referencia(&escrito[i + 1..]) {
                    out.push(r);
                    i += 1 + n;
                    continue;
                }
            }
            out.push(c);
            i += c.len_utf8();
        }
        return out;
    }
    resolve_prose_escapes(escrito, false)
}
