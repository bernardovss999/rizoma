//! Conversa nova como o T3: o projeto padrão é o último usado (se ainda existe e não foi arquivado), senão o
//! primeiro na ordem preferida da barra lateral; e abrir o rascunho depois de uma espera (ler o arquivo de projeto)
//! desiste se a pessoa foi para outra tela ou o projeto sumiu, reaproveita o rascunho que outro caminho abriu nesse
//! meio-tempo e nunca escreve o pedido por cima do texto que a pessoa já digitou.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useHandleNewThread.ts`
//! (`resolveDefaultProjectRef`, `useNewThreadHandler`) e `components/Sidebar.logic.ts` (`orderItemsByPreferredIds`).

use std::collections::{HashMap, HashSet};

/// `orderItemsByPreferredIds`: os itens das chaves preferidas na ordem delas (cada item uma vez), depois o resto.
pub fn ordenar_por_preferencia<T: Clone>(itens: &[T], preferidas: &[String], chaves: impl Fn(&T) -> Vec<String>) -> Vec<T> {
    if preferidas.is_empty() {
        return itens.to_vec();
    }
    let mut por_chave: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, item) in itens.iter().enumerate() {
        let unicas: HashSet<String> = chaves(item).into_iter().collect();
        for k in unicas {
            por_chave.entry(k).or_default().push(i);
        }
    }
    let mut usados = HashSet::new();
    let mut out = Vec::new();
    for k in preferidas {
        if let Some(i) = por_chave.get(k).and_then(|v| v.iter().copied().find(|i| !usados.contains(i))) {
            usados.insert(i);
            out.push(itens[i].clone());
        }
    }
    out.extend(itens.iter().enumerate().filter(|(i, _)| !usados.contains(i)).map(|(_, t)| t.clone()));
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjetoDoAmbiente {
    pub id: String,
    pub ambiente: String,
    pub pasta: String,
    pub arquivado: bool,
}

impl ProjetoDoAmbiente {
    /// `scopedProjectKey`: `ambiente:projeto`.
    pub fn chave(&self) -> String {
        format!("{}:{}", self.ambiente, self.id)
    }
}

/// `resolveDefaultProjectRef`: (ambiente, projeto). Sem o último usado e com o recurso ainda carregando, `None`.
pub fn projeto_padrao(projetos: &[ProjetoDoAmbiente], ordem: &[String], ultimo: Option<&str>, recurso_pronto: bool) -> Option<(String, String)> {
    if let Some(p) = projetos.iter().find(|p| !p.arquivado && Some(p.chave().as_str()) == ultimo) {
        return Some((p.ambiente.clone(), p.id.clone()));
    }
    if !recurso_pronto {
        return None;
    }
    let vivos: Vec<ProjetoDoAmbiente> = projetos.iter().filter(|p| !p.arquivado).cloned().collect();
    // A preferência antiga guardava a pasta do projeto; continua valendo.
    let ordenados = ordenar_por_preferencia(&vivos, ordem, |p| vec![p.chave(), format!("cwd:{}", p.pasta)]);
    ordenados.first().map(|p| (p.ambiente.clone(), p.id.clone()))
}

/// O que se sabe quando a espera acabou.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DepoisDaEspera {
    /// A tela mudou desde o pedido (a pessoa foi para outro lugar).
    pub saiu_da_tela: bool,
    /// A tela agora mostra um rascunho deste projeto que outro caminho abriu.
    pub rascunho_na_tela: Option<String>,
    pub projeto_existe: bool,
    /// O rascunho que o projeto já tem: (id, tem texto digitado).
    pub rascunho_do_projeto: Option<(String, bool)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Abertura {
    Desistir,
    /// Já está na tela: não navega de novo.
    JaAberto(String),
    /// Usa o rascunho do projeto; `semear` diz se o pedido entra (só em rascunho vazio). Navega depois.
    Reaproveitar { rascunho: String, semear: bool },
    /// Cria um rascunho novo; o pedido entra antes de navegar.
    Criar { semear: bool },
}

/// `useNewThreadHandler` depois da espera.
pub fn decidir(espera: &DepoisDaEspera, tem_pedido: bool) -> Abertura {
    if let Some(r) = &espera.rascunho_na_tela {
        return Abertura::JaAberto(r.clone());
    }
    if espera.saiu_da_tela || !espera.projeto_existe {
        return Abertura::Desistir;
    }
    match &espera.rascunho_do_projeto {
        Some((id, tem_texto)) => Abertura::Reaproveitar { rascunho: id.clone(), semear: tem_pedido && !tem_texto },
        None => Abertura::Criar { semear: tem_pedido },
    }
}

/// `offersWorkspaceModes` (T3 #41269): a conversa nova escolhe entre a pasta atual e uma worktree nova só
/// com projeto de git. "Sem projeto" nunca tem git, mesmo enquanto o estado ainda carrega.
pub fn offers_workspace_modes(is_scratch_project: bool, is_git_repo: bool, tracks_git_repositories: bool) -> bool {
    !is_scratch_project && (is_git_repo || tracks_git_repositories)
}
