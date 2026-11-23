//! Painéis proativos: o painel direito abre sozinho quando há algo novo para ver (um pedido de
//! mudança ligado à conversa ou o diff de um turno que acabou de concluir). Um painel que o
//! usuário abriu ou fechou depois vence (a revisão da ação do usuário vai junto em cada abertura).
//!
//! Portions adapted from t3code (`apps/web/src/hooks/useProactivePanels.ts`, as funções proativas
//! de `apps/web/src/components/ChatView.logic.ts` e `checkpointFileTotals` de
//! `packages/client-runtime/src/state/threadCheckpoints.ts`), Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::pedidos_conversa::PedidoLigadoLegado;
use std::collections::HashMap;

/// Um arquivo mudado num checkpoint de turno.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArquivoCheckpoint {
    pub path: String,
    pub kind: String,
    pub additions: u64,
    pub deletions: u64,
}

/// `OrchestrationV2CheckpointFileTotals`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TotaisCheckpoint {
    pub count: u64,
    pub additions: u64,
    pub deletions: u64,
}

/// O resumo do diff de um turno (`TurnDiffSummary`, só o que a decisão lê).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumoDiffTurno {
    pub run_id: String,
    /// `ready`, `missing`, `error` ou `stale`.
    pub status: String,
    /// Um prefixo dos arquivos quando `files_total` existe.
    pub files: Vec<ArquivoCheckpoint>,
    pub files_total: Option<TotaisCheckpoint>,
}

/// `checkpointFileTotals`: o total guardado, ou a soma dos arquivos.
pub fn checkpoint_file_totals(files: &[ArquivoCheckpoint], files_total: Option<TotaisCheckpoint>) -> TotaisCheckpoint {
    if let Some(t) = files_total {
        return t;
    }
    TotaisCheckpoint {
        count: files.len() as u64,
        additions: files.iter().map(|f| f.additions).sum(),
        deletions: files.iter().map(|f| f.deletions).sum(),
    }
}

/// `ProactivePanelObservation`. `None` em `running_turn_id`/`target_key` é o `undefined` do T3
/// (nada observado ainda); `Some(None)` é o `null`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservacaoPainel {
    pub thread_key: String,
    pub running_turn_id: Option<Option<String>>,
    pub target_key: Option<Option<String>>,
    pub user_action_turn_id: Option<String>,
    pub user_action_revision: u64,
}

/// `observeProactivePanelUserChoice`: um turno novo na mesma conversa renova a revisão do usuário;
/// outra conversa recomeça a observação.
pub fn observe_proactive_panel_user_choice(
    anterior: Option<&ObservacaoPainel>,
    thread_key: &str,
    running_turn_id: Option<&str>,
    user_action_revision: u64,
) -> ObservacaoPainel {
    let mesma = anterior.filter(|a| a.thread_key == thread_key);
    let turno_novo = match (mesma, running_turn_id) {
        (Some(a), Some(r)) => a.user_action_turn_id.as_deref() != Some(r),
        _ => false,
    };
    ObservacaoPainel {
        thread_key: thread_key.into(),
        running_turn_id: mesma.and_then(|a| a.running_turn_id.clone()),
        target_key: mesma.and_then(|a| a.target_key.clone()),
        user_action_turn_id: running_turn_id.map(String::from).or_else(|| mesma.and_then(|a| a.user_action_turn_id.clone())),
        user_action_revision: match mesma {
            Some(a) if !turno_novo => a.user_action_revision,
            _ => user_action_revision,
        },
    }
}

/// `shouldOpenProactivePullRequest`.
pub fn should_open_proactive_pull_request(anterior: Option<Option<&str>>, alvo: Option<&str>) -> bool {
    match alvo {
        None => false,
        Some(a) => anterior != Some(Some(a)),
    }
}

/// O que está aberto no painel direito (só o que a retomada do pedido lê).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuperficieAberta {
    pub kind: String,
    pub project_id: String,
    pub repository: String,
    pub number: u64,
}

/// `shouldRetargetThreadPullRequestPanel`: o painel mostra o pedido ligado antes e a conversa
/// passou a outro: o painel segue o novo.
pub fn should_retarget_thread_pull_request_panel(
    anterior: Option<&PedidoLigadoLegado>,
    atual: Option<&PedidoLigadoLegado>,
    superficie: Option<&SuperficieAberta>,
) -> bool {
    let (Some(p), Some(c), Some(s)) = (anterior, atual, superficie) else { return false };
    if s.kind != "pull-request" {
        return false;
    }
    let repo = p.repository.to_lowercase();
    (p.project_id != c.project_id || repo != c.repository.to_lowercase() || p.number != c.number)
        && s.project_id == p.project_id
        && s.repository.to_lowercase() == repo
        && s.number == p.number
}

/// `shouldOpenProactiveTurnDiff`.
pub fn should_open_proactive_turn_diff(
    anterior_rodando: Option<Option<&str>>,
    rodando: Option<&str>,
    assentado: Option<&str>,
    turno_concluido: bool,
) -> bool {
    rodando.is_none()
        && turno_concluido
        && assentado.is_some()
        && match anterior_rodando {
            None => true,
            Some(a) => assentado == a,
        }
}

/// `resolveProactiveTurnDiffAction`: `defer` enquanto falta checkpoint ou o repositório; abre com
/// três arquivos ou cinquenta linhas.
pub fn resolve_proactive_turn_diff_action(checkpoint: Option<&ResumoDiffTurno>, is_git_repo: Option<bool>) -> &'static str {
    let Some(c) = checkpoint.filter(|c| c.status != "missing") else { return "defer" };
    let Some(git) = is_git_repo else { return "defer" };
    if !git || c.status != "ready" || c.files.is_empty() {
        return "ignore";
    }
    let t = checkpoint_file_totals(&c.files, c.files_total);
    if t.count >= 3 || t.additions + t.deletions >= 50 {
        "open"
    } else {
        "ignore"
    }
}

/// O que o painel proativo pode abrir.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SuperficieProativa {
    /// `pullRequestSurface(link)`.
    PullRequest(PedidoLigadoLegado),
    /// `{ id: "pull-requests", kind: "pull-requests" }`.
    PullRequests,
    Diff { turn_id: String },
}

/// O painel direito, como o gancho o usa (`useRightPanelStore` e `useDiffPanelStore`).
pub trait PainelDireitoProativo {
    fn user_action_revision(&self) -> u64;
    fn superficie_ativa(&self) -> Option<SuperficieAberta>;
    /// `openProactive`: `false` quando uma escolha do usuário depois da revisão vence.
    fn open_proactive(&mut self, superficie: SuperficieProativa, revisao: u64, seguir: bool) -> bool;
    /// `selectGitScope(thread, "branch")`.
    fn select_git_scope_branch(&mut self);
}

/// A entrada do gancho a cada mudança.
#[derive(Clone, Debug, Default)]
pub struct EntradaProativa {
    /// `None` para rascunhos e enquanto a conversa não está disponível.
    pub thread_key: Option<String>,
    pub enabled: bool,
    pub settings_hydrated: bool,
    pub thread_detail_loading: bool,
    pub running_turn_id: Option<String>,
    /// `(runId, status)`.
    pub latest_run: Option<(String, String)>,
    pub latest_run_settled: bool,
    pub turn_diff_summaries: Vec<ResumoDiffTurno>,
    pub is_git_repo: Option<bool>,
    pub linked_pull_request: Option<PedidoLigadoLegado>,
    pub has_linked_pull_request_detail: bool,
    pub pull_requests_key: Option<String>,
    pub pull_requests_capability_known: bool,
    pub supports_pull_requests: bool,
    pub pull_requests_surface_available: bool,
    pub visible_pull_request_count: usize,
}

/// O estado do gancho: a observação (o `useRef`) e os links vistos por conversa (o mapa do módulo,
/// que sobrevive à troca de tela até recarregar).
#[derive(Default)]
pub struct PaineisProativos {
    pub observacao: Option<ObservacaoPainel>,
    pub pedidos_vistos: HashMap<String, Option<PedidoLigadoLegado>>,
}

impl PaineisProativos {
    /// O efeito do gancho. Devolve `true` quando abriu o diff (o `onDiffPanelOpen` do T3).
    pub fn passo(&mut self, e: &EntradaProativa, painel: &mut dyn PainelDireitoProativo) -> bool {
        let Some(thread_key) = e.thread_key.clone() else {
            self.observacao = None;
            return false;
        };
        let obs = observe_proactive_panel_user_choice(self.observacao.as_ref(), &thread_key, e.running_turn_id.as_deref(), painel.user_action_revision());
        self.observacao = Some(obs.clone());
        let anterior_rodando = obs.running_turn_id.clone();
        let anterior_alvo = obs.target_key.clone();
        let revisao = obs.user_action_revision;
        let aberta = painel.superficie_ativa();
        let pedido_anterior = self.pedidos_vistos.get(&thread_key).cloned().flatten();
        // Um link ausente durante o carregamento não apaga o último visto.
        if e.linked_pull_request.is_some() || !e.thread_detail_loading {
            self.pedidos_vistos.insert(thread_key.clone(), e.linked_pull_request.clone());
        }
        let seguir = should_retarget_thread_pull_request_panel(pedido_anterior.as_ref(), e.linked_pull_request.as_ref(), aberta.as_ref());
        // Seguir o pedido selecionado não abre painel novo: vale mesmo com os proativos desligados.
        if seguir {
            if let Some(l) = &e.linked_pull_request {
                painel.open_proactive(SuperficieProativa::PullRequest(l.clone()), revisao, true);
            }
        }
        if !e.settings_hydrated {
            return false;
        }

        let elegivel_link = e.enabled
            && should_open_proactive_pull_request(anterior_alvo.as_ref().map(|o| o.as_deref()), e.pull_requests_key.as_deref());
        let adiar_link = elegivel_link && !e.pull_requests_capability_known;
        let mut obs = obs;
        obs.target_key = if adiar_link { Some(anterior_alvo.clone().flatten()) } else { Some(e.pull_requests_key.clone()) };
        self.observacao = Some(obs.clone());
        if elegivel_link && e.pull_requests_capability_known {
            if !seguir
                && e.pull_requests_surface_available
                && (e.visible_pull_request_count > 1 || !e.has_linked_pull_request_detail || !e.supports_pull_requests)
            {
                painel.open_proactive(SuperficieProativa::PullRequests, revisao, false);
            } else if !seguir && e.supports_pull_requests {
                if let Some(l) = &e.linked_pull_request {
                    painel.open_proactive(SuperficieProativa::PullRequest(l.clone()), revisao, false);
                }
            }
        }
        if e.thread_detail_loading {
            return false;
        }

        let assentado = if e.latest_run_settled { e.latest_run.as_ref().map(|(id, _)| id.clone()) } else { None };
        let concluido = e.latest_run.as_ref().is_some_and(|(_, s)| s == "completed");
        let recem = if should_open_proactive_turn_diff(anterior_rodando.as_ref().map(|o| o.as_deref()), e.running_turn_id.as_deref(), assentado.as_deref(), concluido) {
            assentado
        } else {
            None
        };
        let elegivel_fim = e.enabled
            && recem.is_some()
            && !(e.pull_requests_key.is_some() && (!e.pull_requests_capability_known || e.supports_pull_requests || e.pull_requests_surface_available));
        let checkpoint = if elegivel_fim { e.turn_diff_summaries.iter().find(|c| Some(&c.run_id) == recem.as_ref()) } else { None };
        let acao = if elegivel_fim { resolve_proactive_turn_diff_action(checkpoint, e.is_git_repo) } else { "ignore" };
        // Preserva a elegibilidade de primeira entrada enquanto capacidades, checkpoint ou repositório carregam.
        obs.running_turn_id = if acao == "defer" || adiar_link { anterior_rodando } else { Some(e.running_turn_id.clone()) };
        self.observacao = Some(obs);
        let Some(turno) = recem.filter(|_| acao == "open") else { return false };
        if !painel.open_proactive(SuperficieProativa::Diff { turn_id: turno }, revisao, false) {
            return false;
        }
        painel.select_git_scope_branch();
        true
    }
}
