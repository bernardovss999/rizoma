//! Pergunta de compactação ao retomar uma sessão antiga do Claude.
//! Origem: `packages/shared/src/claudeCompaction.ts`. As respostas ficam no inglês do CLI.

pub const NAO_PERGUNTAR: &str = "Don't ask again";
pub const COMPACTAR: &str = "Compact and continue";

pub fn pergunta(idade_minutos: u32, tokens: u64) -> String {
    let idade = if idade_minutos >= 60 {
        format!("{}h {}m", idade_minutos / 60, idade_minutos % 60)
    } else {
        format!("{idade_minutos}m")
    };
    let mut grupos = String::new();
    let texto = tokens.to_string();
    for (i, c) in texto.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            grupos.push(',');
        }
        grupos.push(c);
    }
    let tokens = grupos.chars().rev().collect::<String>();
    format!("This session is {idade} old and uses {tokens} tokens. Compact it before continuing?")
}

pub fn eh_pergunta(texto: &str) -> bool {
    let Some(resto) = texto.strip_prefix("This session is ") else { return false };
    let Some((idade, resto)) = resto.split_once(" old and uses ") else { return false };
    let Some((tokens, fim)) = resto.split_once(" tokens. Compact it before continuing?") else { return false };
    fim.is_empty() && idade_valida(idade) && tokens_validos(tokens)
}

fn idade_valida(idade: &str) -> bool {
    if let Some((h, m)) = idade.split_once("h ") {
        h.chars().all(|c| c.is_ascii_digit()) && !h.is_empty() && m.ends_with('m') && m[..m.len() - 1].chars().all(|c| c.is_ascii_digit()) && m.len() > 1
    } else {
        idade.ends_with('m') && idade[..idade.len() - 1].chars().all(|c| c.is_ascii_digit()) && idade.len() > 1
    }
}

fn tokens_validos(tokens: &str) -> bool {
    let partes: Vec<&str> = tokens.split(',').collect();
    !partes.is_empty()
        && partes[0].chars().all(|c| c.is_ascii_digit())
        && (1usize..=3).contains(&partes[0].len())
        && partes[1..].iter().all(|p| p.len() == 3 && p.chars().all(|c| c.is_ascii_digit()))
}

/// A idade da pergunta cuja resposta foi compactar. A chave pode ser o próprio texto.
pub fn idade_compactada(perguntas: &[(String, String)], respostas: &[(String, Vec<String>)]) -> Option<String> {
    for (id, escolhas) in respostas {
        if !escolhas.iter().any(|e| e == COMPACTAR) {
            continue;
        }
        let texto = perguntas.iter().find(|(k, _)| k == id).map(|(_, v)| v.as_str()).unwrap_or(id);
        if eh_pergunta(texto) {
            let idade = texto.strip_prefix("This session is ")?.split_once(" old and uses ")?.0;
            return Some(idade.to_owned());
        }
    }
    None
}
