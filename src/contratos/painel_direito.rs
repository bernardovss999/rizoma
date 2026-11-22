//! Fechar abas (superfícies) do painel direito como o T3: fechar uma, as outras, as da direita ou todas. O plano diz
//! o que confirmar antes (navegador que o agente está usando, terminais com processo), o que liberar depois (sessão
//! de prévia, sessões de terminal, conversa lateral que nunca rodou), a ordem (a ativa fecha por último, para o
//! painel não piscar por ela) e qual aba fica ativa.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `apps/web/src/hooks/useRightPanelSurfaceClose.ts`,
//! `apps/web/src/rightPanelStore.ts` (`closeSurface`), `components/ChatView.logic.ts`
//! (`agentControlledBrowserCloseConfirmation`) e `lib/terminalCloseConfirm.ts`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Superficie {
    /// Prévia/navegador; `recurso` é a aba da sessão (`None` = "browser:new").
    Previa { recurso: Option<String>, agente_controla: bool },
    Terminal { id: String, terminais: Vec<String>, ativo: String },
    ConversaLateral { id: String, conversa: String },
    /// Diff, arquivos, arquivo, PR, issue, aparelho: fechar não libera nada.
    Outra { id: String },
}

impl Superficie {
    pub fn id(&self) -> String {
        match self {
            Superficie::Previa { recurso: Some(r), .. } => format!("browser:{r}"),
            Superficie::Previa { recurso: None, .. } => "browser:new".into(),
            Superficie::Terminal { id, .. } | Superficie::ConversaLateral { id, .. } | Superficie::Outra { id } => id.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pedido<'a> {
    Uma(&'a str),
    Outras(&'a str),
    ADireita(&'a str),
    Todas,
}

/// O que o ambiente deixa fazer (escopos de autorização do T3). Local, tudo vale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permissoes {
    pub previa: bool,
    pub terminal: bool,
    pub conversa: bool,
}

impl Default for Permissoes {
    fn default() -> Self {
        Permissoes { previa: true, terminal: true, conversa: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Liberar {
    FecharPrevia(String),
    FecharTerminal(String),
    /// Apaga a conversa lateral só se ela nunca rodou (`onlyIfUnused`).
    ApagarConversaSeNaoUsada(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plano {
    /// Pergunta antes de fechar navegador que o agente controla (primeira confirmação).
    pub confirmar_navegador: Option<String>,
    /// Pergunta antes de fechar terminais (segunda confirmação), se o ajuste `confirmTerminalClose` estiver ligado.
    pub confirmar_terminais: Option<String>,
    /// Ids na ordem em que saem: a ativa por último.
    pub fechar: Vec<String>,
    pub liberar: Vec<Liberar>,
    /// A aba ativa depois de fechar tudo.
    pub ativa_depois: Option<String>,
}

/// `agentControlledBrowserCloseConfirmation`.
pub fn confirmacao_do_navegador(alvo: &[&Superficie]) -> Option<String> {
    let n = alvo.iter().filter(|s| matches!(s, Superficie::Previa { recurso: Some(_), agente_controla: true })).count();
    match n {
        0 => None,
        1 => Some("Fechar o navegador enquanto o agente o usa?\nO agente está controlando este navegador. Fechar pode interromper a ação em curso.".into()),
        n => Some(format!("Fechar {n} navegadores enquanto o agente os usa?\nO agente está controlando estes navegadores. Fechar pode interromper as ações em curso.")),
    }
}

/// `confirmTerminalClose`: um rótulo ou vários.
pub fn confirmacao_de_terminais(rotulos: &[String]) -> Option<String> {
    match rotulos {
        [] => None,
        [um] => Some(format!("Fechar o terminal \"{um}\"?\nIsso encerra o processo em execução e apaga o histórico dele.")),
        varios => {
            let lista: Vec<String> = varios.iter().map(|r| format!("\"{r}\"")).collect();
            Some(format!("Fechar {} terminais?\nIsso encerra os processos em execução e apaga os históricos: {}.", varios.len(), lista.join(", ")))
        }
    }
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

/// `useRightPanelSurfaceClose`: o plano de fechar `pedido` dentre `superficies`. `rotulo` dá o nome de um terminal.
pub fn planejar(superficies: &[Superficie], ativa: Option<&str>, pedido: Pedido, permissoes: Permissoes, rotulo: impl Fn(&str) -> String) -> Plano {
    let alvo: Vec<&Superficie> = match pedido {
        Pedido::Uma(id) => superficies.iter().filter(|s| s.id() == id).collect(),
        Pedido::Outras(id) => superficies.iter().filter(|s| s.id() != id).collect(),
        Pedido::ADireita(id) => match superficies.iter().position(|s| s.id() == id) {
            Some(i) => superficies[i + 1..].iter().collect(),
            None => Vec::new(),
        },
        Pedido::Todas => superficies.iter().collect(),
    };
    if alvo.is_empty() {
        return Plano { ativa_depois: ativa.map(str::to_owned), ..Plano::default() };
    }

    // Fechar uma só aba que não é prévia nem terminal não pergunta nada; terminal sozinho pergunta pela aba ativa
    // dele primeiro. Fechar várias pergunta do navegador e depois de todos os terminais.
    let sozinha_sem_previa = matches!(pedido, Pedido::Uma(_)) && !matches!(alvo[0], Superficie::Previa { .. });
    let confirmar_navegador = if sozinha_sem_previa { None } else { confirmacao_do_navegador(&alvo) };
    let rotulos: Vec<String> = if !permissoes.terminal {
        Vec::new()
    } else {
        alvo.iter()
            .flat_map(|s| match s {
                Superficie::Terminal { terminais, ativo, .. } if sozinha_sem_previa => {
                    std::iter::once(ativo.clone()).chain(terminais.iter().filter(|t| *t != ativo).cloned()).map(|t| rotulo(&t)).collect()
                }
                Superficie::Terminal { terminais, .. } => terminais.iter().map(|t| rotulo(t)).collect(),
                _ => Vec::new(),
            })
            .collect()
    };

    let mut ordem = alvo.clone();
    ordem.sort_by_key(|s| ativa.is_some_and(|a| s.id() == a));
    let fechar: Vec<String> = ordem.iter().map(|s| s.id()).collect();
    let mut liberar = Vec::new();
    for s in &ordem {
        match s {
            Superficie::Previa { recurso: Some(r), .. } if permissoes.previa => liberar.push(Liberar::FecharPrevia(r.clone())),
            Superficie::Terminal { terminais, .. } if permissoes.terminal => liberar.extend(terminais.iter().cloned().map(Liberar::FecharTerminal)),
            Superficie::ConversaLateral { conversa, .. } if permissoes.conversa => liberar.push(Liberar::ApagarConversaSeNaoUsada(conversa.clone())),
            _ => {}
        }
    }
    Plano {
        confirmar_navegador,
        confirmar_terminais: confirmacao_de_terminais(&rotulos),
        ativa_depois: ativa_depois(superficies, ativa, &fechar),
        fechar,
        liberar,
    }
}
