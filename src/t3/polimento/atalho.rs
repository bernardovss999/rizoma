//! Atalhos 1–9 das opções da pergunta do agente (`ComposerPendingUserInputPanel`).
//! O 1 escolhe a primeira opção; opções além da nona não têm tecla.

use super::super::pergunta::Opcao;

/// Rótulo da tecla, só para as nove primeiras opções.
pub fn rotulo(indice: usize) -> Option<char> {
    if indice < 9 { Some((b'1' + indice as u8) as char) } else { None }
}

/// Índice da opção a partir do dígito `1`…`9`.
pub fn indice(digito: char) -> Option<usize> {
    match digito {
        '1'..='9' => Some((digito as u8 - b'1') as usize),
        _ => None,
    }
}

/// Valor que a tecla escolhe: o `value` da opção, ou o rótulo quando não há `value`.
pub fn valor(opcoes: &[Opcao], indice: usize) -> Option<String> {
    let opcao = opcoes.get(indice)?;
    Some(opcao.value.clone().unwrap_or_else(|| opcao.label.clone()))
}
