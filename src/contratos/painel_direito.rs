//! Fechar abas (superfícies) do painel direito como o T3: fechar uma, as outras, as da direita ou todas. O plano diz
//! o que confirmar antes (navegador que o agente está usando, terminais com processo), o que liberar depois (sessão
//! de prévia, sessões de terminal, conversa lateral que nunca rodou), a ordem (a ativa fecha por último, para o
//! painel não piscar por ela) e qual aba fica ativa.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useRightPanelSurfaceClose.ts`,
//! `apps/web/src/rightPanelStore.ts` (`closeSurface`), `components/ChatView.logic.ts`
//! (`agentControlledBrowserCloseConfirmation`) e `lib/terminalCloseConfirm.ts`.

/// O que o app tem para fechar: toda aba do painel é fixa e não prende nada (o terminal mora embaixo e a prévia é só um
/// endereço), então só existe a superfície "outra": fechar não libera nada nem pergunta nada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Superficie {
    Outra { id: String },
}

impl Superficie {
    pub fn id(&self) -> String {
        match self {
            Superficie::Outra { id } => id.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pedido {
    Todas,
}

/// O que o ambiente deixa fazer. Local, tudo vale; não há o que restringir.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Permissoes;

/// Nada se libera ao fechar uma aba deste app (enum vazio de propósito).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Liberar {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plano {
    pub confirmar_navegador: Option<String>,
    pub confirmar_terminais: Option<String>,
    /// Ids na ordem em que saem: a ativa por último.
    pub fechar: Vec<String>,
    pub liberar: Vec<Liberar>,
    /// A aba ativa depois de fechar tudo.
    pub ativa_depois: Option<String>,
}

/// `closeSurface` do painel, repetido para cada aba: a ativa cai para a vizinha da mesma posição.
fn ativa_depois(superficies: &[Superficie], ativa: Option<&str>, fechar: &[String]) -> Option<String> {
    let mut ids: Vec<String> = superficies.iter().map(Superficie::id).collect();
    let mut atual = ativa.map(str::to_owned);
    for id in fechar {
        let Some(index) = ids.iter().position(|x| x == id) else { continue };
        ids.remove(index);
        if atual.as_deref() == Some(id.as_str()) {
            atual = if ids.is_empty() { None } else { Some(ids[index.min(ids.len() - 1)].clone()) };
        }
    }
    atual
}

/// `useRightPanelSurfaceClose`: o plano de fechar todas as abas, a ativa por último.
pub fn planejar(superficies: &[Superficie], ativa: Option<&str>, _pedido: Pedido, _permissoes: Permissoes, _rotulo: impl Fn(&str) -> String) -> Plano {
    if superficies.is_empty() {
        return Plano { ativa_depois: ativa.map(str::to_owned), ..Plano::default() };
    }
    let mut ordem: Vec<&Superficie> = superficies.iter().collect();
    ordem.sort_by_key(|s| ativa.is_some_and(|a| s.id() == a));
    let fechar: Vec<String> = ordem.iter().map(|s| s.id()).collect();
    Plano { ativa_depois: ativa_depois(superficies, ativa, &fechar), fechar, ..Plano::default() }
}
