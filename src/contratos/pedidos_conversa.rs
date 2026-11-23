//! Pull requests ligados a uma conversa: o contrato (`ThreadPullRequestLink` e companhia), a
//! identidade normalizada de cada link, as cadeias (pilhas nativas e derivadas de base → cabeça),
//! o pull request atual, o selo da conversa, as linhas da lista, os termos de busca, o modo de
//! ligação do ambiente e o plano de ligar/desligar (a lógica do gancho `usePullRequestLinking`).
//!
//! Portions adapted from t3code (`packages/contracts/src/threadPullRequest.ts`,
//! `packages/shared/src/threadPullRequests.ts`, `packages/source-control-core/src/shared/threadPullRequests.ts`,
//! `packages/client-runtime/src/threadPullRequests.ts`, `threadPullRequestCompatibility.ts` e
//! `apps/web/src/hooks/usePullRequestLinking.ts`), Copyright (c) 2026 T3 Tools Inc., MIT.

use crate::contratos::clientes_controle::source_control_clients;
use crate::contratos::data_iso::parse_iso_ms;
use crate::contratos::registro_controle::{canonical_repository_path, Registro};
use crate::contratos::url::parse_url;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------------------------------------
// Contrato
// ---------------------------------------------------------------------------------------------

/// `ThreadLinkedPullRequest`: a projeção antiga, de um só link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PedidoLigadoLegado {
    pub project_id: String,
    pub repository: String,
    pub number: u64,
    pub url: String,
}

/// `ThreadPullRequestLinkSource`.
pub const FONTES_LINK: [&str; 5] = ["manual", "created", "agent", "stack", "stack-dismissed"];

/// `ThreadPullRequestSnapshot`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FotoPedido {
    pub state: String,
    pub title: String,
    pub head_branch: String,
    pub base_branch: String,
    pub is_draft: bool,
    pub updated_at: Option<String>,
    pub synced_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged_at: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additions: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deletions: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_files: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_decision: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks_state: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mergeability: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebase_required: Option<bool>,
}

/// `ThreadPullRequestStackLayer`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CamadaPilha {
    pub number: u64,
    pub head_branch: String,
    pub state: String,
}

/// `ThreadPullRequestStack`: as camadas vão de baixo para cima.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PilhaPedido {
    pub kind: String,
    pub id: String,
    pub number: u64,
    pub url: String,
    pub base: String,
    pub layers: Vec<CamadaPilha>,
}

/// `ThreadPullRequestKey`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChavePedido {
    pub host: String,
    pub repository: String,
    pub number: u64,
}

/// `ThreadPullRequestWatch`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VigiaPedido {
    pub started_at: String,
    pub head_sha: Option<String>,
    pub failed_checks: Vec<String>,
    pub passed: bool,
    /// Ausente nas vigias antigas: decodifica como lista vazia.
    #[serde(default)]
    pub passed_checks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owed_checks: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awaiting_approval: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_announced: Option<bool>,
    pub remarks_through: String,
    pub remark_ids: Vec<String>,
    pub conflicting: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rebase_required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge_queue_removal_id: Option<Option<String>>,
    pub wakes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awaiting_baseline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks_awaited_since: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks_pending: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
}

/// `PullRequestWatchUntil`.
pub const VIGIA_ATE: [&str; 2] = ["checks", "merged"];

/// `ThreadPullRequestLink`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkPedidoConversa {
    pub host: String,
    pub repository: String,
    pub number: u64,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository_web_url: Option<String>,
    pub source: String,
    pub linked_at: String,
    pub snapshot: Option<FotoPedido>,
    pub stack: Option<PilhaPedido>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watch: Option<VigiaPedido>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_watch: Option<VigiaPedido>,
}

/// Valida o que o schema do T3 recusa e o serde aceita: textos aparados não vazios, número
/// positivo, fonte, estados e o `kind` da pilha.
pub fn validar_link(link: &LinkPedidoConversa) -> Result<(), String> {
    let nao_vazio = |nome: &str, v: &str| if v.trim().is_empty() || v.trim() != v { Err(format!("{nome} inválido")) } else { Ok(()) };
    nao_vazio("host", &link.host)?;
    nao_vazio("repository", &link.repository)?;
    nao_vazio("url", &link.url)?;
    if link.number == 0 {
        return Err("number tem de ser positivo".into());
    }
    if !FONTES_LINK.contains(&link.source.as_str()) {
        return Err(format!("source desconhecida: {}", link.source));
    }
    if parse_iso_ms(&link.linked_at).is_none() {
        return Err("linkedAt não é data ISO".into());
    }
    if let Some(s) = &link.snapshot {
        if !["open", "closed", "merged"].contains(&s.state.as_str()) {
            return Err(format!("estado desconhecido: {}", s.state));
        }
        nao_vazio("title", &s.title)?;
        nao_vazio("headBranch", &s.head_branch)?;
        nao_vazio("baseBranch", &s.base_branch)?;
    }
    if let Some(p) = &link.stack {
        if p.kind != "native" {
            return Err(format!("pilha desconhecida: {}", p.kind));
        }
        if p.layers.iter().any(|c| c.number == 0) {
            return Err("camada com número zero".into());
        }
    }
    for w in [&link.watch, &link.ended_watch].into_iter().flatten() {
        if let Some(u) = &w.until {
            if u != "merged" {
                return Err(format!("until desconhecido: {u}"));
            }
        }
        if let Some(b) = &w.awaiting_baseline {
            if b != "all" && b != "checks" {
                return Err(format!("awaitingBaseline desconhecido: {b}"));
            }
        }
    }
    Ok(())
}

/// Lê um link do JSON do T3, com a validação do schema.
pub fn decodificar_link(valor: &serde_json::Value) -> Result<LinkPedidoConversa, String> {
    let link: LinkPedidoConversa = serde_json::from_value(valor.clone()).map_err(|e| e.to_string())?;
    validar_link(&link)?;
    Ok(link)
}

// ---------------------------------------------------------------------------------------------
// shared/threadPullRequests
// ---------------------------------------------------------------------------------------------

/// `visibleThreadPullRequests`: os marcados `stack-dismissed` não aparecem (e não voltam pela sincronia).
pub fn visible_thread_pull_requests(links: &[LinkPedidoConversa]) -> Vec<LinkPedidoConversa> {
    links.iter().filter(|l| l.source != "stack-dismissed").cloned().collect()
}

fn visiveis_idx(links: &[LinkPedidoConversa]) -> Vec<usize> {
    (0..links.len()).filter(|&i| links[i].source != "stack-dismissed").collect()
}

/// `threadPullRequestUpdatedAtMs` (e o `latestUpdatedAt` do núcleo): data inválida vale 0.
pub fn thread_pull_request_updated_at_ms(link: &LinkPedidoConversa) -> i64 {
    let valor = link.snapshot.as_ref().and_then(|s| s.updated_at.as_deref()).unwrap_or(&link.linked_at);
    parse_iso_ms(valor).unwrap_or(0)
}

/// O que a busca de conversas olha de um pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PedidoBusca {
    pub number: u64,
    pub title: Option<String>,
    pub references: Vec<String>,
}

/// Os pull requests de uma conversa, como a busca os vê.
#[derive(Clone, Debug, Default)]
pub struct PedidosDaConversa {
    pub pull_requests: Option<Vec<LinkPedidoConversa>>,
    pub linked_pull_request: Option<PedidoLigadoLegado>,
    pub branch_pull_request: Option<PedidoLigadoLegado>,
}

const TITULOS_BUSCADOS: usize = 3;

/// `threadSearchPullRequests`: todos casam por número e link; só os três mais novos pelo título.
pub fn thread_search_pull_requests(conversa: &PedidosDaConversa) -> Vec<PedidoBusca> {
    let entrada = |repository: &str, number: u64, url: &str, title: Option<String>| PedidoBusca {
        number,
        title,
        references: vec![format!("{repository}#{number}"), url.to_string()],
    };
    let mut saida: Vec<PedidoBusca> =
        conversa.branch_pull_request.iter().map(|b| entrada(&b.repository, b.number, &b.url, None)).collect();
    if let Some(lista) = conversa.pull_requests.as_ref().filter(|l| !l.is_empty()) {
        let mut novos = visible_thread_pull_requests(lista);
        novos.sort_by(|a, b| thread_pull_request_updated_at_ms(b).cmp(&thread_pull_request_updated_at_ms(a)));
        for (i, l) in novos.iter().enumerate() {
            let titulo = if i < TITULOS_BUSCADOS { l.snapshot.as_ref().map(|s| s.title.clone()) } else { None };
            saida.push(entrada(&l.repository, l.number, &l.url, titulo));
        }
        return saida;
    }
    if let Some(l) = &conversa.linked_pull_request {
        saida.push(entrada(&l.repository, l.number, &l.url, None));
    }
    saida
}

/// `threadPullRequestSearchTerms`.
pub fn thread_pull_request_search_terms(conversa: &PedidosDaConversa) -> Vec<String> {
    thread_search_pull_requests(conversa)
        .into_iter()
        .flat_map(|p| {
            let mut v = vec![format!("#{}", p.number)];
            v.extend(p.references);
            if let Some(t) = p.title.filter(|t| !t.is_empty()) {
                v.push(t);
            }
            v
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// source-control-core/shared/threadPullRequests
// ---------------------------------------------------------------------------------------------

/// `ThreadPullRequestKeySource`: a chave, com a autoridade e a URL quando se sabe.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FonteChave {
    pub host: String,
    pub repository: String,
    pub number: u64,
    pub authority: Option<String>,
    pub url: Option<String>,
}

impl From<&LinkPedidoConversa> for FonteChave {
    fn from(l: &LinkPedidoConversa) -> Self {
        Self { host: l.host.clone(), repository: l.repository.clone(), number: l.number, authority: None, url: Some(l.url.clone()) }
    }
}

impl From<&ChavePedido> for FonteChave {
    fn from(c: &ChavePedido) -> Self {
        Self { host: c.host.clone(), repository: c.repository.clone(), number: c.number, authority: None, url: None }
    }
}

/// `ThreadCurrentPullRequest`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PedidoAtual {
    Single(LinkPedidoConversa),
    Stack { open: Vec<LinkPedidoConversa>, top: LinkPedidoConversa },
}

/// `ThreadPullRequestChain`: `depths` tem um por camada (0 na base; irmãos dividem a profundidade).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CadeiaPedidos {
    /// `native` ou `derived`.
    pub kind: &'static str,
    pub layers: Vec<LinkPedidoConversa>,
    pub depths: Vec<usize>,
}

/// `ThreadPullRequestBadge`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeloPedido {
    Stack { layers: usize, state: &'static str },
    PullRequest { others: usize, state: &'static str },
}

/// `PullRequestListLine`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinhaListaPedido {
    pub link: LinkPedidoConversa,
    pub depth: usize,
    pub chain_key: String,
    /// `(kind, tamanho)` só na primeira linha de uma cadeia com mais de uma camada.
    pub stack: Option<(&'static str, usize)>,
}

/// O plano de ligar ou desligar um pull request (`planThreadPullRequestMutation`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MutacaoPedido {
    /// `thread.pull-request.link`, sempre com fonte `manual`.
    Ligar { thread_id: String, key: ChavePedido, url: String, source: &'static str },
    /// `thread.pull-request.unlink`.
    Desligar { thread_id: String, key: ChavePedido },
}

fn aberto(l: &LinkPedidoConversa) -> bool {
    l.snapshot.as_ref().map_or(true, |s| s.state == "open")
}

/// As funções do núcleo amarradas a um registro de hosts (`makeThreadPullRequests`).
#[derive(Clone, Copy)]
pub struct PedidosConversa<'a> {
    pub registro: &'a Registro,
}

impl<'a> PedidosConversa<'a> {
    pub fn com_registro(registro: &'a Registro) -> Self {
        Self { registro }
    }

    fn parse(&self, url: &str) -> Option<crate::contratos::registro_controle::LinkPedido> {
        self.registro.parse_change_request_url(url).map(|p| p.link)
    }

    /// `normalizeThreadPullRequestKey`: a autoridade da URL (porta do Forgejo, organização do
    /// Azure) vale quando a URL nomeia o mesmo repositório e número; o registro canoniza a chave.
    pub fn normalize_thread_pull_request_key(&self, key: &FonteChave) -> ChavePedido {
        let parsed = key.url.as_deref().and_then(|u| self.parse(u));
        let authority = key.authority.clone().or_else(|| {
            parsed
                .as_ref()
                .filter(|p| p.repository == canonical_repository_path(key.repository.trim()) && p.number == key.number)
                .and_then(|p| p.authority.clone())
        });
        let canonical = self.registro.canonical_repository_key(&format!(
            "{}/{}",
            authority.as_deref().unwrap_or(&key.host).trim().to_lowercase(),
            key.repository.trim().to_lowercase()
        ));
        let (host, repository) = match canonical.find('/') {
            Some(i) => (canonical[..i].to_string(), canonical[i + 1..].to_string()),
            None => (String::new(), canonical.clone()),
        };
        ChavePedido { host, repository, number: key.number }
    }

    /// `legacyThreadPullRequestKey`: a chave de um link antigo, pela URL quando ela é reconhecida.
    pub fn legacy_thread_pull_request_key(&self, repository: &str, number: u64, url: &str, fallback_host: Option<&str>) -> ChavePedido {
        if let Some(p) = self.parse(url).filter(|p| p.number == number) {
            if p.authority.is_some() || self.registro.find_by_repository_key(&format!("{}/{}", p.host, p.repository)).is_some() {
                return self.normalize_thread_pull_request_key(&FonteChave {
                    host: p.host.clone(),
                    repository: p.repository.clone(),
                    number: p.number,
                    authority: p.authority.clone(),
                    url: None,
                });
            }
        }
        let host = match fallback_host {
            Some(h) => h.to_string(),
            None => parse_url(url, None).map(|u| u.host).unwrap_or_else(|| "unknown".into()),
        };
        let host = host.trim().to_lowercase();
        ChavePedido {
            host: if host.is_empty() { "unknown".into() } else { host },
            repository: repository.trim().to_lowercase(),
            number,
        }
    }

    /// `threadPullRequestKeyOf`: `host/repositório#número` normalizado.
    pub fn thread_pull_request_key_of(&self, key: &FonteChave) -> String {
        let n = self.normalize_thread_pull_request_key(key);
        format!("{}/{}#{}", n.host, n.repository, n.number)
    }

    /// `threadPullRequestKeysEqual`.
    pub fn thread_pull_request_keys_equal(&self, a: &FonteChave, b: &FonteChave) -> bool {
        self.thread_pull_request_key_of(a) == self.thread_pull_request_key_of(b)
    }

    fn chave_link(&self, l: &LinkPedidoConversa) -> String {
        self.thread_pull_request_key_of(&FonteChave::from(l))
    }

    /// `resolveThreadPullRequestChains`: pilhas nativas primeiro (na ordem da foto que cobre mais
    /// membros), depois cadeias derivadas de base → cabeça no mesmo repositório (cabeça repetida
    /// não adivinha pai; ciclos ficam soltos).
    pub fn resolve_thread_pull_request_chains(&self, links: &[LinkPedidoConversa]) -> Vec<CadeiaPedidos> {
        let visiveis = visiveis_idx(links);
        let chaves: HashMap<usize, String> = visiveis.iter().map(|&i| (i, self.chave_link(&links[i]))).collect();
        let normal: HashMap<usize, ChavePedido> =
            visiveis.iter().map(|&i| (i, self.normalize_thread_pull_request_key(&FonteChave::from(&links[i])))).collect();
        let mut cadeias = Vec::new();
        let mut colocados: HashSet<String> = HashSet::new();

        let mut nativas: Vec<(String, Vec<usize>)> = Vec::new();
        for &i in &visiveis {
            let Some(pilha) = &links[i].stack else { continue };
            let k = &normal[&i];
            let chave = format!("{}/{}#stack:{}", k.host, k.repository, pilha.id);
            match nativas.iter_mut().find(|(c, _)| *c == chave) {
                Some((_, m)) => m.push(i),
                None => nativas.push((chave, vec![i])),
            }
        }
        for (_, mut membros) in nativas {
            let numeros: HashSet<u64> = membros.iter().map(|&i| links[i].number).collect();
            let cobertura = |camadas: &[CamadaPilha]| camadas.iter().filter(|c| numeros.contains(&c.number)).count();
            let mut camadas = &links[membros[0]].stack.as_ref().unwrap().layers;
            let mut cob = cobertura(camadas);
            for &m in &membros[1..] {
                let cand = &links[m].stack.as_ref().unwrap().layers;
                let cc = cobertura(cand);
                if cc > cob || (cc == cob && cand.len() > camadas.len()) {
                    camadas = cand;
                    cob = cc;
                }
            }
            let ordem: HashMap<u64, usize> = camadas.iter().enumerate().map(|(i, c)| (c.number, i)).collect();
            let n = camadas.len();
            membros.sort_by_key(|&i| ordem.get(&links[i].number).copied().unwrap_or(n));
            for &m in &membros {
                colocados.insert(chaves[&m].clone());
            }
            cadeias.push(CadeiaPedidos {
                kind: "native",
                depths: (0..membros.len()).collect(),
                layers: membros.iter().map(|&i| links[i].clone()).collect(),
            });
        }

        let restantes: Vec<usize> = visiveis.iter().copied().filter(|i| !colocados.contains(&chaves[i])).collect();
        let ramo = |i: usize, branch: &str| {
            let k = &normal[&i];
            format!("{}/{}:{}", k.host, k.repository, branch)
        };
        let mut por_cabeca: HashMap<String, Option<usize>> = HashMap::new();
        for &i in &restantes {
            let Some(s) = &links[i].snapshot else { continue };
            let k = ramo(i, &s.head_branch);
            let v = if por_cabeca.contains_key(&k) { None } else { Some(i) };
            por_cabeca.insert(k, v);
        }
        let pai_de = |i: usize| -> Option<usize> {
            let s = links[i].snapshot.as_ref()?;
            let pai = (*por_cabeca.get(&ramo(i, &s.base_branch))?)?;
            if pai == i {
                None
            } else {
                Some(pai)
            }
        };
        let mut filhos: HashMap<String, Vec<usize>> = HashMap::new();
        for &i in &restantes {
            if let Some(p) = pai_de(i) {
                filhos.entry(chaves[&p].clone()).or_default().push(i);
            }
        }
        for &base in &restantes {
            if pai_de(base).is_some() {
                continue;
            }
            let mut camadas = Vec::new();
            let mut prof = Vec::new();
            let mut pendentes = vec![(base, 0usize)];
            while let Some((i, d)) = pendentes.pop() {
                let k = &chaves[&i];
                if colocados.contains(k) {
                    continue;
                }
                colocados.insert(k.clone());
                camadas.push(links[i].clone());
                prof.push(d);
                if let Some(abaixo) = filhos.get(k) {
                    for &f in abaixo.iter().rev() {
                        pendentes.push((f, d + 1));
                    }
                }
            }
            if !camadas.is_empty() {
                cadeias.push(CadeiaPedidos { kind: "derived", layers: camadas, depths: prof });
            }
        }
        for &i in &restantes {
            if !colocados.contains(&chaves[&i]) {
                cadeias.push(CadeiaPedidos { kind: "derived", layers: vec![links[i].clone()], depths: vec![0] });
            }
        }
        cadeias
    }

    /// `resolveThreadCurrentPullRequest`: o único aberto; vários abertos viram pilha com a camada
    /// mais alta no topo; sem aberto, o topo da cadeia única ou o mais recente.
    pub fn resolve_thread_current_pull_request(&self, links: &[LinkPedidoConversa]) -> Option<PedidoAtual> {
        let visiveis = visible_thread_pull_requests(links);
        if visiveis.is_empty() {
            return None;
        }
        let abertos: Vec<&LinkPedidoConversa> = visiveis.iter().filter(|l| aberto(l)).collect();
        if abertos.len() == 1 {
            return Some(PedidoAtual::Single(abertos[0].clone()));
        }
        let cadeias = self.resolve_thread_pull_request_chains(&visiveis);
        if abertos.len() > 1 {
            let abertas: Vec<Vec<LinkPedidoConversa>> = cadeias
                .iter()
                .map(|c| camadas_do_topo(c).into_iter().filter(aberto).collect::<Vec<_>>())
                .filter(|c| !c.is_empty())
                .collect();
            let ordenado: Vec<LinkPedidoConversa> = if abertas.len() == 1 {
                abertas.into_iter().next().unwrap()
            } else {
                // `Math.max` de datas: um `NaN` contamina o máximo, e o comparador com `NaN` empata.
                let mut com_data: Vec<(Option<i64>, Vec<LinkPedidoConversa>)> = abertas
                    .into_iter()
                    .map(|c| {
                        let datas: Option<Vec<i64>> = c.iter().map(|l| parse_iso_ms(&l.linked_at)).collect();
                        (datas.map(|d| d.into_iter().max().unwrap()), c)
                    })
                    .collect();
                com_data.sort_by(|a, b| match (a.0, b.0) {
                    (Some(x), Some(y)) => y.cmp(&x),
                    _ => std::cmp::Ordering::Equal,
                });
                com_data.into_iter().flat_map(|(_, c)| c).collect()
            };
            let top = ordenado[0].clone();
            return Some(PedidoAtual::Stack { open: ordenado, top });
        }
        if cadeias.len() == 1 {
            return Some(PedidoAtual::Single(camadas_do_topo(&cadeias[0]).remove(0)));
        }
        let mut ultimo = &visiveis[0];
        let mut quando = thread_pull_request_updated_at_ms(ultimo);
        for l in &visiveis[1..] {
            let t = thread_pull_request_updated_at_ms(l);
            if t > quando {
                ultimo = l;
                quando = t;
            }
        }
        Some(PedidoAtual::Single(ultimo.clone()))
    }

    /// `resolveThreadCurrentPullRequestLink`.
    pub fn resolve_thread_current_pull_request_link(&self, links: &[LinkPedidoConversa]) -> Option<LinkPedidoConversa> {
        match self.resolve_thread_current_pull_request(links)? {
            PedidoAtual::Single(l) => Some(l),
            PedidoAtual::Stack { top, .. } => Some(top),
        }
    }

    /// `resolveThreadPullRequestBadge`: rascunho só se todos são rascunhos abertos; aberto se algum
    /// está aberto (sem foto conta como aberto); mesclado se todos; senão fechado.
    pub fn resolve_thread_pull_request_badge(&self, links: Option<&[LinkPedidoConversa]>) -> Option<SeloPedido> {
        let visiveis = visible_thread_pull_requests(links.unwrap_or(&[]));
        if visiveis.is_empty() {
            return None;
        }
        let estados: Vec<&str> = visiveis.iter().map(|l| l.snapshot.as_ref().map_or("open", |s| s.state.as_str())).collect();
        let estado = if visiveis.iter().all(|l| l.snapshot.as_ref().is_some_and(|s| s.state == "open" && s.is_draft)) {
            "draft"
        } else if estados.contains(&"open") {
            "open"
        } else if estados.iter().all(|e| *e == "merged") {
            "merged"
        } else {
            "closed"
        };
        let cadeias = self.resolve_thread_pull_request_chains(&visiveis);
        if visiveis.len() > 1 && cadeias.len() == 1 {
            return Some(SeloPedido::Stack { layers: visiveis.len(), state: estado });
        }
        Some(SeloPedido::PullRequest { others: visiveis.len() - 1, state: estado })
    }

    /// `threadPullRequestsOf`: a lista quando existe (vazia = desligado); senão o link antigo.
    pub fn thread_pull_requests_of(&self, pull_requests: Option<&[LinkPedidoConversa]>, linked: Option<&PedidoLigadoLegado>) -> Vec<LinkPedidoConversa> {
        if let Some(l) = pull_requests {
            return l.to_vec();
        }
        let Some(antigo) = linked else { return Vec::new() };
        let k = self.legacy_thread_pull_request_key(&antigo.repository, antigo.number, &antigo.url, None);
        vec![LinkPedidoConversa {
            host: k.host,
            repository: k.repository,
            number: k.number,
            url: antigo.url.clone(),
            repository_web_url: None,
            source: "manual".into(),
            linked_at: "1970-01-01T00:00:00.000Z".into(),
            snapshot: None,
            stack: None,
            watch: None,
            ended_watch: None,
        }]
    }

    /// `applyThreadPullRequestLinkUpdate`: troca o link de mesma identidade pelo atualizado.
    pub fn apply_thread_pull_request_link_update(
        &self,
        pull_requests: Option<&[LinkPedidoConversa]>,
        linked: Option<&PedidoLigadoLegado>,
        atualizado: &LinkPedidoConversa,
    ) -> Vec<LinkPedidoConversa> {
        let alvo = FonteChave::from(atualizado);
        self.thread_pull_requests_of(pull_requests, linked)
            .into_iter()
            .map(|l| if self.thread_pull_request_keys_equal(&FonteChave::from(&l), &alvo) { atualizado.clone() } else { l })
            .collect()
    }

    /// `planThreadPullRequestMutation`: `None` quando o ambiente ainda não informou capacidades.
    pub fn plan_thread_pull_request_mutation(
        &self,
        capacidades_carregadas: bool,
        thread_id: &str,
        referencia: &ChavePedido,
        url: &str,
        ligar: bool,
    ) -> Option<MutacaoPedido> {
        let key = self.normalize_thread_pull_request_key(&FonteChave { url: Some(url.to_string()), ..FonteChave::from(referencia) });
        match thread_pull_request_link_mode(capacidades_carregadas) {
            "multiple" if ligar => Some(MutacaoPedido::Ligar { thread_id: thread_id.into(), key, url: url.into(), source: "manual" }),
            "multiple" => Some(MutacaoPedido::Desligar { thread_id: thread_id.into(), key }),
            _ => None,
        }
    }
}

fn camadas_do_topo(c: &CadeiaPedidos) -> Vec<LinkPedidoConversa> {
    let mut v: Vec<(usize, usize)> = c.depths.iter().copied().enumerate().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    v.into_iter().map(|(i, _)| c.layers[i].clone()).collect()
}

/// `pullRequestListLines`: cadeias da mais recente para a mais antiga, uma linha por camada.
pub fn pull_request_list_lines(cadeias: &[CadeiaPedidos]) -> Vec<LinhaListaPedido> {
    let mais_nova = |c: &CadeiaPedidos| c.layers.iter().map(thread_pull_request_updated_at_ms).max().unwrap_or(i64::MIN);
    let mut ordem: Vec<&CadeiaPedidos> = cadeias.iter().collect();
    ordem.sort_by_key(|c| std::cmp::Reverse(mais_nova(c)));
    ordem
        .into_iter()
        .flat_map(|c| {
            let base = &c.layers[0];
            let chave = format!("{}/{}#{}", base.host, base.repository, base.number);
            c.layers.iter().enumerate().map(move |(i, l)| LinhaListaPedido {
                link: l.clone(),
                depth: c.depths[i],
                chain_key: chave.clone(),
                stack: if i == 0 && c.layers.len() > 1 { Some((c.kind, c.layers.len())) } else { None },
            })
        })
        .collect()
}

/// As funções amarradas ao registro do cliente (`client-runtime/threadPullRequests`).
pub fn pedidos_cliente() -> PedidosConversa<'static> {
    PedidosConversa::com_registro(source_control_clients())
}

// ---------------------------------------------------------------------------------------------
// threadPullRequestCompatibility
// ---------------------------------------------------------------------------------------------

/// `threadPullRequestLinkMode`: `unsupported` até a configuração do ambiente carregar.
pub fn thread_pull_request_link_mode(capacidades_carregadas: bool) -> &'static str {
    if capacidades_carregadas {
        "multiple"
    } else {
        "unsupported"
    }
}

/// `canStartThreadPullRequestWatch`: conversas arquivadas, assentadas ou de subagente não vigiam.
pub fn can_start_thread_pull_request_watch(
    archived_at: Option<&str>,
    settled_at: Option<&str>,
    settled_override: Option<&str>,
    relationship_to_parent: Option<&str>,
) -> bool {
    archived_at.is_none() && settled_at.is_none() && settled_override != Some("settled") && relationship_to_parent != Some("subagent")
}

// ---------------------------------------------------------------------------------------------
// apps/web/src/hooks/usePullRequestLinking.ts (lógica, sem os átomos)
// ---------------------------------------------------------------------------------------------

pub const ERRO_INDISPONIVEL: &str = "O pull request não está disponível neste ambiente.";
pub const ERRO_SEM_SUPORTE: &str = "Este ambiente não permite ligar este pull request.";
pub const ERRO_INTERROMPIDO: &str = "Atualização do link interrompida.";

/// O gancho de ligar pull requests a conversas de um ambiente.
pub struct LigacaoPedidos<'a> {
    pub pedidos: PedidosConversa<'a>,
    /// O ambiente do gancho (`None` = nenhum).
    pub environment_id: Option<String>,
    /// `true` quando a configuração do ambiente carregou (`capabilities` presente).
    pub capacidades_carregadas: bool,
}

impl LigacaoPedidos<'_> {
    pub fn mode(&self) -> &'static str {
        thread_pull_request_link_mode(self.capacidades_carregadas)
    }

    /// `canLink`: o modo permite e a URL é de um pedido de mudança reconhecido.
    pub fn can_link(&self, url: &str) -> bool {
        self.mode() != "unsupported" && self.pedidos.registro.parse_change_request_url(url).is_some()
    }

    /// `isLinked`: algum link visível da conversa tem a mesma identidade da URL.
    pub fn is_linked(&self, pull_requests: Option<&[LinkPedidoConversa]>, url: &str) -> bool {
        let Some(lista) = pull_requests else { return false };
        if self.mode() == "unsupported" {
            return false;
        }
        let Some(p) = self.pedidos.registro.parse_change_request_url(url).map(|p| p.link) else { return false };
        let alvo = FonteChave { host: p.host, repository: p.repository, number: p.number, authority: p.authority, url: None };
        visible_thread_pull_requests(lista).iter().any(|l| self.pedidos.thread_pull_request_keys_equal(&FonteChave::from(l), &alvo))
    }

    /// `changeLink` até o comando: valida e devolve a mutação a despachar, ou o erro da tela.
    pub fn change_link(&self, thread_environment_id: &str, thread_id: &str, url: &str, ligar: bool) -> Result<MutacaoPedido, String> {
        let parsed = self.pedidos.registro.parse_change_request_url(url).map(|p| p.link);
        let Some(p) = parsed else { return Err(ERRO_INDISPONIVEL.into()) };
        if self.environment_id.as_deref() != Some(thread_environment_id) || (ligar && !self.can_link(url)) {
            return Err(ERRO_INDISPONIVEL.into());
        }
        let referencia = ChavePedido { host: p.host, repository: p.repository, number: p.number };
        // O `...parsed` do T3 leva a autoridade junto: normaliza com ela.
        let key = self.pedidos.normalize_thread_pull_request_key(&FonteChave {
            host: referencia.host.clone(),
            repository: referencia.repository.clone(),
            number: referencia.number,
            authority: p.authority,
            url: Some(url.into()),
        });
        match self.pedidos.plan_thread_pull_request_mutation(self.capacidades_carregadas, thread_id, &key, url, ligar) {
            Some(m) => Ok(m),
            None => Err(ERRO_SEM_SUPORTE.into()),
        }
    }
}
