//! Caixa de entrada das conversas (T3 `packages/client-runtime/src/state/threadInbox.ts`).
//!
//! Uma conversa "trabalhando" fica na prateleira de trabalho; quando para, segura o lugar por 2 s
//! (uma continuação do orquestrador pode começar logo), a não ser que peça atenção, mude de lugar,
//! esteja fora da lista ou tenha terminado há mais de 60 s. Ao sair, ganha o carimbo de retorno que
//! ordena a caixa de entrada. O T3 usa um temporizador; aqui `tick(agora)` faz o papel dele e
//! `proximo_prazo()` diz quando chamá-lo.

use std::collections::{HashMap, HashSet};

use crate::contratos::formato_uso::parse_instant;

const WORKING_EXIT_GRACE_MS: i64 = 2_000;
const STALE_EXIT_MS: i64 = 60_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Run {
    pub run_id: String,
    pub status: String,
    pub requested_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Runtime {
    pub status: String,
    pub active_run_id: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InboxThread {
    pub id: String,
    pub environment_id: String,
    pub created_at: String,
    pub unsettled_at: Option<String>,
    pub latest_run: Option<Run>,
    pub latest_user_authored_message_at: Option<Option<String>>,
    pub has_actionable_proposed_plan: bool,
    pub has_pending_approvals: bool,
    pub has_pending_user_input: bool,
    pub pending_subagent_request: Option<String>,
    pub interaction_mode: String,
    pub runtime: Option<Runtime>,
    pub archived_at: Option<String>,
    pub deleted_at: Option<String>,
    pub pinned_at: Option<String>,
    pub settled_override: Option<String>,
    pub settled_at: Option<String>,
    pub snoozed_at: Option<String>,
    pub snoozed_until: Option<String>,
    pub active_order_key: Option<String>,
    pub pending_guest_message_count: u32,
}

fn status_ativo(s: &str) -> bool {
    matches!(s, "preparing" | "queued" | "starting" | "running" | "waiting")
}

/// `isThreadWorking`.
pub fn is_thread_working(t: &InboxThread) -> bool {
    if t.has_pending_approvals || t.has_pending_user_input || t.pending_subagent_request.is_some() {
        return false;
    }
    let rt = t.runtime.as_ref();
    if !rt.is_some_and(|r| status_ativo(&r.status)) && rt.map(|r| r.status.as_str()) != Some("idle") {
        return false;
    }
    let run_settled = t.latest_run.as_ref().is_some_and(|r| !status_ativo(&r.status) && rt.and_then(|x| x.active_run_id.as_ref()) != Some(&r.run_id));
    !(t.interaction_mode == "plan" && t.has_actionable_proposed_plan && run_settled)
}

/// `asLaunchingThread`: a conversa que o próprio cliente lança aparece como "preparando" até a primeira corrida.
pub fn as_launching_thread(t: &InboxThread) -> InboxThread {
    if t.latest_run.is_some() || t.runtime.is_some() {
        return t.clone();
    }
    InboxThread { runtime: Some(Runtime { status: "preparing".into(), active_run_id: None, last_error: None }), ..t.clone() }
}

fn ts(s: Option<&str>) -> i64 {
    s.and_then(parse_instant).unwrap_or(0)
}

fn mais_novo_primeiro(threads: &[InboxThread], chave: impl Fn(&InboxThread) -> i64) -> Vec<InboxThread> {
    let mut v: Vec<(i64, &InboxThread)> = threads.iter().map(|t| (chave(t), t)).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.id.cmp(&b.1.id)).then(a.1.environment_id.cmp(&b.1.environment_id)));
    v.into_iter().map(|(_, t)| t.clone()).collect()
}

/// `sortInboxThreadsByReturn`: criação, volta da prateleira, pedido, fim da corrida ou retorno observado.
pub fn sort_inbox_threads_by_return(threads: &[InboxThread], retorno: impl Fn(&InboxThread) -> Option<i64>) -> Vec<InboxThread> {
    mais_novo_primeiro(threads, |t| {
        let r = t.latest_run.as_ref();
        [ts(Some(&t.created_at)), ts(t.unsettled_at.as_deref()), ts(r.and_then(|r| r.requested_at.as_deref())), ts(r.and_then(|r| r.completed_at.as_deref())), retorno(t).unwrap_or(0)].into_iter().max().unwrap_or(0)
    })
}

/// `sortWorkingThreadsBySend`: pela última mensagem que o usuário mandou, não por corridas depois.
pub fn sort_working_threads_by_send(threads: &[InboxThread]) -> Vec<InboxThread> {
    mais_novo_primeiro(threads, |t| {
        let enviada = match &t.latest_user_authored_message_at {
            Some(v) => v.clone(),
            None => t.latest_run.as_ref().and_then(|r| r.requested_at.clone()),
        };
        ts(Some(&t.created_at)).max(ts(enviada.as_deref()))
    })
}

fn adiada(t: &InboxThread, agora: i64) -> bool {
    let Some(ate) = t.snoozed_until.as_deref().and_then(parse_instant) else { return false };
    if ate <= agora {
        return false;
    }
    let levantou_a_mao = t.has_pending_approvals || (t.has_pending_user_input && t.snoozed_at.is_none());
    !levantou_a_mao
}

#[derive(Clone, Debug)]
struct Estado {
    working: bool,
    deadline: Option<i64>,
    placement: Option<String>,
}

/// O resultado fixo de uma observação (listas montadas com ele continuam válidas).
#[derive(Clone, Debug, Default)]
pub struct Observacao {
    working: HashMap<String, bool>,
    returns: HashMap<String, i64>,
    desligado: bool,
}

impl Observacao {
    pub fn is_working(&self, t: &InboxThread) -> bool {
        if self.desligado {
            return is_thread_working(t);
        }
        self.working.get(&chave(t)).copied().unwrap_or_else(|| is_thread_working(t))
    }
    pub fn returned_at(&self, t: &InboxThread) -> Option<i64> {
        self.returns.get(&chave(t)).copied()
    }
}

fn chave(t: &InboxThread) -> String {
    format!("{}:{}", t.environment_id, t.id)
}

/// `createInboxReturnTracker`.
#[derive(Debug, Default)]
pub struct RastreadorRetorno {
    estados: HashMap<String, Estado>,
    retornos: HashMap<String, i64>,
    versao: u64,
}

impl RastreadorRetorno {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn versao(&self) -> u64 {
        self.versao
    }

    /// Quando o próximo prazo de 2 s vence (para agendar o `tick`).
    pub fn proximo_prazo(&self) -> Option<i64> {
        self.estados.values().filter_map(|e| e.deadline).min()
    }

    /// O temporizador: vence os prazos até `agora`; `true` quando algo mudou (avisar a tela).
    pub fn tick(&mut self, agora: i64) -> bool {
        let mut mudou = false;
        for (k, e) in self.estados.iter_mut() {
            if e.deadline.is_some_and(|d| d <= agora) {
                e.working = false;
                e.deadline = None;
                self.retornos.insert(k.clone(), agora);
                mudou = true;
            }
        }
        if mudou {
            self.versao += 1;
        }
        mudou
    }

    /// `observe`: `None` desliga e esquece tudo.
    pub fn observe(&mut self, threads: Option<&[InboxThread]>, agora: i64) -> Observacao {
        let Some(threads) = threads else {
            self.estados.clear();
            self.retornos.clear();
            return Observacao { desligado: true, ..Default::default() };
        };
        self.tick(agora);
        let mut presentes = HashSet::new();
        for t in threads {
            let k = chave(t);
            presentes.insert(k.clone());
            let anterior = self.estados.get(&k).cloned();
            let atual = is_thread_working(t);
            let lugar = (atual || anterior.as_ref().is_some_and(|a| a.working))
                .then(|| format!("{:?}", (&t.archived_at, &t.deleted_at, &t.pinned_at, &t.settled_override, &t.settled_at, &t.snoozed_at, &t.snoozed_until, &t.active_order_key)));
            let pede_atencao = t.has_pending_approvals
                || t.has_pending_user_input
                || t.pending_subagent_request.is_some()
                || t.pending_guest_message_count > 0
                || (t.interaction_mode == "plan" && t.has_actionable_proposed_plan)
                || t.runtime.as_ref().is_some_and(|r| r.last_error.is_some())
                || t.latest_run.as_ref().is_some_and(|r| r.status == "failed");
            let mudou_lugar = anterior.as_ref().is_some_and(|a| a.placement != lugar);
            let fora = t.archived_at.is_some() || t.deleted_at.is_some() || t.pinned_at.is_some() || t.settled_override.as_deref() == Some("settled") || adiada(t, agora);
            let terminou_ha_muito = t.latest_run.as_ref().and_then(|r| r.completed_at.as_deref()).and_then(parse_instant).is_some_and(|e| e <= agora - STALE_EXIT_MS);
            let prazo = (!atual && anterior.as_ref().is_some_and(|a| a.working) && !pede_atencao && !mudou_lugar && !fora && !terminou_ha_muito)
                .then(|| anterior.as_ref().and_then(|a| a.deadline).unwrap_or(agora + WORKING_EXIT_GRACE_MS));
            let working = atual || prazo.is_some_and(|d| d > agora);
            if anterior.as_ref().is_some_and(|a| a.working) && !working {
                self.retornos.insert(k.clone(), agora);
            }
            self.estados.insert(k, Estado { working, deadline: if working { prazo } else { None }, placement: lugar });
        }
        self.estados.retain(|k, _| presentes.contains(k));
        self.retornos.retain(|k, _| presentes.contains(k));
        Observacao { working: self.estados.iter().map(|(k, e)| (k.clone(), e.working)).collect(), returns: self.retornos.clone(), desligado: false }
    }

    pub fn is_working(&self, t: &InboxThread) -> bool {
        self.estados.get(&chave(t)).map(|e| e.working).unwrap_or_else(|| is_thread_working(t))
    }

    pub fn returned_at(&self, t: &InboxThread) -> Option<i64> {
        self.retornos.get(&chave(t)).copied()
    }
}
