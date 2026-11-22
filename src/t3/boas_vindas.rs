//! Página de boas-vindas (`docs/user/welcome-page.md` do t3code): na primeira abertura, sem nenhuma conversa, mostra o
//! que o Rizoma achou neste computador (os agentes de código) e o que fazer para começar. Só é preciso um agente para
//! conversar. Quem já tem conversas não vê a página; ela some com **Entendi** e volta em Ajustes pela paleta.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

/// Os agentes de código que o Rizoma sabe usar (o nome é o rótulo do harness) e como instalar cada um.
pub const AGENTS: [(&str, &str); 4] = [
    ("Claude Code", "npm install -g @anthropic-ai/claude-code, depois claude auth login"),
    ("Codex CLI", "npm install -g @openai/codex, depois codex login"),
    ("OpenCode CLI", "npm install -g opencode-ai"),
    ("Hermes Agent", "veja a instalação do Hermes Agent"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentLine {
    pub label: &'static str,
    pub found: bool,
    /// Como instalar, só para os que faltam.
    pub how: &'static str,
}

/// Os agentes achados primeiro, os que faltam depois, cada grupo na ordem de `AGENTS`.
pub fn agents(found: &[String]) -> Vec<AgentLine> {
    let mut lines: Vec<AgentLine> = AGENTS.iter().map(|(label, how)| AgentLine { label, found: found.iter().any(|f| f == label), how }).collect();
    lines.sort_by_key(|l| !l.found);
    lines
}

/// A página aparece só para quem não tem conversa e ainda não dispensou.
pub fn should_show(thread_count: usize, dismissed: bool) -> bool {
    thread_count == 0 && !dismissed
}

/// A frase de cima da página.
pub fn headline(found: usize) -> &'static str {
    match found {
        0 => "Falta um agente de código para começar",
        1 => "Achei 1 agente de código neste computador",
        _ => "Achei os agentes de código deste computador",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn achados_vem_primeiro_e_cada_um_tem_instalacao() {
        let lines = agents(&["Codex CLI".to_owned(), "Hermes Agent".to_owned()]);
        assert_eq!(lines.iter().map(|l| l.label).collect::<Vec<_>>(), ["Codex CLI", "Hermes Agent", "Claude Code", "OpenCode CLI"]);
        assert!(lines[0].found && lines[1].found && !lines[2].found && !lines[3].found);
        assert!(lines.iter().all(|l| !l.how.is_empty()));
    }

    #[test]
    fn so_aparece_sem_conversas_e_ate_dispensar() {
        assert!(should_show(0, false));
        assert!(!should_show(0, true));
        assert!(!should_show(3, false));
        assert_eq!(headline(0), "Falta um agente de código para começar");
        assert_eq!(headline(1), "Achei 1 agente de código neste computador");
        assert_eq!(headline(3), "Achei os agentes de código deste computador");
    }
}

/// `projectImport.logic.ts`: as pastas com `.git` dentro de `roots` (até `depth` níveis), em ordem de nome, sem repetir.
pub fn scan_git_projects(roots: &[std::path::PathBuf], depth: usize, limit: usize) -> Vec<String> {
    fn walk(dir: &std::path::Path, depth: usize, out: &mut Vec<String>, limit: usize) {
        if out.len() >= limit {
            return;
        }
        if dir.join(".git").exists() {
            out.push(dir.display().to_string());
            return;
        }
        if depth == 0 {
            return;
        }
        let Ok(read) = std::fs::read_dir(dir) else { return };
        let mut dirs: Vec<_> = read.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for path in dirs {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if name.starts_with('.') || matches!(name.as_str(), "node_modules" | "target" | "AppData") {
                continue;
            }
            walk(&path, depth - 1, out, limit);
        }
    }
    let mut out = Vec::new();
    for root in roots {
        walk(root, depth, &mut out, limit);
    }
    out.dedup();
    out
}

/// As pastas onde as pessoas costumam guardar projetos, dentro da pasta pessoal.
pub fn usual_project_roots(home: &std::path::Path) -> Vec<std::path::PathBuf> {
    ["Documents", "Desktop", "source/repos", "Projects", "projetos", "dev", "code", "GitHub", "repos"].iter().map(|d| home.join(d)).filter(|p| p.is_dir()).collect()
}
