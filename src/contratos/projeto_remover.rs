//! Remover um projeto que acabou de ser acrescentado (no T3, depois de um clone que falhou). A remoção não é
//! forçada: se uma conversa nasceu no projeto nesse meio-tempo, recusa em vez de apagá-la junto. Depois de remover,
//! o rascunho do projeto sai e, se a tela mostrava um rascunho desse projeto, volta ao início.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useRemoveClonedProject.ts`.

use crate::local::Project;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remocao {
    pub projetos: Vec<Project>,
    /// Apagar o rascunho de conversa nova guardado para o projeto.
    pub limpar_rascunho: bool,
    /// A tela mostrava um rascunho deste projeto: navegar para o início.
    pub voltar_ao_inicio: bool,
}

/// `deleteProject` sem `force` + o que o hook faz depois. `conversas` são os projetos das conversas existentes;
/// `rascunho_aberto` é o projeto do rascunho na tela, se houver.
pub fn remover(projetos: &[Project], id: &str, conversas: &[&str], rascunho_aberto: Option<&str>) -> Result<Remocao, String> {
    let Some(projeto) = projetos.iter().find(|p| p.id == id) else {
        return Err(format!("Falha ao remover o projeto: {id} não está na lista."));
    };
    let n = conversas.iter().filter(|p| **p == id).count();
    if n > 0 {
        let qual = if n == 1 { "1 conversa".to_owned() } else { format!("{n} conversas") };
        return Err(format!("Falha ao remover o projeto: {} já tem {qual}. Apague ou mova antes.", projeto.title));
    }
    Ok(Remocao {
        projetos: projetos.iter().filter(|p| p.id != id).cloned().collect(),
        limpar_rascunho: true,
        voltar_ao_inicio: rascunho_aberto == Some(id),
    })
}
