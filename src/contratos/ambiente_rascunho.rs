//! Ambiente que abre conversa sem projeto. Espelha `createScratchProjectActions` em `useScratchProject.ts`.

pub struct ScratchEnvironment {
    pub environment_id: String,
    /// Raiz de rascunho disponível (conexão ativa e configuração carregada), se houver.
    pub scratch_root: Option<String>,
}

fn offers(environments: &[ScratchEnvironment], id: &str) -> bool {
    environments
        .iter()
        .rev()
        .find(|e| e.environment_id == id)
        .is_some_and(|e| e.scratch_root.is_some())
}

/// O principal (local) vence; `fallback` só vale se o principal não oferece raiz; sem ele, só um único candidato.
pub fn scratch_environment_id(environments: &[ScratchEnvironment], primary: Option<&str>, fallback: Option<&str>) -> Option<String> {
    if let Some(p) = primary.filter(|p| offers(environments, p)) {
        return Some(p.to_owned());
    }
    if let Some(f) = fallback.filter(|f| offers(environments, f)) {
        return Some(f.to_owned());
    }
    let mut offering = environments.iter().filter(|e| offers(environments, &e.environment_id));
    match (offering.next(), offering.next()) {
        (Some(unico), None) => Some(unico.environment_id.clone()),
        _ => None,
    }
}
