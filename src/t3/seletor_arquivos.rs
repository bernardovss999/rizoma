//! Seletor de arquivos do projeto (`ProjectFilePicker.logic.ts`): letras da busca em ordem, com saltos,
//! e os índices (em caracteres) para destacar no nome e no caminho.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

pub const LIMITE_RESULTADOS: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Casamento {
    pub nome: String,
    pub indices_nome: Vec<usize>,
    pub caminho: String,
    pub indices_caminho: Vec<usize>,
}

fn nome_do_arquivo(caminho: &str) -> &str {
    caminho.rsplit('/').next().unwrap_or(caminho)
}

/// `normalizeSearchQuery` com `^[@./]+` e sem espaços.
pub fn normalizar_consulta(consulta: &str) -> String {
    consulta.trim().trim_start_matches(['@', '.', '/']).to_lowercase().chars().filter(|c| !c.is_whitespace()).collect()
}

/// `findMatchIndices`: `None` se as letras não aparecem em ordem. A minúscula pode crescer (İ → i̇):
/// cada letra minúscula aponta de volta para o caractere de origem (T3 #41216).
pub fn indices_do_casamento(valor: &str, consulta: &str) -> Option<Vec<usize>> {
    let consulta: Vec<char> = consulta.chars().collect();
    if consulta.is_empty() {
        return Some(Vec::new());
    }
    let mut minusculas: Vec<(char, usize)> = Vec::new();
    for (origem, c) in valor.chars().enumerate() {
        minusculas.extend(c.to_lowercase().map(|m| (m, origem)));
    }
    let mut indices: Vec<usize> = Vec::new();
    let mut q = 0;
    for (m, origem) in minusculas {
        if m != consulta[q] {
            continue;
        }
        if indices.last().is_none_or(|ultimo| origem > *ultimo) {
            indices.push(origem);
        }
        q += 1;
        if q == consulta.len() {
            return Some(indices);
        }
    }
    None
}

/// `getProjectFilePickerMatches`: mantém a ordem recebida e calcula os destaques do nome e do caminho.
pub fn casamentos(caminhos: &[&str], consulta: &str, limite: usize) -> Vec<Casamento> {
    if limite == 0 {
        return Vec::new();
    }
    let q = normalizar_consulta(consulta);
    caminhos
        .iter()
        .take(limite)
        .map(|caminho| {
            let nome = nome_do_arquivo(caminho);
            Casamento {
                nome: nome.to_string(),
                indices_nome: indices_do_casamento(nome, &q).unwrap_or_default(),
                caminho: caminho.to_string(),
                indices_caminho: indices_do_casamento(caminho, &q).unwrap_or_default(),
            }
        })
        .collect()
}
