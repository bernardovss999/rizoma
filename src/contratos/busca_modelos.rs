//! A busca do seletor de modelos: cada palavra da busca precisa casar com algum campo (nome, nome curto,
//! subprovedor, driver, provedor ou tudo junto); campos anteriores e casamentos mais exatos pesam menos (menor é
//! melhor). Nome idêntico ganha de tudo, favorito sobe um pouco sem passar na frente de casamento claramente melhor,
//! e o empate mantém a ordem do catálogo (o mais novo primeiro).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/client-runtime/src/modelSearch.ts`
//! e `packages/shared/src/searchRanking.ts` (`normalizeSearchQuery`, `scoreQueryMatch`, `scoreSubsequenceMatch`).

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModeloBuscavel {
    pub driver_kind: String,
    pub provider_display_name: String,
    pub name: String,
    pub short_name: Option<String>,
    pub sub_provider: Option<String>,
    pub is_favorite: bool,
}

const BONUS_FAVORITO: i64 = 24;
const NOME_EXATO: i64 = -1000;

/// `normalizeSearchQuery`: aparado e em minúsculas.
pub fn normalizar(texto: &str) -> String {
    texto.trim().to_lowercase()
}

/// `scoreSubsequenceMatch` com `ignorePosition`: buracos × 3 + sobra do trecho.
fn subsequencia(valor: &[char], busca: &[char]) -> Option<i64> {
    if busca.is_empty() {
        return Some(0);
    }
    let (mut qi, mut primeiro, mut anterior, mut buracos) = (0usize, None, None, 0i64);
    for (vi, c) in valor.iter().enumerate() {
        if *c != busca[qi] {
            continue;
        }
        primeiro.get_or_insert(vi);
        if let Some(a) = anterior {
            buracos += (vi - a - 1) as i64;
        }
        anterior = Some(vi);
        qi += 1;
        if qi == busca.len() {
            let trecho = (vi - primeiro.unwrap_or(vi) + 1 - busca.len()) as i64;
            return Some(buracos * 3 + trecho);
        }
    }
    None
}

fn achar(valor: &[char], busca: &[char]) -> Option<usize> {
    if busca.len() > valor.len() {
        return None;
    }
    (0..=valor.len() - busca.len()).find(|&i| valor[i..i + busca.len()] == *busca)
}

/// `scoreQueryMatch` com `ignorePosition` e as bases do seletor (exato, prefixo +2, fronteira +4, contém +6,
/// subsequência +100 só com 3 letras ou mais).
fn pontuar_palavra(campo: &str, palavra: &str, base: i64) -> Option<i64> {
    if campo.is_empty() || palavra.is_empty() {
        return None;
    }
    if campo == palavra {
        return Some(base);
    }
    if campo.starts_with(palavra) {
        return Some(base + 2);
    }
    let valor: Vec<char> = campo.chars().collect();
    let busca: Vec<char> = palavra.chars().collect();
    let fronteira = [' ', '-', '_', '/'].iter().any(|m| {
        let mut com: Vec<char> = vec![*m];
        com.extend(&busca);
        achar(&valor, &com).is_some()
    });
    if fronteira {
        return Some(base + 4);
    }
    if achar(&valor, &busca).is_some() {
        return Some(base + 6);
    }
    if busca.len() >= 3 {
        return subsequencia(&valor, &busca).map(|s| base + 100 + s);
    }
    None
}

fn nome_normalizado(nome: &str) -> String {
    normalizar(nome).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn texto_de_busca(m: &ModeloBuscavel) -> String {
    let partes: Vec<&str> = [Some(m.name.as_str()), m.short_name.as_deref(), m.sub_provider.as_deref(), Some(m.driver_kind.as_str()), Some(m.provider_display_name.as_str())]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect();
    normalizar(&partes.join(" "))
}

fn campos(m: &ModeloBuscavel) -> Vec<String> {
    let mut campos = vec![normalizar(&m.name)];
    campos.extend(m.short_name.as_deref().filter(|s| !s.is_empty()).map(normalizar));
    campos.extend(m.sub_provider.as_deref().filter(|s| !s.is_empty()).map(normalizar));
    campos.push(normalizar(&m.driver_kind));
    campos.push(normalizar(&m.provider_display_name));
    campos.push(texto_de_busca(m));
    campos
}

/// `scoreModelPickerSearch`: `None` quando alguma palavra não casa com nada; busca vazia vale 0.
pub fn pontuar(m: &ModeloBuscavel, busca: &str) -> Option<i64> {
    let normal = normalizar(busca);
    let palavras: Vec<&str> = normal.split_whitespace().collect();
    if palavras.is_empty() {
        return Some(0);
    }
    let junta = palavras.join(" ");
    if junta == nome_normalizado(&m.name) || junta == nome_normalizado(m.short_name.as_deref().unwrap_or("")) {
        return Some(NOME_EXATO);
    }
    let campos = campos(m);
    let mut total = 0;
    for palavra in palavras {
        total += campos.iter().enumerate().filter_map(|(i, c)| pontuar_palavra(c, palavra, i as i64 * 10)).min()?;
    }
    Some(if m.is_favorite { total - BONUS_FAVORITO } else { total })
}

/// `rankModelPickerSearch`: só os que casam, pela pontuação, favorito no empate, depois a ordem original.
pub fn ordenar<T: Clone>(itens: &[T], busca: &str, buscavel: impl Fn(&T) -> ModeloBuscavel) -> Vec<T> {
    let mut ranqueados: Vec<(i64, bool, usize, &T)> = itens
        .iter()
        .enumerate()
        .filter_map(|(ordem, item)| {
            let m = buscavel(item);
            pontuar(&m, busca).map(|p| (p, m.is_favorite, ordem, item))
        })
        .collect();
    ranqueados.sort_by_key(|(p, fav, ordem, _)| (*p, !*fav, *ordem));
    ranqueados.into_iter().map(|(_, _, _, item)| item.clone()).collect()
}
