//! Bloco de código por recuo de 4 espaços (CommonMark). Não interrompe um parágrafo:
//! só começa quando a linha já é o início de um bloco. Dentro de item de lista o recuo
//! do marcador já foi tirado, então sobram 4 espaços quando o código começa na linha de baixo.

/// `(código sem os 4 espaços, índice da próxima linha)`.
pub fn ler(linhas: &[String], i: usize) -> Option<(String, usize)> {
    let primeira = linhas.get(i)?;
    // Só 4 espaços abrem o bloco. Mais que isso, dentro de item com recuo exagerado, ainda é texto
    // (`markdownListIndentation` do T3). As linhas seguintes do bloco podem recuar mais.
    if recuo(primeira) != 4 || primeira.trim().is_empty() {
        return None;
    }
    let mut codigo = Vec::new();
    let mut j = i;
    while j < linhas.len() {
        let linha = &linhas[j];
        if linha.trim().is_empty() {
            let segue = linhas[j + 1..].iter().position(|l| !l.trim().is_empty());
            match segue {
                Some(k) if recuo(&linhas[j + 1 + k]) >= 4 => {
                    codigo.push(String::new());
                    j += 1;
                }
                _ => break,
            }
        } else if recuo(linha) >= 4 {
            codigo.push(sem_recuo(linha));
            j += 1;
        } else {
            break;
        }
    }
    (!codigo.is_empty()).then(|| (codigo.join("\n"), j))
}

fn recuo(linha: &str) -> usize {
    linha.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

fn sem_recuo(linha: &str) -> String {
    if let Some(resto) = linha.strip_prefix('\t') {
        return resto.to_string();
    }
    linha.chars().skip(4).collect()
}
