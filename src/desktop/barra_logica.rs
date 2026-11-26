//! Regras puras da barra lateral, portadas de `apps/web/src/components/Sidebar.logic.ts` do t3code:
//! estado da thread (`resolveSidebarThreadStatus`, `resolveThreadStatusPill`, `hasUnseenCompletion`),
//! busca (`searchSidebarThreads`), ordenação (`sortThreadsForSidebar`) e idade (`relative_time`).
//! Sem egui: tudo aqui roda em teste.

use crate::t3::keys::{fold, fold_query, rank};
use crate::t3::timeline::relative_time;
use crate::threads::{Role, Thread};

/// O que a thread está fazendo, do mais urgente ao mais calmo (a ordem do `enum` é a da urgência).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// O agente espera uma autorização ("Pending Approval").
    Approval,
    /// O agente fez uma pergunta e espera a resposta ("Awaiting Input").
    Awaiting,
    /// Rodando um turno ("Working").
    Working,
    /// O último turno falhou ("Failed").
    Failed,
    /// Plano pronto para revisar, ainda não visto ("Plan Ready").
    PlanReady,
    /// Terminou e a pessoa ainda não abriu ("Completed").
    Unread,
    /// Nada a avisar.
    Ready,
}

impl Status {
    pub fn label(self) -> Option<&'static str> {
        match self {
            Status::Approval => Some("Aguardando aprovação"),
            Status::Awaiting => Some("Aguardando resposta"),
            Status::Working => Some("Trabalhando"),
            Status::Failed => Some("Falhou"),
            Status::PlanReady => Some("Plano pronto"),
            Status::Unread => Some("Concluída"),
            Status::Ready => None,
        }
    }
}

/// Rótulo de acessibilidade da linha (T3 `resolveSidebarRowAccessibility`): título, estado e se está fixada.
pub fn row_label(title: &str, status: Status, pinned: bool) -> String {
    let mut label = title.to_owned();
    if let Some(state) = status.label() {
        label = format!("{label}, {}", state.to_lowercase());
    }
    if pinned {
        label.push_str(", fixada");
    }
    label
}

/// Entradas do estado: o que a janela sabe da thread agora.
#[derive(Clone, Copy, Debug, Default)]
pub struct StatusInput {
    pub running: bool,
    pub approval: bool,
    pub awaiting: bool,
    pub failed: bool,
    /// A última atividade é posterior à última vez em que a pessoa abriu a thread.
    pub unseen: bool,
    pub plan_mode: bool,
    /// A última mensagem é do agente (há o que ler).
    pub answered: bool,
}

/// Mesma precedência do t3code: aprovação, trabalhando, falha não vista, plano pronto, concluída não vista.
pub fn resolve_status(input: StatusInput) -> Status {
    if input.approval {
        Status::Approval
    } else if input.awaiting && !input.running {
        Status::Awaiting
    } else if input.running {
        Status::Working
    } else if input.failed && input.unseen {
        // Uma falha que a pessoa já abriu assenta em "pronta", como no t3code (`resolveSidebarRowStatus`).
        Status::Failed
    } else if input.unseen && input.answered && input.plan_mode && !input.failed {
        Status::PlanReady
    } else if input.unseen && input.answered && !input.failed {
        Status::Unread
    } else {
        Status::Ready
    }
}

/// T3 #41365: "Marcar como não lida" só com uma execução concluída e nada rodando.
pub fn pode_marcar_nao_lida(thread: &Thread, running: bool) -> bool {
    !running && thread.messages.iter().any(|m| m.role == Role::Agent && m.ok.is_some())
}

/// T3 #33057: "Adicionar projeto" no seletor de projetos abre a paleta já no primeiro item desse grupo.
pub fn indice_adicionar_projeto<A>(itens: &[(&'static str, String, String, A)]) -> usize {
    itens.iter().position(|item| item.0 == "Adicionar projeto").unwrap_or(0)
}

/// Monta as entradas a partir da thread. `seen_ms` é a data (ms) da última visita; `None` = nunca observada.
pub fn status_of(thread: &Thread, running: bool, approval: bool, seen_ms: Option<u64>) -> Status {
    let unseen = seen_ms.is_some_and(|seen| stamp_to_ms(&thread.updated) > seen);
    resolve_status(StatusInput {
        running,
        approval,
        awaiting: !running && thread.messages.last().is_some_and(|m| m.role == Role::Agent && m.ok.is_some() && !m.questions.is_empty()),
        failed: thread.failed(),
        unseen,
        plan_mode: thread.work_mode() == "plan",
        answered: thread.messages.last().is_some_and(|m| m.role != Role::User),
    })
}

pub fn stamp_to_ms(stamp: &str) -> u64 {
    super::t3::stamp_ms(stamp)
}

/// Idade para o rótulo da linha. Thread sem data (ou com data ilegível) não mostra idade: antes virava "20776d",
/// os dias desde 1970.
pub fn age_label(now_ms: u64, stamp: &str) -> Option<String> {
    let then = stamp_to_ms(stamp);
    (then > 0).then(|| relative_time(now_ms, then))
}

/// Contador da pasta recolhida (`hiddenThreads.length` do t3code): só com a pasta fechada e threads escondidas.
pub fn hidden_count(collapsed: bool, threads: usize) -> Option<usize> {
    (collapsed && threads > 0).then_some(threads)
}

/// Como a lista de cada projeto é ordenada.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sort {
    /// Última atividade primeiro (o padrão do t3code, `updated_at`).
    #[default]
    Updated,
    /// Criadas há menos tempo primeiro (`created_at`).
    Created,
}

impl Sort {
    pub const ALL: [Sort; 2] = [Sort::Updated, Sort::Created];

    pub fn label(self) -> &'static str {
        match self {
            Sort::Updated => "Última atividade",
            Sort::Created => "Criação",
        }
    }
}

/// Ordena índices de `threads`: fixadas primeiro, depois pela data do critério (a mais nova antes; sem data, no fim),
/// com empate na ordem de entrada.
pub fn order_threads(threads: &[Thread], mut list: Vec<usize>, sort: Sort) -> Vec<usize> {
    let key = |i: usize| {
        let t = &threads[i];
        let (first, second) = match sort {
            Sort::Updated => (&t.updated, &t.created),
            Sort::Created => (&t.created, &t.updated),
        };
        stamp_to_ms(if first.is_empty() { second } else { first })
    };
    list.sort_by(|a, b| threads[*b].pinned.cmp(&threads[*a].pinned).then(key(*b).cmp(&key(*a))));
    list
}

/// Grupos por projeto da barra lateral: o projeto com a atividade mais recente primeiro, depois as threads de cada um
/// em `order_threads`. Arquivadas ficam de fora; `query` vazio mostra tudo.
pub fn groups(threads: &[Thread], sort: Sort, query: &str) -> Vec<(String, Vec<usize>)> {
    groups_found(threads, sort, search(threads, query).as_deref())
}

/// `groups` com o resultado da busca já calculado (`None` = sem filtro): a barra lateral calcula a busca uma vez.
pub fn groups_found(threads: &[Thread], sort: Sort, matches: Option<&[usize]>) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    for (index, thread) in threads.iter().enumerate() {
        if thread.archived || !matches.is_none_or(|found| found.contains(&index)) {
            continue;
        }
        match out.iter_mut().find(|(project, _)| *project == thread.project) {
            Some((_, list)) => list.push(index),
            None => out.push((thread.project.clone(), vec![index])),
        }
    }
    let activity = |list: &Vec<usize>| list.iter().map(|i| stamp_to_ms(&threads[*i].updated)).max().unwrap_or(0);
    for (_, list) in &mut out {
        *list = order_threads(threads, std::mem::take(list), sort);
    }
    // estável: projetos empatados ficam na ordem em que as threads apareceram
    out.sort_by_key(|(_, list)| std::cmp::Reverse(activity(list)));
    out
}

/// A seção de uma thread na lista do projeto (`resolveSidebarThreadSection`).
pub fn section_of_thread(thread: &Thread, now_ms: u64) -> crate::t3::navegacao::Section {
    crate::t3::navegacao::section_of(crate::t3::navegacao::is_snoozed(thread.snoozed_until, now_ms), thread.settled, thread.pinned)
}

/// `groups` com as preferências da pessoa: projeto do escopo, fixados e ordem manual dos projetos e, dentro de cada
/// projeto, as seções fixadas, ativas, adiadas e concluídas (nessa ordem; estável).
#[cfg_attr(not(test), allow(dead_code))]
pub fn groups_with(threads: &[Thread], sort: Sort, query: &str, prefs: &crate::t3::navegacao::Prefs, now_ms: u64) -> Vec<(String, Vec<usize>)> {
    groups_with_found(threads, sort, search(threads, query).as_deref(), prefs, now_ms)
}

/// `groups_with` com a busca já calculada.
pub fn groups_with_found(threads: &[Thread], sort: Sort, found: Option<&[usize]>, prefs: &crate::t3::navegacao::Prefs, now_ms: u64) -> Vec<(String, Vec<usize>)> {
    let mut out = groups_found(threads, sort, found);
    if !prefs.scope.is_empty() {
        out.retain(|(project, _)| *project == prefs.scope);
    }
    for (_, list) in &mut out {
        list.sort_by_key(|i| section_of_thread(&threads[*i], now_ms));
    }
    let names: Vec<String> = out.iter().map(|(p, _)| p.clone()).collect();
    let order = crate::t3::navegacao::order_projects(names, prefs);
    out.sort_by_key(|(p, _)| order.iter().position(|x| x == p).unwrap_or(usize::MAX));
    out
}

/// `searchSidebarThreads`: com `query` vazio devolve `None` (sem filtro). Casa no título e no projeto (por palavras,
/// sem acento) e, depois, em threads cujas mensagens contêm a busca. Devolve os índices, títulos primeiro.
pub fn search(threads: &[Thread], query: &str) -> Option<Vec<usize>> {
    let folded = fold_query(query);
    if folded.is_empty() {
        return None;
    }
    let subjects: Vec<String> = threads.iter().map(|t| format!("{} {}", t.title, t.project)).collect();
    let refs: Vec<&str> = subjects.iter().map(String::as_str).collect();
    let mut found: Vec<usize> = rank(query, &refs).into_iter().map(|(i, _, _)| i).collect();
    for (i, thread) in threads.iter().enumerate() {
        if !found.contains(&i) && thread.messages.iter().any(|m| fold_query(&m.text).contains(&folded)) {
            found.push(i);
        }
    }
    Some(found)
}

/// Quantas buscas de verdade (varrendo o texto das mensagens) já rodaram: os testes provam que o quadro não refaz.
pub static BUSCAS_FEITAS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// O resultado da busca da barra lateral guardado enquanto a consulta e as threads não mudam, mais os trechos
/// (`snippet`) de cada thread, calculados sob demanda uma vez.
pub struct CacheBusca {
    query: String,
    assinatura: u64,
    pub found: Option<Vec<usize>>,
    trechos: std::sync::Mutex<std::collections::HashMap<String, Option<String>>>,
}

impl CacheBusca {
    /// O trecho da thread para a consulta deste cache (uma vez por thread, não por quadro).
    pub fn trecho(&self, thread: &Thread) -> Option<String> {
        if self.query.trim().is_empty() {
            return None;
        }
        let mut mapa = self.trechos.lock().unwrap_or_else(|e| e.into_inner());
        mapa.entry(thread.id.clone()).or_insert_with(|| snippet(thread, &self.query)).clone()
    }
}

/// Assinatura barata (sem olhar o texto): muda quando entra ou sai thread ou mensagem, ou muda o título. O texto que
/// cresce na mesma mensagem (streaming) só conta a cada 256 bytes e quando o turno termina.
pub fn assinatura(threads: &[Thread]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    threads.len().hash(&mut h);
    for t in threads {
        (&t.id, &t.title, &t.project, t.archived, t.messages.len(), t.messages.last().map_or((0, None), |m| (m.text.len() >> 8, m.ok))).hash(&mut h);
    }
    h.finish()
}

/// A busca da barra lateral e da paleta, calculada só quando a consulta ou as threads mudam (guarda as últimas 4).
pub fn busca_em_cache(threads: &[Thread], query: &str) -> std::sync::Arc<CacheBusca> {
    static CACHE: std::sync::Mutex<Vec<std::sync::Arc<CacheBusca>>> = std::sync::Mutex::new(Vec::new());
    let sig = assinatura(threads);
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(pos) = c.iter().position(|e| e.query == query && e.assinatura == sig) {
        let e = c.remove(pos);
        c.push(e.clone());
        return e;
    }
    BUSCAS_FEITAS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let novo = std::sync::Arc::new(CacheBusca { query: query.to_owned(), assinatura: sig, found: search(threads, query), trechos: Default::default() });
    c.push(novo.clone());
    if c.len() > 4 {
        c.remove(0);
    }
    novo
}

/// `ThreadSearchMatch.tsx`: o trecho da mensagem que casou com a busca (só quando o título e o projeto não casam),
/// com reticências nas pontas. `None` se a busca está vazia ou casou no título.
pub fn snippet(thread: &Thread, query: &str) -> Option<String> {
    let folded = fold_query(query);
    if folded.is_empty() || fold_query(&format!("{} {}", thread.title, thread.project)).contains(&folded) {
        return None;
    }
    for message in &thread.messages {
        // A posição é achada e cortada no mesmo texto, letra por letra, com os espaços juntados como os da busca.
        let chars: Vec<char> = message.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
        let hay: String = chars.iter().map(|c| fold(*c)).collect();
        let Some(byte) = hay.find(&folded) else { continue };
        let at = hay[..byte].chars().count();
        let start = at.saturating_sub(14).min(chars.len());
        let end = (at + folded.chars().count() + 30).min(chars.len());
        let body: String = chars[start..end].iter().collect();
        return Some(format!("{}{}{}", if start > 0 { "…" } else { "" }, body.trim(), if end < chars.len() { "…" } else { "" }));
    }
    None
}

/// As ids na ordem em que a barra lateral as mostra, para os atalhos de thread anterior e seguinte.
/// O destino de Ctrl+1 a Ctrl+9 (T3 #39968): com a conversa ainda não enviada no topo da lista, ela é a 1 e as threads
/// descem um número. `Some(None)` é o rascunho; `Some(Some(id))`, a thread; `None`, nada nesse número.
pub fn alvo_do_salto(order: &[String], indice: usize, rascunho_no_topo: bool) -> Option<Option<String>> {
    match (rascunho_no_topo, indice) {
        (true, 0) => Some(None),
        (true, i) => order.get(i - 1).cloned().map(Some),
        (false, i) => order.get(i).cloned().map(Some),
    }
}

pub fn visible_order(threads: &[Thread], sort: Sort) -> Vec<String> {
    groups(threads, sort, "").into_iter().flat_map(|(_, list)| list).map(|i| threads[i].id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(id: &str, title: &str, project: &str, created: &str, updated: &str) -> Thread {
        serde_json::from_value(serde_json::json!({
            "id": id, "title": title, "project": project, "created": created, "updated": updated,
            "target": {"kind": "cli", "label": "Claude Code"}
        })).unwrap()
    }

    // Casos de `resolveSidebarThreadStatus` do t3code: aprovação vence trabalho; falha só até ser vista.
    #[test]
    fn precedencia_do_estado() {
        let s = |f: &dyn Fn(&mut StatusInput)| {
            let mut input = StatusInput::default();
            f(&mut input);
            resolve_status(input)
        };
        assert_eq!(s(&|_| {}), Status::Ready);
        assert_eq!(s(&|i| { i.running = true; i.approval = true; }), Status::Approval);
        assert_eq!(s(&|i| i.running = true), Status::Working);
        assert_eq!(s(&|i| { i.failed = true; i.unseen = true; }), Status::Failed);
        assert_eq!(s(&|i| i.failed = true), Status::Ready, "falha já vista assenta em pronta");
        assert_eq!(s(&|i| { i.unseen = true; i.answered = true; }), Status::Unread);
        assert_eq!(s(&|i| { i.unseen = true; i.answered = true; i.plan_mode = true; }), Status::PlanReady);
        assert_eq!(s(&|i| { i.unseen = true; }), Status::Ready, "sem resposta nada a ler");
    }

    #[test]
    fn idade_sem_data_nao_vira_dias_desde_1970() {
        assert_eq!(age_label(1_800_000_000_000, ""), None);
        assert_eq!(age_label(1_800_000_000_000, "lixo"), None);
        assert_eq!(age_label(stamp_to_ms("2026-11-19 12:00:00") + 3 * 3_600_000, "2026-11-19 12:00:00").as_deref(), Some("3h"));
    }

    #[test]
    fn fixadas_primeiro_e_ordenacao_por_atividade_ou_criacao() {
        let threads = vec![
            thread("a", "A", "p", "2026-11-01 10:00:00", "2026-11-10 10:00:00"),
            thread("b", "B", "p", "2026-11-05 10:00:00", "2026-11-06 10:00:00"),
            thread("c", "C", "p", "2026-11-02 10:00:00", "2026-11-12 10:00:00"),
        ];
        let ids = |sort| order_threads(&threads, vec![0, 1, 2], sort);
        assert_eq!(ids(Sort::Updated), vec![2, 0, 1]);
        assert_eq!(ids(Sort::Created), vec![1, 2, 0]);
        let mut pinned = threads.clone();
        pinned[1].pinned = true;
        assert_eq!(order_threads(&pinned, vec![0, 1, 2], Sort::Updated), vec![1, 2, 0]);
        let sem_data = vec![thread("x", "X", "p", "", ""), thread("y", "Y", "p", "", "2026-11-01 00:00:00")];
        assert_eq!(order_threads(&sem_data, vec![0, 1], Sort::Updated), vec![1, 0], "sem data vai para o fim");
    }

    #[test]
    fn projetos_pela_atividade_mais_recente_e_arquivadas_fora() {
        let mut threads = vec![
            thread("a", "A", "velho", "", "2026-11-01 10:00:00"),
            thread("b", "B", "novo", "", "2026-11-18 10:00:00"),
            thread("c", "C", "velho", "", "2026-11-19 10:00:00"),
            thread("d", "D", "novo", "", "2026-11-20 10:00:00"),
        ];
        threads[3].archived = true;
        let g = groups(&threads, Sort::Updated, "");
        assert_eq!(g.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), vec!["velho", "novo"]);
        assert_eq!(g[0].1, vec![2, 0]);
        assert_eq!(visible_order(&threads, Sort::Updated), vec!["c", "a", "b"]);
    }

    #[test]
    fn busca_por_titulo_sem_acento_projeto_e_conteudo() {
        let mut threads = vec![
            thread("a", "Revisão do cabeçalho", "site", "", "2026-11-01 10:00:00"),
            thread("b", "Outra coisa", "api", "", "2026-11-02 10:00:00"),
            thread("c", "Sem relação", "api", "", "2026-11-03 10:00:00"),
        ];
        threads[2].messages.push(serde_json::from_value(serde_json::json!({"role": "user", "text": "ajuste o CABEÇALHO aqui"})).unwrap());
        assert_eq!(search(&threads, "  "), None);
        assert_eq!(search(&threads, "cabecalho"), Some(vec![0, 2]), "título primeiro, depois o conteúdo");
        assert_eq!(search(&threads, "api"), Some(vec![1, 2]));
        assert_eq!(search(&threads, "zzz"), Some(vec![]));
        let g = groups(&threads, Sort::Updated, "cabecalho");
        assert_eq!(g.iter().map(|(p, l)| (p.as_str(), l.len())).collect::<Vec<_>>(), vec![("api", 1), ("site", 1)]);
    }
}

/// Texto da conversa para copiar (menu da thread): título e cada mensagem com o papel.
pub fn conversation_text(thread: &Thread) -> String {
    let mut out = format!("# {}\n", thread.title);
    for m in thread.messages.iter().filter(|m| !m.text.trim().is_empty()) {
        let who = match m.role {
            Role::User => "Você",
            Role::Agent => "Rizoma",
            Role::Note => "Nota",
        };
        out.push_str(&format!("\n## {who}\n{}\n", m.text.trim()));
    }
    out
}


/// Título novo a partir do primeiro pedido do usuário (menu "Gerar o título de novo").
pub fn regenerated_title(thread: &Thread) -> Option<String> {
    let first = thread.messages.iter().find(|m| matches!(m.role, Role::User) && !m.text.trim().is_empty())?;
    crate::textgen::derive_title(&first.text)
}

/// `getFallbackThreadIdAfterDelete`: a thread que abre quando a aberta é apagada: a seguinte na lista, senão a anterior.
pub fn fallback_after_delete(order: &[String], deleted: &[String], current: &str) -> Option<String> {
    let at = order.iter().position(|id| id == current)?;
    let keep = |id: &&String| !deleted.contains(id);
    order[at + 1..].iter().find(keep).or_else(|| order[..at].iter().rev().find(keep)).cloned()
}
#[cfg(test)]
#[path = "../../tests/regression/trecho_da_busca_deslocado.rs"]
mod trecho_da_busca_deslocado;
#[cfg(test)]
#[path = "../../tests/regression/lateral-secoes-adiadas-e-projetos-fixados.rs"]
mod secoes;

/// Arrastar a thread para a pasta de outro projeto a muda para lá (`planSidebarThreadDrop`): o projeto e a pasta de
/// trabalho passam a ser os dele. Recusa soltar no mesmo projeto ou num projeto sem pasta conhecida.
pub fn move_thread_to_project(threads: &mut [Thread], thread_id: &str, project: &str) -> bool {
    let Some(cwd) = threads.iter().find(|t| t.project == project && !t.cwd.is_empty()).map(|t| t.cwd.clone()) else {
        return false;
    };
    match threads.iter_mut().find(|t| t.id == thread_id) {
        Some(thread) if thread.project != project => {
            thread.project = project.to_owned();
            thread.cwd = cwd;
            true
        }
        _ => false,
    }
}

/// `useSnoozeWakeClock`: as threads cujo adiamento venceu voltam sozinhas à lista; devolve os títulos para o aviso "acordou".
pub fn wake_due(threads: &mut [Thread], now_ms: u64) -> Vec<String> {
    let mut woken = Vec::new();
    for thread in threads.iter_mut().filter(|t| t.snoozed_until > 0 && !crate::t3::navegacao::is_snoozed(t.snoozed_until, now_ms)) {
        thread.snoozed_until = 0;
        woken.push(thread.title.clone());
    }
    woken
}
