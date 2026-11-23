//! Duplo e triplo clique na camada de seleção da resposta. Origem: apps/web/src/lib/selectionActions.ts
//! (`immediateMultiClick`, T3 #33221): o duplo clique seleciona a palavra e o triplo a linha, e a barra Citar aparece
//! na hora, como depois de arrastar, sem esperar o intervalo de clique múltiplo.

fn e_da_palavra(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '\''
}

/// Palavra sob o índice (em caracteres): `(início, fim)`; num espaço ou pontuação, o próprio caractere.
pub fn palavra_em(texto: &str, indice: usize) -> (usize, usize) {
    let chars: Vec<char> = texto.chars().collect();
    if chars.is_empty() {
        return (0, 0);
    }
    // O cursor no fim de uma palavra (depois da última letra) ainda conta como a palavra.
    let mut i = indice.min(chars.len() - 1);
    if !e_da_palavra(chars[i]) && i > 0 && e_da_palavra(chars[i - 1]) {
        i -= 1;
    }
    if !e_da_palavra(chars[i]) {
        return (i, i + 1);
    }
    let mut ini = i;
    while ini > 0 && e_da_palavra(chars[ini - 1]) {
        ini -= 1;
    }
    let mut fim = i + 1;
    while fim < chars.len() && e_da_palavra(chars[fim]) {
        fim += 1;
    }
    (ini, fim)
}

/// Linha (até as quebras `\n`) sob o índice, sem a quebra.
pub fn linha_em(texto: &str, indice: usize) -> (usize, usize) {
    let chars: Vec<char> = texto.chars().collect();
    let i = indice.min(chars.len());
    let mut ini = i;
    while ini > 0 && chars[ini - 1] != '\n' {
        ini -= 1;
    }
    let mut fim = i;
    while fim < chars.len() && chars[fim] != '\n' {
        fim += 1;
    }
    (ini, fim)
}
