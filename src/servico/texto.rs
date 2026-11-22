//! Instruções de mensagem de commit e de título de mudança.
//! Origem: `apps/server/src/textGeneration/TextGenerationPresets.ts`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Politica {
    pub tipo: &'static str,
    pub commit: String,
    pub mudanca: String,
    pub inferir_do_repositorio: bool,
}

pub fn commits_convencionais() -> Politica {
    Politica {
        tipo: "conventional_commits",
        commit: "Use Conventional Commits no assunto. Prefira o tipo mais estreito que ainda é exato e só ponha escopo quando o diff deixar óbvio. Depois dos dois-pontos, comece com minúscula, nunca com nome próprio ou sigla.".into(),
        mudanca: "Mantenha o título da mudança curto. Não force a sintaxe de Conventional Commit no título, a menos que o repositório já use.".into(),
        inferir_do_repositorio: false,
    }
}

pub fn convencoes_do_repositorio() -> Politica {
    Politica {
        tipo: "repo_conventions",
        commit: "Siga o estilo de mensagem de commit que o repositório já usa, quando houver exemplos.".into(),
        mudanca: "Siga o estilo de título e corpo de mudança que o repositório já usa, quando houver exemplos.".into(),
        inferir_do_repositorio: true,
    }
}

pub fn personalizada(commit: impl Into<String>, mudanca: impl Into<String>, inferir: bool) -> Politica {
    Politica { tipo: "custom", commit: commit.into(), mudanca: mudanca.into(), inferir_do_repositorio: inferir }
}
