//! Converte a notação matemática inline e em bloco para os glifos Unicode desenhados pelo egui.

fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α", "beta" => "β", "gamma" => "γ", "delta" => "δ", "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ", "eta" => "η", "theta" | "vartheta" => "θ", "iota" => "ι", "kappa" => "κ",
        "lambda" => "λ", "mu" => "μ", "nu" => "ν", "xi" => "ξ", "pi" => "π", "rho" => "ρ",
        "sigma" => "σ", "tau" => "τ", "phi" | "varphi" => "φ", "chi" => "χ", "psi" => "ψ", "omega" => "ω",
        "Gamma" => "Γ", "Delta" => "Δ", "Theta" => "Θ", "Lambda" => "Λ", "Xi" => "Ξ", "Pi" => "Π",
        "Sigma" => "Σ", "Upsilon" => "Υ", "Phi" => "Φ", "Psi" => "Ψ", "Omega" => "Ω",
        "times" => "×", "cdot" => "·", "pm" => "±", "mp" => "∓", "div" => "÷", "leq" | "le" => "≤",
        "geq" | "ge" => "≥", "neq" | "ne" => "≠", "approx" => "≈", "equiv" => "≡", "propto" => "∝",
        "infty" => "∞", "sum" => "∑", "prod" => "∏", "int" => "∫", "iint" => "∬", "partial" => "∂",
        "to" | "rightarrow" | "longrightarrow" => "→", "leftarrow" | "longleftarrow" => "←", "Rightarrow" => "⇒",
        "in" => "∈", "notin" => "∉", "subset" => "⊂", "subseteq" => "⊆", "cup" => "∪", "cap" => "∩",
        "forall" => "∀", "exists" => "∃", "neg" => "¬", "land" => "∧", "lor" => "∨", "sqrt" => "√",
        _ => return None,
    })
}

fn sup(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴', '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', '9' => '⁹',
        '+' => '⁺', '-' => '⁻', '=' => '⁼', '(' => '⁽', ')' => '⁾', 'n' => 'ⁿ', 'i' => 'ⁱ',
        'a' => 'ᵃ', 'b' => 'ᵇ', 'c' => 'ᶜ', 'd' => 'ᵈ', 'e' => 'ᵉ', 'f' => 'ᶠ', 'g' => 'ᵍ', 'h' => 'ʰ',
        'j' => 'ʲ', 'k' => 'ᵏ', 'l' => 'ˡ', 'm' => 'ᵐ', 'o' => 'ᵒ', 'p' => 'ᵖ', 'r' => 'ʳ', 's' => 'ˢ',
        't' => 'ᵗ', 'u' => 'ᵘ', 'v' => 'ᵛ', 'w' => 'ʷ', 'x' => 'ˣ', 'y' => 'ʸ', 'z' => 'ᶻ',
        _ => return None,
    })
}

fn sub(c: char) -> Option<char> {
    Some(match c {
        '0' => '₀', '1' => '₁', '2' => '₂', '3' => '₃', '4' => '₄', '5' => '₅', '6' => '₆', '7' => '₇', '8' => '₈', '9' => '₉',
        '+' => '₊', '-' => '₋', '=' => '₌', '(' => '₍', ')' => '₎',
        'a' => 'ₐ', 'e' => 'ₑ', 'h' => 'ₕ', 'i' => 'ᵢ', 'j' => 'ⱼ', 'k' => 'ₖ', 'l' => 'ₗ', 'm' => 'ₘ',
        'n' => 'ₙ', 'o' => 'ₒ', 'p' => 'ₚ', 'r' => 'ᵣ', 's' => 'ₛ', 't' => 'ₜ', 'u' => 'ᵤ', 'v' => 'ᵥ', 'x' => 'ₓ',
        _ => return None,
    })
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
                    "frac" | "dfrac" | "tfrac" => {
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
                    "text" | "textrm" | "mathrm" | "mathbf" | "mathit" | "operatorname" | "boxed" => {
                        let (a, r) = arg(after);
                        out.push_str(&to_unicode(&a));
                        rest = r;
                    }
                    "left" | "right" | "displaystyle" | "textstyle" | "scriptstyle" => rest = after,
                    "quad" => { out.push(' '); rest = after; }
                    "qquad" => { out.push_str("  "); rest = after; }
                    "" => {
                        let Some(c) = tail.chars().next() else { out.push(' '); rest = ""; continue };
                        if matches!(c, '%' | '$' | '&' | '#' | '_' | '{' | '}') {
                            out.push(c);
                        } else if matches!(c, ',' | ';' | ':' | ' ') {
                            out.push(' ');
                        } else if c != '!' {
                            out.push(c);
                        }
                        rest = &tail[c.len_utf8()..];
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
        assert_eq!(to_unicode(r"x^{y}"), "xʸ", "letras com glifo Unicode também viram sobrescrito");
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

    #[test]
    fn texto_escape_operadores_e_scripts_latin() {
        assert_eq!(to_unicode(r"\text{3.18\% yield}"), "3.18% yield");
        assert_eq!(to_unicode(r"\$5 + \%"), "$5 + %");
        assert_eq!(to_unicode(r"\prod_{i=1}^n x_i"), "∏ᵢ₌₁ⁿ xᵢ");
        assert_eq!(to_unicode(r"\longrightarrow \notin \subseteq"), "→ ∉ ⊆");
        assert_eq!(to_unicode(r"x^{Ω}"), "x^(Ω)");
    }
}
