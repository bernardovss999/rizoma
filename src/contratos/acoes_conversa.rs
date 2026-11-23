//! Ações de conversa do T3 que não dependem de tela:
//! - `apps/web/src/lib/chatThreadActions.ts` (nova conversa a partir do contexto, seleção de modelo herdada,
//!   "conversa já começou");
//! - `apps/web/src/lib/sideChatPane.ts` (conversa lateral abre como aba da conversa mãe);
//! - `apps/web/src/lib/revealThreadTerminal.ts` (revelar terminal: aba existente do painel ou gaveta);
//! - `apps/web/src/state/paginatedBranches.ts` ("carregando mais ramos" só com cursor novo sem valor).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::modelos::ModelSelection;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefProjeto {
    pub ambiente: String,
    pub projeto: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefConversa {
    pub ambiente: String,
    pub conversa: String,
}

/// `resolveNewDraftStartFromOrigin`: só worktree nova parte da origem, e só com o ajuste ligado.
pub fn resolve_new_draft_start_from_origin(modo_worktree: bool, novas_worktrees_partem_da_origem: bool) -> bool {
    modo_worktree && novas_worktrees_partem_da_origem
}

/// `resolveNewThreadModelSelectionOverride`: o padrão do projeto vence; a seleção carregada não volta para o
/// mesmo rascunho de onde saiu.
pub fn resolve_new_thread_model_selection_override(
    padrao_projeto: Option<&ModelSelection>,
    carregada: Option<&ModelSelection>,
    rascunho_origem: Option<&str>,
    rascunho_destino: &str,
) -> Option<ModelSelection> {
    if let Some(p) = padrao_projeto {
        return Some(p.clone());
    }
    if rascunho_origem == Some(rascunho_destino) {
        return None;
    }
    carregada.cloned()
}

/// Estado do rascunho que importa para a seleção de modelo.
#[derive(Clone, Debug, Default)]
pub struct SelecaoRascunho {
    pub provedor_ativo: Option<String>,
    pub selecao_por_provedor: Vec<(String, ModelSelection)>,
    pub explicita: bool,
}

/// `hasExplicitComposerModelSelection`.
pub fn has_explicit_composer_model_selection(r: Option<&SelecaoRascunho>) -> bool {
    let Some(r) = r else { return false };
    let Some(ativo) = r.provedor_ativo.as_deref() else { return false };
    r.explicita && r.selecao_por_provedor.iter().any(|(p, _)| p == ativo)
}

/// `threadHasStarted`: tem execução, itens ou runtime.
pub fn thread_has_started(tem_execucao: bool, itens: usize, tem_runtime: bool) -> bool {
    tem_execucao || itens > 0 || tem_runtime
}

/// `draftModelSelectionApplies`: a semente do rascunho vale até a conversa começar; depois só se o usuário escolheu.
pub fn draft_model_selection_applies(explicita: Option<bool>, conversa_comecou: bool) -> bool {
    !conversa_comecou || explicita == Some(true)
}

/// `resolveThreadActionProjectRef`: conversa ativa, senão rascunho ativo, senão o projeto padrão.
pub fn resolve_thread_action_project_ref(
    conversa_ativa: Option<&RefProjeto>,
    rascunho_ativo: Option<&RefProjeto>,
    padrao: Option<&RefProjeto>,
) -> Option<RefProjeto> {
    conversa_ativa.or(rascunho_ativo).or(padrao).cloned()
}

/// `startNewThreadFromContext`: chama `nova` com o projeto resolvido; `false` quando não há projeto.
pub fn start_new_thread_from_context(
    conversa_ativa: Option<&RefProjeto>,
    rascunho_ativo: Option<&RefProjeto>,
    padrao: Option<&RefProjeto>,
    nova: impl FnOnce(RefProjeto),
) -> bool {
    match resolve_thread_action_project_ref(conversa_ativa, rascunho_ativo, padrao) {
        Some(p) => {
            nova(p);
            true
        }
        None => false,
    }
}

/// Para onde abrir uma conversa (`resolveThreadOpenRoute`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RotaAbertura {
    pub rota: RefConversa,
    /// Conversa lateral a abrir como aba da mãe (id da aba: `side-chat:<conversa>`).
    pub aba_lateral: Option<String>,
}

pub fn side_chat_surface_id(conversa: &str) -> String {
    format!("side-chat:{conversa}")
}

/// Conversa lateral vira aba da mãe e a rota é a mãe; as outras abrem nelas mesmas.
pub fn resolve_thread_open_route(r: &RefConversa, lateral: bool, mae: Option<&str>) -> RotaAbertura {
    match mae.filter(|_| lateral) {
        Some(m) => RotaAbertura {
            rota: RefConversa { ambiente: r.ambiente.clone(), conversa: m.to_owned() },
            aba_lateral: Some(side_chat_surface_id(&r.conversa)),
        },
        None => RotaAbertura { rota: r.clone(), aba_lateral: None },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbaTerminal {
    pub id: String,
    pub terminais: Vec<String>,
    pub ativo: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PainelTerminais {
    pub aberto: bool,
    pub aba_ativa: Option<String>,
    pub abas: Vec<AbaTerminal>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GavetaTerminais {
    pub aberta: bool,
    pub terminais: Vec<String>,
    pub ativo: Option<String>,
}

/// `revealThreadTerminal`: se uma aba do painel já tem o terminal, reabre o painel nela com o terminal ativo;
/// senão garante o terminal na gaveta, aberta e ativo. Devolve o terminal a focar.
pub fn reveal_thread_terminal(painel: &mut PainelTerminais, gaveta: &mut GavetaTerminais, terminal: &str) -> String {
    if let Some(aba) = painel.abas.iter_mut().find(|a| a.terminais.iter().any(|t| t == terminal)) {
        aba.ativo = Some(terminal.to_owned());
        painel.aba_ativa = Some(aba.id.clone());
        painel.aberto = true;
        return terminal.to_owned();
    }
    if !gaveta.terminais.iter().any(|t| t == terminal) {
        gaveta.terminais.push(terminal.to_owned());
    }
    gaveta.aberta = true;
    gaveta.ativo = Some(terminal.to_owned());
    terminal.to_owned()
}

/// Uma página de ramos: `aguardando` = recarregando; `tem_valor` = já chegou resultado.
#[derive(Clone, Copy, Debug)]
pub struct PaginaRamos {
    pub aguardando: bool,
    pub tem_valor: bool,
}

/// `isPaginatedBranchesNextPagePending`: mais de uma página e a última esperando sem valor. Recarga da
/// primeira página em segundo plano não conta como "carregando mais".
pub fn is_paginated_branches_next_page_pending(paginas: &[PaginaRamos]) -> bool {
    paginas.len() > 1 && paginas.last().is_some_and(|p| p.aguardando && !p.tem_valor)
}
