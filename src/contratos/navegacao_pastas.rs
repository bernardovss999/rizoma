//! Navegação de pastas do seletor de projeto (T3 `packages/client-runtime/src/state/filesystem.ts` e os
//! ajudantes de caminho de `state/projects.ts`).
//!
//! Digitar `~/`, `./`, `/` ou `C:\` vira navegação: a pasta mostrada, o filtro pela última parte, a
//! pasta-mãe e o Tab como no shell (uma entrada entra nela; várias completam o prefixo comum). O
//! filtro ordena por igual > começo > fronteira > contém > subsequência e só mostra pastas com ponto
//! quando a busca começa com ponto. Nomes decompostos (NFD, como o Finder grava) casam a busca composta.

use crate::contratos::caminhos::{is_unc_path, is_windows_absolute_path, is_windows_drive_path, };

const COMPOSICAO: &[(char, char, char)] = &[
    // (base, marca, composto) — os acentos latinos mais comuns.
    ('a', '\u{300}', 'à'), ('a', '\u{301}', 'á'), ('a', '\u{302}', 'â'), ('a', '\u{303}', 'ã'), ('a', '\u{308}', 'ä'), ('a', '\u{30A}', 'å'),
    ('A', '\u{300}', 'À'), ('A', '\u{301}', 'Á'), ('A', '\u{302}', 'Â'), ('A', '\u{303}', 'Ã'), ('A', '\u{308}', 'Ä'), ('A', '\u{30A}', 'Å'),
    ('e', '\u{300}', 'è'), ('e', '\u{301}', 'é'), ('e', '\u{302}', 'ê'), ('e', '\u{308}', 'ë'),
    ('E', '\u{300}', 'È'), ('E', '\u{301}', 'É'), ('E', '\u{302}', 'Ê'), ('E', '\u{308}', 'Ë'),
    ('i', '\u{300}', 'ì'), ('i', '\u{301}', 'í'), ('i', '\u{302}', 'î'), ('i', '\u{308}', 'ï'),
    ('I', '\u{300}', 'Ì'), ('I', '\u{301}', 'Í'), ('I', '\u{302}', 'Î'), ('I', '\u{308}', 'Ï'), ('I', '\u{307}', 'İ'),
    ('o', '\u{300}', 'ò'), ('o', '\u{301}', 'ó'), ('o', '\u{302}', 'ô'), ('o', '\u{303}', 'õ'), ('o', '\u{308}', 'ö'),
    ('O', '\u{300}', 'Ò'), ('O', '\u{301}', 'Ó'), ('O', '\u{302}', 'Ô'), ('O', '\u{303}', 'Õ'), ('O', '\u{308}', 'Ö'),
    ('u', '\u{300}', 'ù'), ('u', '\u{301}', 'ú'), ('u', '\u{302}', 'û'), ('u', '\u{308}', 'ü'),
    ('U', '\u{300}', 'Ù'), ('U', '\u{301}', 'Ú'), ('U', '\u{302}', 'Û'), ('U', '\u{308}', 'Ü'),
    ('c', '\u{327}', 'ç'), ('C', '\u{327}', 'Ç'), ('n', '\u{303}', 'ñ'), ('N', '\u{303}', 'Ñ'), ('y', '\u{301}', 'ý'), ('y', '\u{308}', 'ÿ'), ('Y', '\u{301}', 'Ý'),
];

/// NFC dos acentos latinos comuns (letra + marca → letra acentuada) e do sinal de angstrom.
pub fn nfc(s: &str) -> String {
    let mut out: Vec<char> = Vec::with_capacity(s.len());
    for c in s.chars() {
        let c = if c == '\u{212B}' { 'Å' } else { c };
        if let Some(&base) = out.last() {
            // Hangul decomposto (como o macOS grava nomes coreanos): inicial + vogal (+ final) → sílaba (T3 #39610).
            let (b, m) = (base as u32, c as u32);
            if (0x1100..=0x1112).contains(&b) && (0x1161..=0x1175).contains(&m) {
                *out.last_mut().unwrap() = char::from_u32(0xAC00 + ((b - 0x1100) * 21 + (m - 0x1161)) * 28).unwrap_or(c);
                continue;
            }
            if (0xAC00..=0xD7A3).contains(&b) && (b - 0xAC00) % 28 == 0 && (0x11A8..=0x11C2).contains(&m) {
                *out.last_mut().unwrap() = char::from_u32(b + (m - 0x11A7)).unwrap_or(c);
                continue;
            }
            if let Some(&(_, _, composto)) = COMPOSICAO.iter().find(|(b, m, _)| *b == base && *m == c) {
                *out.last_mut().unwrap() = composto;
                continue;
            }
        }
        out.push(c);
    }
    out.into_iter().collect()
}

