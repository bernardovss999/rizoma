//! Colar texto e escolher ref base:
//! - `packages/client-runtime/src/textPaste.ts` (Ctrl+Shift+V cola como texto; texto grande vira anexo
//!   `pasted-text.txt`; substituição da seleção e limite do campo);
//! - `apps/web/src/lib/baseRefChoices.ts` (junta branch local com a remota de mesmo nome, `origin` primeiro).

pub const PASTED_TEXT_ATTACHMENT_THRESHOLD_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinoColagem {
    Attachment,
    Inline,
}

/// Teclado não latino informa a letra digitada; aí vale a tecla física.
fn tecla_v(key: &str, code: Option<&str>) -> bool {
    let k = key.to_lowercase();
    if k.len() == 1 && k.chars().all(|c| c.is_ascii_lowercase()) {
        k == "v"
    } else {
        code == Some("KeyV")
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Modificadores {
    pub meta: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

pub fn is_paste_as_text_shortcut(key: &str, code: Option<&str>, m: Modificadores, mac: bool) -> bool {
    tecla_v(key, code) && m.shift && !m.alt && if mac { m.meta && !m.ctrl } else { m.ctrl && !m.meta }
}

/// O limite é em bytes: a contagem de caracteres subestima o custo de texto com muito Unicode.
pub fn pasted_text_disposition(texto: &str, pode_anexar: bool, ignorar_auto: bool, passaria_do_limite: bool) -> DestinoColagem {
    if ignorar_auto || !pode_anexar || texto.is_empty() {
        return DestinoColagem::Inline;
    }
    if passaria_do_limite
        || texto.encode_utf16().count() >= PASTED_TEXT_ATTACHMENT_THRESHOLD_BYTES
        || texto.len() >= PASTED_TEXT_ATTACHMENT_THRESHOLD_BYTES
    {
        DestinoColagem::Attachment
    } else {
        DestinoColagem::Inline
    }
}

pub fn next_pasted_text_file_name(existentes: &[&str]) -> String {
    let nomes: std::collections::HashSet<String> = existentes.iter().map(|n| n.to_lowercase()).collect();
    if !nomes.contains("pasted-text.txt") {
        return "pasted-text.txt".into();
    }
    (2..).map(|s| format!("pasted-text-{s}.txt")).find(|c| !nomes.contains(c)).unwrap()
}

/// Troca a seleção (índices em caracteres) pelo texto e devolve o novo valor e o cursor.
pub fn replace_text_selection(valor: &str, inicio: usize, fim: usize, texto: &str) -> (String, usize) {
    let chars: Vec<char> = valor.chars().collect();
    let ini = inicio.min(chars.len());
    let fim = fim.min(chars.len()).max(ini);
    let novo: String = chars[..ini].iter().chain(texto.chars().collect::<Vec<_>>().iter()).chain(chars[fim..].iter()).collect();
    (novo, ini + texto.chars().count())
}

pub fn would_text_paste_exceed_limit(tamanho: usize, inicio: usize, fim: usize, tamanho_texto: usize, maximo: usize) -> bool {
    let ini = inicio.min(tamanho);
    let fim = fim.min(tamanho).max(ini);
    tamanho - (fim - ini) + tamanho_texto > maximo
}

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
