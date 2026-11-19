//! D5 (parcial): fórmulas matemáticas das respostas (T3 appearance). Converte LaTeX simples em texto Unicode que a
//! interface já sabe desenhar: letras gregas, operadores, expoentes e índices, `\frac{a}{b}` e `\sqrt{x}`.
//! Ainda não está ligado ao `markdown.rs` (o trecho de `$...$` é do Opus); a função pronta é `to_unicode`.

fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α", "beta" => "β", "gamma" => "γ", "delta" => "δ", "epsilon" => "ε", "theta" => "θ",
        "lambda" => "λ", "mu" => "μ", "pi" => "π", "sigma" => "σ", "phi" => "φ", "omega" => "ω",
        "Delta" => "Δ", "Sigma" => "Σ", "Omega" => "Ω", "Pi" => "Π",
        "times" => "×", "cdot" => "·", "pm" => "±", "leq" => "≤", "geq" => "≥", "neq" => "≠", "approx" => "≈",
        "infty" => "∞", "sum" => "∑", "int" => "∫", "partial" => "∂", "to" => "→", "rightarrow" => "→",
        "in" => "∈", "forall" => "∀", "exists" => "∃", "sqrt" => "√",
        _ => return None,
    })
}

fn sup(c: char) -> Option<char> {
    "0123456789+-n".chars().position(|x| x == c).map(|i| "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻ⁿ".chars().nth(i).unwrap_or(c))
}

fn sub(c: char) -> Option<char> {
    "0123456789+-".chars().position(|x| x == c).map(|i| "₀₁₂₃₄₅₆₇₈₉₊₋".chars().nth(i).unwrap_or(c))
}

/// Lê um argumento: `{...}` (com chaves aninhadas) ou um caractere. Devolve (texto, resto).
fn arg(s: &str) -> (String, &str) {
    let s = s.trim_start();
    if let Some(rest) = s.strip_prefix('{') {
        let mut depth = 1;
        for (i, c) in rest.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return (rest[..i].to_owned(), &rest[i + 1..]);
                    }
                }
                _ => {}
            }
        }
        return (rest.to_owned(), "");
    }
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => (c.to_string(), chars.as_str()),
        None => (String::new(), ""),
    }
}

/// Expoente ou índice: usa os caracteres pequenos se todos existirem; senão `^(…)` / `_(…)`.
fn script(text: &str, up: bool) -> String {
    let text = to_unicode(text);
    let mapped: Option<String> = text.chars().map(|c| if up { sup(c) } else { sub(c) }).collect();
    mapped.unwrap_or_else(|| format!("{}({text})", if up { '^' } else { '_' }))
}

pub fn to_unicode(latex: &str) -> String {
    let mut out = String::new();
    let mut rest = latex;
    while let Some(c) = rest.chars().next() {
        let tail = &rest[c.len_utf8()..];
        match c {
            '\\' => {
                let name: String = tail.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
                let after = &tail[name.len()..];
                match name.as_str() {
                    "frac" => {
                        let (a, r) = arg(after);
                        let (b, r) = arg(r);
                        let (a, b) = (to_unicode(&a), to_unicode(&b));
                        let wrap = |t: String| if t.chars().count() > 1 && !t.chars().all(|c| c.is_alphanumeric()) { format!("({t})") } else { t };
                        out.push_str(&format!("{}/{}", wrap(a), wrap(b)));
                        rest = r;
                    }
                    "sqrt" => {
                        let (a, r) = arg(after);
                        let a = to_unicode(&a);
                        out.push_str(&if a.chars().count() > 1 { format!("√({a})") } else { format!("√{a}") });
                        rest = r;
                    }
                    "" => {
                        // `\`, `\,` e afins: espaço.
                        out.push(' ');
                        rest = &tail[tail.chars().next().map_or(0, char::len_utf8)..];
                    }
                    other => {
                        match symbol(other) {
                            Some(s) => out.push_str(s),
                            None => out.push_str(&format!("\\{other}")),
                        }
                        rest = after;
                    }
                }
            }
            '^' => {
                let (a, r) = arg(tail);
                out.push_str(&script(&a, true));
                rest = r;
            }
            '_' => {
                let (a, r) = arg(tail);
                out.push_str(&script(&a, false));
                rest = r;
            }
            '{' | '}' => rest = tail,
            c => {
                out.push(c);
                rest = tail;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gregas_operadores_expoentes_e_indices() {
        assert_eq!(to_unicode(r"E = mc^2"), "E = mc²");
        assert_eq!(to_unicode(r"\alpha + \beta \leq \pi"), "α + β ≤ π");
        assert_eq!(to_unicode(r"x_1 + x_{12}"), "x₁ + x₁₂");
        assert_eq!(to_unicode(r"a^{n+1}"), "aⁿ⁺¹");
        assert_eq!(to_unicode(r"x^{y}"), "x^(y)", "sem expoente pequeno vira ^(…)");
    }

    #[test]
    fn fracao_e_raiz() {
        assert_eq!(to_unicode(r"\frac{a}{b}"), "a/b");
        assert_eq!(to_unicode(r"\frac{a+b}{2}"), "(a+b)/2");
        assert_eq!(to_unicode(r"\sqrt{x}"), "√x");
        assert_eq!(to_unicode(r"\sqrt{a+b}"), "√(a+b)");
        assert_eq!(to_unicode(r"\frac{1}{\sqrt{2}}"), "1/(√2)");
    }

    #[test]
    fn comando_desconhecido_e_texto_cortado_nao_quebram() {
        assert_eq!(to_unicode(r"\foo x"), r"\foo x");
        assert_eq!(to_unicode(r"\frac{a"), "a/");
        assert_eq!(to_unicode("x^"), "x");
        assert_eq!(to_unicode(r"\"), " ");
        assert_eq!(to_unicode(""), "");
    }
}
