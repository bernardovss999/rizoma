//! Cache de leitura do Markdown: texto inteiro e trechos fechados já lidos (no streaming só o último trecho muda).

use super::*;

pub(super) type Chave = (u64, usize);

#[derive(Default)]
pub(super) struct Cache {
    /// Textos inteiros já lidos: (blocos, último uso).
    inteiros: std::collections::HashMap<Chave, (std::sync::Arc<Vec<Block>>, u64)>,
    /// Trechos fechados (até o corte seguinte) já lidos: no streaming só o último trecho muda.
    trechos: std::collections::HashMap<Chave, (std::sync::Arc<Vec<Block>>, u64)>,
    relido: u64,
    trechos_lidos: u64,
    uso: u64,
}

thread_local! {
    static PARSED: std::cell::RefCell<Cache> = Default::default();
}

/// Quantas entradas cada cache guarda antes de soltar as menos usadas (cada resposta na tela é uma entrada).
pub(super) const CACHE_MAX: usize = 512;

pub(super) fn chave_de(text: &str) -> Chave {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    (hasher.finish(), text.len())
}

/// Tira as entradas menos usadas (um oitavo do cache) em vez de apagar tudo: as respostas na tela continuam prontas.
pub(super) fn soltar_as_menos_usadas(mapa: &mut std::collections::HashMap<Chave, (std::sync::Arc<Vec<Block>>, u64)>) {
    if mapa.len() < CACHE_MAX {
        return;
    }
    let mut usos: Vec<u64> = mapa.values().map(|(_, uso)| *uso).collect();
    usos.sort_unstable();
    let corte = usos[(CACHE_MAX / 8).min(usos.len() - 1)];
    mapa.retain(|_, (_, uso)| *uso > corte);
}

/// Onde o texto pode ser partido sem mudar o resultado: depois de uma linha em branco (fora de cerca de código), antes
/// de um título `#` ou de uma cerca ``` na coluna 0. Um título ou uma cerca na coluna 0 sempre começa um bloco novo, e
/// fecha a lista, a citação e o parágrafo de antes. Com notas de rodapé, links por referência, `<details>` ou fórmulas
/// em bloco o significado de um trecho depende do resto: aí não há cortes e o texto é lido inteiro.
pub(super) fn cortes_seguros(text: &str) -> Vec<usize> {
    if text.contains("[^") || text.contains("]:") || text.contains("<details") || text.contains("$$") {
        return Vec::new();
    }
    let mut cortes = Vec::new();
    let (mut na_cerca, mut em_branco, mut pos) = (false, false, 0usize);
    for linha in text.split_inclusive('\n') {
        let l = linha.trim_end_matches(['\n', '\r']);
        let cerca = l.starts_with("```") || l.starts_with("~~~");
        let titulo = {
            let hashes = l.len() - l.trim_start_matches('#').len();
            (1..=6).contains(&hashes) && l[hashes..].starts_with(' ')
        };
        if em_branco && pos > 0 && ((cerca && !na_cerca) || (titulo && !na_cerca && !cerca)) {
            cortes.push(pos);
        }
        if cerca {
            na_cerca = !na_cerca;
        }
        em_branco = !na_cerca && !cerca && l.trim().is_empty();
        pos += linha.len();
    }
    cortes
}

/// `parse` com memória: a janela desenha a conversa a cada quadro e só deve reler o markdown quando o texto muda.
/// No streaming o texto cresce a cada pedaço; os trechos já fechados (até o último título ou cerca de código) ficam
/// guardados e só o trecho do fim é lido de novo, em vez de o texto inteiro a cada quadro.
pub fn parse_cached(text: &str) -> std::sync::Arc<Vec<Block>> {
    let key = chave_de(text);
    let achado = PARSED.with(|c| {
        let mut c = c.borrow_mut();
        c.uso += 1;
        let uso = c.uso;
        c.inteiros.get_mut(&key).map(|(b, u)| {
            *u = uso;
            b.clone()
        })
    });
    if let Some(hit) = achado {
        return hit;
    }
    let cortes = cortes_seguros(text);
    let blocks = if cortes.is_empty() {
        PARSED.with(|c| c.borrow_mut().trechos_lidos += 1);
        std::sync::Arc::new(parse(text))
    } else {
        let mut todos: Vec<Block> = Vec::new();
        let mut inicio = 0;
        for fim in cortes.iter().copied().chain(std::iter::once(text.len())) {
            let trecho = &text[inicio..fim];
            let fechado = fim != text.len();
            let k = chave_de(trecho);
            let guardado = if fechado {
                PARSED.with(|c| {
                    let mut c = c.borrow_mut();
                    let uso = c.uso;
                    c.trechos.get_mut(&k).map(|(b, u)| {
                        *u = uso;
                        b.clone()
                    })
                })
            } else {
                None
            };
            let lido = match guardado {
                Some(b) => b,
                None => {
                    let b = std::sync::Arc::new(parse(trecho));
                    PARSED.with(|c| {
                        let mut c = c.borrow_mut();
                        c.trechos_lidos += 1;
                        if fechado {
                            soltar_as_menos_usadas(&mut c.trechos);
                            let uso = c.uso;
                            c.trechos.insert(k, (b.clone(), uso));
                        }
                    });
                    b
                }
            };
            todos.extend(lido.iter().cloned());
            inicio = fim;
        }
        std::sync::Arc::new(todos)
    };
    PARSED.with(|c| {
        let mut c = c.borrow_mut();
        soltar_as_menos_usadas(&mut c.inteiros);
        let uso = c.uso;
        c.inteiros.insert(key, (blocks.clone(), uso));
        c.relido += 1;
    });
    blocks
}

/// Quantas vezes `parse_cached` precisou reler um texto nesta thread (para os testes).
pub fn parse_misses() -> u64 {
    PARSED.with(|c| c.borrow().relido)
}

/// Quantos trechos de texto foram de fato lidos pelo `parse` nesta thread (para os testes do streaming).
pub fn parse_trechos_lidos() -> u64 {
    PARSED.with(|c| c.borrow().trechos_lidos)
}

/// Quantas entradas de texto inteiro o cache guarda agora (para os testes).
pub fn parse_cache_tamanho() -> usize {
    PARSED.with(|c| c.borrow().inteiros.len())
}
