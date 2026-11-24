//! Colar texto e escolher ref base:
//! - `packages/client-runtime/src/textPaste.ts` (Ctrl+Shift+V cola como texto; texto grande vira anexo
//!   `pasted-text.txt`; substituição da seleção e limite do campo);
//! - `apps/web/src/lib/baseRefChoices.ts` (junta branch local com a remota de mesmo nome, `origin` primeiro).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefVcs {
    pub name: String,
    pub remote_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscolhaBase {
    pub id: String,
    pub label: String,
    pub local: Option<RefVcs>,
    pub remote: Option<RefVcs>,
}

fn nome_remoto(r: &RefVcs) -> &str {
    match &r.remote_name {
        Some(rn) if r.name.starts_with(&format!("{rn}/")) => &r.name[rn.len() + 1..],
        _ => &r.name,
    }
}

pub fn build_base_ref_choices(locais: &[RefVcs], remotas: &[RefVcs]) -> Vec<EscolhaBase> {
    let mut livres: Vec<bool> = vec![true; remotas.len()];
    let mut saida: Vec<EscolhaBase> = locais
        .iter()
        .map(|local| {
            let casam: Vec<usize> = (0..remotas.len()).filter(|&i| livres[i] && nome_remoto(&remotas[i]) == local.name).collect();
            let escolhida = casam
                .iter()
                .copied()
                .find(|&i| remotas[i].remote_name.as_deref() == Some("origin"))
                .or_else(|| casam.first().copied());
            if let Some(i) = escolhida {
                livres[i] = false;
            }
            EscolhaBase {
                id: format!("local:{}", local.name),
                label: local.name.clone(),
                local: Some(local.clone()),
                remote: escolhida.map(|i| remotas[i].clone()),
            }
        })
        .collect();
    for (i, r) in remotas.iter().enumerate() {
        if livres[i] {
            saida.push(EscolhaBase { id: format!("remote:{}", r.name), label: r.name.clone(), local: None, remote: Some(r.clone()) });
        }
    }
    saida
}

pub fn filter_base_ref_choices(escolhas: &[EscolhaBase], busca: &str) -> Vec<EscolhaBase> {
    let q = busca.trim().to_lowercase();
    if q.is_empty() {
        return escolhas.to_vec();
    }
    escolhas
        .iter()
        .filter(|c| {
            c.label.to_lowercase().contains(&q)
                || c.local.as_ref().is_some_and(|l| l.name.to_lowercase().contains(&q))
                || c.remote.as_ref().is_some_and(|r| r.name.to_lowercase().contains(&q))
        })
        .cloned()
        .collect()
}
