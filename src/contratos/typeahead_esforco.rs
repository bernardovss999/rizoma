//! Seletor de esforço: setas e letra digitada (`ComposerModelEffort.tsx` `moveBetweenRows`, T3 #40798).

/// Próxima linha a focar. `atual` é a linha focada; `rotulos` são as linhas habilitadas.
/// Seta para baixo/cima anda uma linha (presa nas pontas); uma letra procura, a partir da linha seguinte e dando a volta,
/// o primeiro rótulo que começa com ela. Ctrl/Alt/Meta, composição de IME e espaço não fazem nada.
pub fn proxima_linha_esforco(rotulos: &[&str], atual: Option<usize>, tecla: &str, modificador: bool, compondo: bool) -> Option<usize> {
    if rotulos.is_empty() {
        return None;
    }
    let seta = tecla == "ArrowDown" || tecla == "ArrowUp";
    if !seta && (tecla.chars().count() != 1 || tecla.trim().is_empty() || modificador || compondo) {
        return None;
    }
    if seta {
        let i = atual.map_or(-1, |i| i as isize) + if tecla == "ArrowDown" { 1 } else { -1 };
        return Some(i.clamp(0, rotulos.len() as isize - 1) as usize);
    }
    let letra = tecla.to_lowercase();
    let inicio = atual.map_or(0, |i| i + 1);
    (0..rotulos.len()).map(|k| (inicio + k) % rotulos.len()).find(|&i| rotulos[i].to_lowercase().starts_with(&letra))
}
