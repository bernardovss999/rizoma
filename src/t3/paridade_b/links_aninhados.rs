//! Links cujo rótulo tem colchetes. Origem: packages/shared/src/markdownLinks.ts (T3 #40781): o rótulo pode ter
//! colchetes balanceados ou escapados (`[the [docs] guide](a.md)`, `[e\]](z)`), mas um link não contém outro link.

/// O rótulo (sem os colchetes de fora) tem um link `[..](..)` dentro? Imagens (`![..](..)`) podem ficar dentro de link.
pub fn tem_link_dentro(rotulo: &[char]) -> bool {
    let mut j = 0;
    while j < rotulo.len() {
        match rotulo[j] {
            '\\' => j += 1,
            '`' => {
                // Código inline não forma link: pula até a crase que fecha, se houver.
                if let Some(k) = rotulo[j + 1..].iter().position(|&x| x == '`') {
                    j += k + 1;
                }
            }
            '[' if j == 0 || rotulo[j - 1] != '!' => {
                if let Some(fecha) = fecha_colchete(rotulo, j + 1)
                    && rotulo.get(fecha + 1) == Some(&'(')
                    && rotulo[fecha + 2..].contains(&')')
                {
                    return true;
                }
            }
            _ => {}
        }
        j += 1;
    }
    false
}

fn fecha_colchete(c: &[char], de: usize) -> Option<usize> {
    let mut nivel = 0usize;
    let mut j = de;
    while j < c.len() {
        match c[j] {
            '\\' => j += 1,
            '[' => nivel += 1,
            ']' if nivel == 0 => return Some(j),
            ']' => nivel -= 1,
            _ => {}
        }
        j += 1;
    }
    None
}

/// O destino `(url "título")` é válido? O título, se houver, fecha com a mesma aspa que abre (`"…"`, `'…'` ou `(…)`),
/// e a aspa de dentro só entra escapada (T3 #40464: `[a](a.ts "mixed')` não é link; `"it's"` é).
pub fn destino_valido(destino: &str) -> bool {
    let d = destino.trim();
    // `<destino com espaço>` vai até o `>`; o título, se houver, vem depois.
    let corte = if d.starts_with('<') { d.find('>').map(|i| i + 1) } else { d.find(char::is_whitespace) };
    let resto = match corte {
        Some(i) => d[i..].trim(),
        None => return true,
    };
    if resto.is_empty() {
        return true;
    }
    let chars: Vec<char> = resto.chars().collect();
    let (abre, fecha) = match chars[0] {
        '"' => ('"', '"'),
        '\'' => ('\'', '\''),
        '(' => ('(', ')'),
        _ => return false,
    };
    if chars.len() < 2 || *chars.last().unwrap() != fecha {
        return false;
    }
    let mut j = 1;
    while j < chars.len() - 1 {
        match chars[j] {
            '\\' => j += 1,
            c if c == fecha || (abre == '(' && c == '(') => return false,
            _ => {}
        }
        j += 1;
    }
    true
}
