//! Resumo de arquivos de um `git diff --numstat -z`.
//! Origem: `apps/server/src/checkpointing/Diffs.ts`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arquivo {
    pub caminho: String,
    pub caminho_anterior: Option<String>,
    pub linhas_a_mais: u32,
    pub linhas_a_menos: u32,
}

pub fn do_numstat(numstat: &str) -> Vec<Arquivo> {
    let registros: Vec<&str> = numstat.split('\0').collect();
    let mut arquivos = Vec::new();
    let mut i = 0;
    while i < registros.len() {
        let registro = registros[i];
        let Some((a_mais, resto)) = partir_campo(registro) else { i += 1; continue };
        let Some((a_menos, caminho)) = partir_campo(resto) else { i += 1; continue };
        let mut caminho = caminho.to_owned();
        let mut anterior = None;
        if caminho.is_empty() {
            anterior = registros.get(i + 1).map(|s| (*s).to_owned());
            caminho = registros.get(i + 2).copied().unwrap_or("").to_owned();
            i += 2;
        }
        i += 1;
        if caminho.is_empty() {
            continue;
        }
        arquivos.push(Arquivo {
            caminho,
            caminho_anterior: anterior,
            linhas_a_mais: numero(a_mais),
            linhas_a_menos: numero(a_menos),
        });
    }
    arquivos.sort_by(|a, b| a.caminho.cmp(&b.caminho));
    arquivos
}

fn partir_campo(texto: &str) -> Option<(&str, &str)> {
    let (campo, resto) = texto.split_once('\t')?;
    Some((campo, resto))
}

fn numero(campo: &str) -> u32 {
    campo.parse().unwrap_or(0)
}

/// Arquivo que o git importou e a pessoa não escreveu neste turno.
pub fn veio_do_git(arquivo: &Arquivo, escritos: Option<&std::collections::BTreeSet<String>>) -> bool {
    let Some(escritos) = escritos else { return false };
    !escritos.contains(&arquivo.caminho) && arquivo.caminho_anterior.as_ref().is_none_or(|p| !escritos.contains(p))
}
