//! Utilitários puros de `apps/web/src/lib` do T3:
//! - `formatBytes.ts` (tamanho legível, troca de unidade depois do arredondamento);
//! - `diffCollapse.ts` (dobrar/desdobrar todos os arquivos do diff sem mexer nos ocultos);
//! - `surfaceShortcutKey.ts` (tecla do atalho: AltGr fica texto, letra não latina usa a tecla física);
//! - `copiedComposerAttachments.ts` (anexos da última cópia continuam vivos para colar).

use std::collections::{BTreeSet, HashMap};

fn com_escala(v: f64) -> String {
    let casas = if v >= 100.0 { 0 } else if v >= 10.0 { 1 } else { 2 };
    format!("{v:.casas$}")
}

fn arredonda_js(v: f64) -> f64 {
    (v + 0.5).floor()
}

pub fn format_bytes(valor: f64) -> String {
    if arredonda_js(valor) < 1024.0 {
        return format!("{} B", arredonda_js(valor) as i64);
    }
    const UNIDADES: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut proximo = valor / 1024.0;
    let mut i = 0;
    // Escolhe a unidade depois de arredondar: 1023,6 KB vira "1.00 MB", não "1024 KB".
    while com_escala(proximo).parse::<f64>().unwrap_or(0.0) >= 1024.0 && i < UNIDADES.len() - 1 {
        proximo /= 1024.0;
        i += 1;
    }
    format!("{} {}", com_escala(proximo), UNIDADES[i])
}

pub fn are_all_diff_files_collapsed(chaves: &[&str], dobradas: &BTreeSet<String>) -> bool {
    !chaves.is_empty() && chaves.iter().all(|k| dobradas.contains(*k))
}

/// Dobra ou desdobra todos de `chaves`; os outros arquivos (um oculto, por exemplo) mantêm a dobra.
pub fn toggle_all_diff_files(chaves: &[&str], dobradas: &BTreeSet<String>) -> BTreeSet<String> {
    let dobrar = !are_all_diff_files_collapsed(chaves, dobradas);
    let mut proximo = dobradas.clone();
    for k in chaves {
        if dobrar {
            proximo.insert((*k).to_string());
        } else {
            proximo.remove(*k);
        }
    }
    proximo
}

fn latino(c: char) -> bool {
    let u = c as u32;
    c.is_ascii_alphabetic()
        || matches!(u, 0xAA | 0xBA | 0xC0..=0xD6 | 0xD8..=0xF6 | 0xF8..=0x24F | 0x1D00..=0x1D7F | 0x1E00..=0x1EFF
            | 0x2C60..=0x2C7F | 0xA720..=0xA7FF | 0xAB30..=0xAB6F | 0xFB00..=0xFB06 | 0xFF21..=0xFF3A | 0xFF41..=0xFF5A)
}

fn marca(c: char) -> bool {
    let u = c as u32;
    matches!(u, 0x300..=0x36F | 0x483..=0x489 | 0x591..=0x5BD | 0x610..=0x61A | 0x64B..=0x65F | 0x900..=0x903
        | 0x93A..=0x94F | 0x3099..=0x309A | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// Evento de tecla mínimo: `key` digitado, `code` físico (`KeyA`…) e se o AltGr está pressionado.
pub struct EventoTecla<'a> {
    pub key: &'a str,
    pub code: Option<&'a str>,
    pub alt_graph: bool,
}

pub fn surface_shortcut_key(ev: &EventoTecla) -> Option<String> {
    // Texto do AltGr continua texto mesmo quando o sistema omite Ctrl e Alt.
    let um_alfanumerico = ev.key.chars().count() == 1 && ev.key.chars().all(|c| c.is_ascii_alphanumeric());
    if ev.alt_graph && !um_alfanumerico {
        return None;
    }
    let digitado = ev.key.to_lowercase();
    let so_letras = !digitado.is_empty() && digitado.chars().all(|c| c.is_alphabetic() || marca(c));
    let fisica = if so_letras && !digitado.chars().any(latino) {
        ev.code
            .and_then(|c| c.strip_prefix("Key"))
            .filter(|l| l.len() == 1 && l.chars().all(|c| c.is_ascii_uppercase()))
            .map(|l| l.to_ascii_lowercase())
    } else {
        None
    };
    Some(fisica.unwrap_or(digitado))
}

/// Guarda os arquivos da cópia mais recente, mesmo depois que a origem some; uma cópia nova solta a anterior.
#[derive(Debug, Default)]
pub struct AnexosCopiados<T> {
    ultima: Option<HashMap<String, T>>,
}

impl<T: Clone> AnexosCopiados<T> {
    pub fn lembrar(&mut self, arquivos: HashMap<String, T>) {
        self.ultima = (!arquivos.is_empty()).then_some(arquivos);
    }

    pub fn arquivo(&self, id: &str) -> Option<T> {
        self.ultima.as_ref().and_then(|m| m.get(id).cloned())
    }
}
