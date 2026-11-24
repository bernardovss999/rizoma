//! Busca de comandos no PATH do Windows. Origem: packages/shared/src/shell.ts (T3 #40634): cada pasta do PATH é listada
//! uma vez e a listagem é reaproveitada entre as buscas enquanto a data de modificação da pasta não muda. Uma pasta
//! mudada há menos de 2 s (passo de data do FAT) não fica guardada. A ausência na listagem só vale para nomes simples
//! (sem `~` de nome 8.3, sem ponto no fim); os outros caem na conferência direta do arquivo.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

const ASSENTAR: Duration = Duration::from_millis(2_000);
const MAX_PASTAS: usize = 1024;

struct Listagem {
    modificada: SystemTime,
    nomes: HashSet<String>,
}

fn cache() -> &'static Mutex<HashMap<PathBuf, Listagem>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, Listagem>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Quantas vezes cada pasta foi listada (só nos testes).
#[cfg(test)]
pub fn listagens_de(pasta: &Path) -> usize {
    contador().lock().map(|c| c.get(pasta).copied().unwrap_or(0)).unwrap_or(0)
}

#[cfg(test)]
fn contador() -> &'static Mutex<HashMap<PathBuf, usize>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, usize>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// `LISTED_NAME_PATTERN`: nomes que o Windows compara só com caixa ASCII.
pub fn nome_listavel(nome: &str) -> bool {
    let ok = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '+' || c == '-';
    !nome.is_empty() && nome.chars().all(ok) && !nome.ends_with('.')
}

/// Os nomes (em minúsculas) da pasta, da listagem guardada ou lendo de novo. `None` se a pasta não pode ser listada.
fn nomes_da_pasta(pasta: &Path) -> Option<HashSet<String>> {
    let modificada = std::fs::metadata(pasta).ok()?.modified().ok()?;
    if let Some(l) = cache().lock().ok()?.get(pasta).filter(|l| l.modificada == modificada) {
        return Some(l.nomes.clone());
    }
    #[cfg(test)]
    if let Ok(mut c) = contador().lock() {
        *c.entry(pasta.to_path_buf()).or_default() += 1;
    }
    let nomes: HashSet<String> = std::fs::read_dir(pasta).ok()?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_lowercase()).collect();
    let assentada = SystemTime::now().duration_since(modificada).is_ok_and(|d| d >= ASSENTAR);
    if assentada && pasta.is_absolute() {
        let mut c = cache().lock().ok()?;
        if c.len() >= MAX_PASTAS {
            c.clear();
        }
        c.insert(pasta.to_path_buf(), Listagem { modificada, nomes: nomes.clone() });
    }
    Some(nomes)
}

/// O primeiro `pasta/exe` que existe, na ordem do PATH.
pub fn achar_no_path(pastas: &[PathBuf], exe: &str) -> Option<PathBuf> {
    let listavel = nome_listavel(exe);
    let alvo = exe.to_lowercase();
    pastas.iter().find_map(|pasta| {
        if listavel && nomes_da_pasta(pasta).is_some_and(|n| !n.contains(&alvo)) {
            return None;
        }
        let arquivo = pasta.join(exe);
        arquivo.is_file().then_some(arquivo)
    })
}
