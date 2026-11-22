//! Direção do texto, como `packages/shared/src/textDirection.ts` do T3.
//! Uma frase segue a língua da maioria das palavras; o parágrafo segue a maioria das frases.
//! Código cercado, código em linha e URLs não votam.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lado {
    Ltr,
    Rtl,
}

fn letra_rtl(c: char) -> bool {
    matches!(
        c,
        '\u{0580}'..='\u{08FF}'
            | '\u{FB1D}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFF}'
            | '\u{10800}'..='\u{10FFF}'
            | '\u{1E800}'..='\u{1EFFF}'
    )
}

fn direcao_da_palavra(palavra: &str) -> Option<Lado> {
    let letra = palavra.chars().find(|c| c.is_alphabetic())?;
    Some(if letra_rtl(letra) { Lado::Rtl } else { Lado::Ltr })
}

fn maioria(itens: impl Iterator<Item = Option<Lado>>, empate: Option<Lado>) -> Option<Lado> {
    let mut rtl = 0;
    let mut ltr = 0;
    let mut primeiro = None;
    for lado in itens.flatten() {
        if primeiro.is_none() {
            primeiro = Some(lado);
        }
        match lado {
            Lado::Rtl => rtl += 1,
            Lado::Ltr => ltr += 1,
        }
    }
    if rtl == ltr {
        empate.or(primeiro)
    } else if rtl > ltr {
        Some(Lado::Rtl)
    } else {
        Some(Lado::Ltr)
    }
}

fn abreviacao(antes: &str) -> bool {
    let t = antes.to_ascii_lowercase();
    t.ends_with("e.g.") || t.ends_with("i.e.")
}

/// Corta em frases. O ponto de `e.g.` e `i.e.` não corta.
fn frases(texto: &str) -> Vec<String> {
    let chars: Vec<char> = texto.chars().collect();
    let mut saida = Vec::new();
    let mut inicio = 0;
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\n' {
            let frase: String = chars[inicio..i].iter().collect();
            if !frase.trim().is_empty() {
                saida.push(frase);
            }
            while i < chars.len() && chars[i] == '\n' {
                i += 1;
            }
            inicio = i;
            continue;
        }
        if matches!(chars[i], '.' | '!' | '?' | '؟') {
            let mut j = i + 1;
            if j < chars.len() && chars[j].is_whitespace() && chars[j] != '\n' {
                let ate: String = chars[..=i].iter().collect();
                if !abreviacao(&ate) {
                    saida.push(chars[inicio..=i].iter().collect());
                    while j < chars.len() && chars[j].is_whitespace() && chars[j] != '\n' {
                        j += 1;
                    }
                    inicio = j;
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }
    if inicio < chars.len() {
        let frase: String = chars[inicio..].iter().collect();
        if !frase.trim().is_empty() {
            saida.push(frase);
        }
    }
    saida
}

/// `None` quando não há letra: o entorno decide.
pub fn do_texto(texto: &str) -> Option<Lado> {
    if !texto.chars().any(letra_rtl) {
        return texto.chars().any(|c| c.is_alphabetic()).then_some(Lado::Ltr);
    }
    let empate = maioria(texto.split_whitespace().map(direcao_da_palavra), None);
    maioria(frases(texto).iter().map(|f| maioria(f.split_whitespace().map(direcao_da_palavra), None)), empate)
}

/// Tira cerca, código em linha e URL antes de medir a prosa.
pub fn da_prosa_markdown(markdown: &str) -> Option<Lado> {
    do_texto(&sem_codigo_nem_url(markdown))
}

fn sem_codigo_nem_url(markdown: &str) -> String {
    let chars: Vec<char> = markdown.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`' || chars[i] == '~' {
            let ch = chars[i];
            let n = chars[i..].iter().take_while(|c| **c == ch).count();
            if n >= 3 || ch == '`' {
                if let Some(rel) = achar_fecha(&chars, i + n, ch, n) {
                    out.push(' ');
                    i = rel;
                    continue;
                }
                if n >= 3 {
                    out.push(' ');
                    break;
                }
            }
        }
        if chars[i..].starts_with(&['h', 't', 't', 'p']) {
            let resto: String = chars[i..].iter().collect();
            if let Some(url) = resto.strip_prefix("https://").or_else(|| resto.strip_prefix("http://")) {
                let n = url.find(char::is_whitespace).unwrap_or(url.len());
                out.push(' ');
                i += if resto.starts_with("https://") { 8 } else { 7 } + n;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn achar_fecha(chars: &[char], mut j: usize, ch: char, n: usize) -> Option<usize> {
    while j < chars.len() {
        if chars[j] == ch {
            let m = chars[j..].iter().take_while(|c| **c == ch).count();
            if m == n {
                return Some(j + m);
            }
            j += m;
        } else {
            j += 1;
        }
    }
    None
}

/// Direção dos trechos de um parágrafo, sem o código em linha.
pub fn dos_trechos(inlines: &[crate::t3::markdown::Inline]) -> Option<Lado> {
    use crate::t3::markdown::Inline;
    fn prosa(inlines: &[Inline], out: &mut String) {
        for inline in inlines {
            match inline {
                Inline::Text(t) | Inline::Link { text: t, .. } => out.push_str(t),
                Inline::Bold(c) | Inline::Italic(c) | Inline::Strike(c) => prosa(c, out),
                Inline::Code(_) | Inline::Math { .. } => out.push(' '),
                Inline::LineBreak => out.push('\n'),
            }
        }
    }
    let mut texto = String::new();
    prosa(inlines, &mut texto);
    do_texto(&texto)
}
