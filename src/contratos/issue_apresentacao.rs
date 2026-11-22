//! Como uma issue se apresenta: o rastreador de um host git usa o nome e o ícone do host; um rastreador avulso usa
//! o dele (Linear) ou, sem cadastro, o próprio tipo e um bilhete. O estado usa o nome que o rastreador dá ("In
//! Review" fica "In Review"); aberta e concluída levam o mesmo tom que PR aberto e mesclado, e fechada de outro jeito
//! que não concluída leva o cinza de rascunho, porque trabalho que parou não pode parecer trabalho que terminou.
//! No Rizoma os tons são da paleta preto/branco/cinza.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/components/issue/issuePresentation.tsx`.

use super::issues::Category;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glifo {
    /// `CircleDotIcon`.
    Aberta,
    /// `CircleCheckIcon`.
    Concluida,
    /// `CircleSlashIcon`.
    Interrompida,
}

/// O tom no lugar das cores do PR: aberto = tinta, mesclado = tinta suave, rascunho = cinza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tom {
    Aberto,
    Mesclado,
    Rascunho,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApresentacaoEstado {
    pub rotulo: String,
    pub glifo: Glifo,
    pub tom: Tom,
}

/// Palavras de estado que, sem `closeReason` do rastreador, querem dizer "fechada sem concluir".
const NAO_CONCLUIDA: [&str; 8] = ["not planned", "não planejada", "canceled", "cancelled", "cancelada", "duplicate", "duplicada", "won't do"];

/// O `closeReason` que o Rizoma consegue ler: o que veio do rastreador, ou deduzido do nome do estado.
pub fn motivo_de_fechamento<'a>(nome: &str, vindo: Option<&'a str>) -> Option<std::borrow::Cow<'a, str>> {
    if let Some(v) = vindo.map(str::trim).filter(|v| !v.is_empty()) {
        return Some(std::borrow::Cow::Borrowed(v));
    }
    let baixo = nome.trim().to_lowercase();
    NAO_CONCLUIDA.iter().any(|p| baixo.contains(p)).then(|| std::borrow::Cow::Owned(baixo))
}

/// `issueStatePresentation`.
pub fn estado(categoria: Category, nome: &str, motivo: Option<&str>) -> ApresentacaoEstado {
    let rotulo = nome.to_owned();
    if categoria == Category::Open {
        return ApresentacaoEstado { rotulo, glifo: Glifo::Aberta, tom: Tom::Aberto };
    }
    match motivo_de_fechamento(nome, motivo) {
        Some(m) if !m.eq_ignore_ascii_case("completed") => ApresentacaoEstado { rotulo, glifo: Glifo::Interrompida, tom: Tom::Rascunho },
        _ => ApresentacaoEstado { rotulo, glifo: Glifo::Concluida, tom: Tom::Mesclado },
    }
}

/// `issueTrackerPresentation`: (nome do provedor, é bilhete genérico).
pub fn rastreador(tipo: &str) -> (String, bool) {
    match tipo {
        "github" => ("GitHub".into(), false),
        "gitlab" => ("GitLab".into(), false),
        "bitbucket" => ("Bitbucket".into(), false),
        "azure-devops" => ("Azure DevOps".into(), false),
        "forgejo" => ("Forgejo".into(), false),
        "linear" => ("Linear".into(), false),
        outro => (outro.to_owned(), true),
    }
}
