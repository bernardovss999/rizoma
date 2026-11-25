//! O serviço de issues do T3 no quadro local: registro dos rastreadores com as capacidades de cada um, chave
//! canônica da issue, conversas ligadas, lista paginada, edição e troca de estado que recusam o que o rastreador
//! não declarou, e o reconhecimento de URL (Linear e GitHub) sem confundir espaços diferentes.
//!
//! O que exige conta e rede (API do Linear, credencial do rastreador) fica fora. As issues do GitHub entram e
//! são alteradas pela CLI `gh` já usada no app (comentar, fechar, reabrir, editar título e descrição).
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/server/src/issue/IssueService.ts`, `IssueTrackerRegistry.ts`, `linkedThreads.ts` e
//! `packages/contracts/src/issue.ts` (`threadIssueKeyOf`).

use super::issues::{Category, Issue, ListState, parse_linear_url};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// As ligações entre issue e conversa (o `payload.issues` das threads do T3).
pub const LINKS_FILE: &str = "issues-conversas.json";
pub const DEFAULT_LIST_LIMIT: usize = 50;
pub const LOCAL_HOST: &str = "rizoma";
pub const GITHUB_HOST: &str = "github.com";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueKey {
    pub tracker: String,
    pub host: String,
    pub scope: String,
    pub key: String,
}

/// `threadIssueKeyOf`: o rastreador exato, servidor e escopo sem caixa, a chave aparada.
pub fn key_of(k: &IssueKey) -> String {
    format!("{}\u{0}{}\u{0}{}\u{0}{}", k.tracker, k.host.trim().to_lowercase(), k.scope.trim().to_lowercase(), k.key.trim())
}

pub fn keys_equal(a: &IssueKey, b: &IssueKey) -> bool {
    key_of(a) == key_of(b)
}

/// A chave de uma ficha do quadro.
pub fn key_of_issue(issue: &Issue) -> IssueKey {
    match issue.tracker.as_str() {
        "linear" => IssueKey { tracker: "linear".into(), host: super::issues::LINEAR_HOST.into(), scope: issue.scope.clone(), key: issue.key.clone() },
        "github" => IssueKey { tracker: "github".into(), host: GITHUB_HOST.into(), scope: issue.scope.clone(), key: issue.key.clone() },
        _ => IssueKey { tracker: "local".into(), host: LOCAL_HOST.into(), scope: "RZ".into(), key: issue.key.clone() },
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capacidades {
    pub create: bool,
    pub comment: bool,
    pub edit: bool,
    pub set_state: bool,
    pub labels: bool,
    pub assignees: bool,
    pub templates: bool,
    pub reactions: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rastreador {
    pub kind: &'static str,
    pub nome: &'static str,
    pub host: &'static str,
    /// Fora de um servidor git: conecta com credencial própria (o Linear).
    pub standalone: bool,
    pub caps: Capacidades,
}

/// `IssueTrackerRegistry`: um rastreador por tipo, na ordem de registro.
#[derive(Clone, Debug, Default)]
pub struct Registro {
    trackers: Vec<Rastreador>,
}

impl Registro {
    pub fn from_trackers(trackers: Vec<Rastreador>) -> Self {
        let mut unicos: Vec<Rastreador> = Vec::new();
        for t in trackers {
            // Como o `Map` do T3, o último registrado de um tipo vence, mantendo a posição do primeiro.
            match unicos.iter_mut().find(|u| u.kind == t.kind) {
                Some(u) => *u = t,
                None => unicos.push(t),
            }
        }
        Self { trackers: unicos }
    }

    /// `None` para um tipo sem implementação: o serviço responde "não suportado".
    pub fn get(&self, kind: &str) -> Option<&Rastreador> {
        self.trackers.iter().find(|t| t.kind == kind)
    }

}

/// Os rastreadores do app: o quadro local, as fichas do Linear (anotadas aqui) e o GitHub pela `gh` (a issue nova
/// do GitHub continua no próprio GitHub).
pub fn registro_padrao() -> Registro {
    let local = Capacidades { create: true, comment: true, edit: true, set_state: true, labels: true, assignees: true, templates: true, ..Default::default() };
    let github = Capacidades { create: false, ..local };
    Registro::from_trackers(vec![
        Rastreador { kind: "local", nome: "Rizoma", host: LOCAL_HOST, standalone: false, caps: local },
        Rastreador { kind: "github", nome: "GitHub", host: GITHUB_HOST, standalone: false, caps: github },
        Rastreador { kind: "linear", nome: "Linear", host: super::issues::LINEAR_HOST, standalone: true, caps: local },
    ])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErroIssue {
    /// O rastreador não declarou a operação (`unsupported` do T3).
    NaoSuportado { operacao: &'static str, oque: &'static str },
    /// Sem implementação para o tipo (`tracker-unsupported`).
    RastreadorDesconhecido,
    Operacao { operacao: &'static str, detalhe: String },
}

impl std::fmt::Display for ErroIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErroIssue::NaoSuportado { oque, .. } => write!(f, "Este rastreador não permite {oque}."),
            ErroIssue::RastreadorDesconhecido => write!(f, "Rastreador de issues sem suporte."),
            ErroIssue::Operacao { detalhe, .. } => write!(f, "{detalhe}"),
        }
    }
}

/// `trackerDetail`: um rastreador pode falhar sem dizer nada; a mensagem nunca fica vazia.
pub fn tracker_detail(detail: &str) -> String {
    let detail = detail.trim();
    if detail.is_empty() { "O rastreador de issues falhou.".into() } else { detail.to_owned() }
}

fn caps_de<'a>(registro: &'a Registro, issue: &Issue) -> Result<&'a Capacidades, ErroIssue> {
    registro.get(&key_of_issue(issue).tracker).map(|t| &t.caps).ok_or(ErroIssue::RastreadorDesconhecido)
}

/// A ficha pode ser alterada aqui.
pub fn writable(registro: &Registro, issue: &Issue) -> bool {
    caps_de(registro, issue).is_ok_and(|c| c.edit || c.comment || c.set_state)
}

/// Uma página: as fichas do estado pedido que casam com a busca, mais recentes primeiro, e o cursor da próxima.
/// `ENG-12`, `#12` ou `12` pedem a issue pelo número; o número com equipe só vale para a própria equipe
/// (`LinearIssueTracker.listIssues`, T3 #39809).
pub fn consulta_casa_numero(consulta: &str, chave: &str) -> bool {
    let q = consulta.trim();
    let (equipe, digitos) = match q.strip_prefix('#') {
        Some(resto) => (None, resto),
        None => match q.rsplit_once('-') {
            Some((e, n)) if e.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && e.chars().all(|c| c.is_ascii_alphanumeric()) => (Some(e), n),
            Some(_) => return false,
            None => (None, q),
        },
    };
    if digitos.is_empty() || !digitos.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let Some(pos) = chave.rfind(['-', '#']) else { return false };
    let (prefixo, numero) = (&chave[..pos], &chave[pos + 1..]);
    let mesmo_numero = numero.trim_start_matches('0') == digitos.trim_start_matches('0') && !numero.is_empty();
    let mesma_equipe = equipe.is_none_or(|e| prefixo.rsplit(['/', ' ']).next().unwrap_or(prefixo).eq_ignore_ascii_case(e));
    mesmo_numero && mesma_equipe
}

pub fn pagina<'a>(list: &'a [Issue], state: ListState, busca: &str, cursor: usize, limit: usize) -> (Vec<&'a Issue>, Option<usize>) {
    let busca = busca.trim().to_lowercase();
    let mut todas: Vec<&Issue> = super::issues::list_filtered(list, state)
        .into_iter()
        .filter(|i| busca.is_empty() || consulta_casa_numero(&busca, &i.key) || i.key.to_lowercase().contains(&busca) || i.title.to_lowercase().contains(&busca) || i.body.to_lowercase().contains(&busca))
        .collect();
    todas.sort_by(|a, b| b.updated_ms.cmp(&a.updated_ms).then_with(|| a.key.cmp(&b.key)));
    let limit = limit.max(1);
    let fim = (cursor + limit).min(todas.len());
    let proximo = (fim < todas.len()).then_some(fim);
    (todas.into_iter().skip(cursor).take(limit).collect(), proximo)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mudanca {
    pub title: Option<String>,
    pub body: Option<String>,
    pub labels: Option<Vec<String>>,
    pub assignees: Option<Vec<String>>,
}

/// `IssueService.update`: nada para mudar e cada campo não declarado são recusados antes de tocar na ficha.
pub fn atualizar(list: &mut [Issue], registro: &Registro, key: &str, mudanca: Mudanca, now_ms: i64) -> Result<(), ErroIssue> {
    let words = mudanca.title.is_some() || mudanca.body.is_some();
    if !words && mudanca.labels.is_none() && mudanca.assignees.is_none() {
        return Err(ErroIssue::Operacao { operacao: "update", detalhe: "Nada para mudar.".into() });
    }
    let issue = list.iter_mut().find(|i| i.key == key).ok_or(ErroIssue::Operacao { operacao: "update", detalhe: "Issue não encontrada.".into() })?;
    let caps = *caps_de(registro, issue)?;
    if words && !caps.edit {
        return Err(ErroIssue::NaoSuportado { operacao: "update", oque: "editar o título ou a descrição" });
    }
    if mudanca.labels.is_some() && !caps.labels {
        return Err(ErroIssue::NaoSuportado { operacao: "update", oque: "etiquetas" });
    }
    if mudanca.assignees.is_some() && !caps.assignees {
        return Err(ErroIssue::NaoSuportado { operacao: "update", oque: "responsáveis" });
    }
    if let Some(title) = &mudanca.title {
        let title = title.trim();
        if title.is_empty() {
            return Err(ErroIssue::Operacao { operacao: "update", detalhe: "O título não pode ficar vazio.".into() });
        }
        issue.title = title.to_owned();
    }
    if let Some(body) = &mudanca.body {
        issue.body = body.trim().to_owned();
    }
    issue.updated_ms = now_ms;
    Ok(())
}

/// `IssueService.setState`, com a recusa do rastreador só leitura.
pub fn mudar_estado(list: &mut [Issue], registro: &Registro, key: &str, category: Category, now_ms: i64) -> Result<(), ErroIssue> {
    let issue = list.iter().find(|i| i.key == key).ok_or(ErroIssue::Operacao { operacao: "setState", detalhe: "Issue não encontrada.".into() })?;
    if !caps_de(registro, issue)?.set_state {
        return Err(ErroIssue::NaoSuportado { operacao: "setState", oque: "mudar o estado da issue" });
    }
    super::issues::set_category(list, key, category, now_ms);
    Ok(())
}

/// Fecha sem concluir: o estado vira "Não planejada" (o glifo cortado da lista).
pub fn fechar_nao_planejada(list: &mut [Issue], registro: &Registro, key: &str, now_ms: i64) -> Result<(), ErroIssue> {
    mudar_estado(list, registro, key, Category::Closed, now_ms)?;
    if let Some(issue) = list.iter_mut().find(|i| i.key == key) {
        issue.state = "Não planejada".into();
    }
    Ok(())
}

/// `IssueService.comment`: texto vazio e rastreador sem comentários são recusados.
pub fn comentar(list: &mut [Issue], registro: &Registro, key: &str, body: &str, now_ms: i64) -> Result<(), ErroIssue> {
    if body.trim().is_empty() {
        return Err(ErroIssue::Operacao { operacao: "comment", detalhe: "Escreva o comentário.".into() });
    }
    let issue = list.iter().find(|i| i.key == key).ok_or(ErroIssue::Operacao { operacao: "comment", detalhe: "Issue não encontrada.".into() })?;
    if !caps_de(registro, issue)?.comment {
        return Err(ErroIssue::NaoSuportado { operacao: "comment", oque: "comentários" });
    }
    super::issues::comment(list, key, body, now_ms).map_err(|detalhe| ErroIssue::Operacao { operacao: "comment", detalhe })
}

/// Uma URL de issue reconhecida.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UrlResolvida {
    pub key: IssueKey,
    /// Espaço do Linear (o `workspace` da URL); vazio no GitHub.
    pub workspace: String,
    pub numero: u64,
    /// A ficha do quadro que é esta mesma issue, se já existe.
    pub existente: Option<String>,
}

/// `https://github.com/<dono>/<repo>/issues/<n>`.
pub fn parse_github_url(raw: &str) -> Option<(String, u64)> {
    let rest = raw.trim().strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    if !host.eq_ignore_ascii_case(GITHUB_HOST) {
        return None;
    }
    let parts: Vec<&str> = path.split(['/', '?', '#']).filter(|p| !p.is_empty()).collect();
    let [owner, repo, "issues", number, ..] = parts.as_slice() else { return None };
    let numero: u64 = number.parse().ok().filter(|n| *n > 0)?;
    Some((format!("{owner}/{repo}"), numero))
}

/// A chave da ficha de uma issue do GitHub (`dono/repo#n`).
pub fn github_key(repo: &str, numero: u64) -> String {
    format!("{repo}#{numero}")
}

/// `IssueService.resolveUrl`: reconhece a URL e acha a ficha que é a mesma issue. Chave de equipe se repete entre
/// espaços do Linear: só o espaço igual identifica a mesma issue.
pub fn resolver_url(url: &str, registro: &Registro, list: &[Issue]) -> Result<UrlResolvida, ErroIssue> {
    let nao = || ErroIssue::Operacao { operacao: "resolveUrl", detalhe: "Esta não é uma URL de issue reconhecida.".into() };
    let (key, workspace, numero) = if let Some(l) = parse_linear_url(url) {
        let numero = l.key.rsplit('-').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        (IssueKey { tracker: "linear".into(), host: l.host, scope: l.scope, key: l.key }, l.workspace, numero)
    } else if let Some((repo, numero)) = parse_github_url(url) {
        (IssueKey { tracker: "github".into(), host: GITHUB_HOST.into(), scope: repo.clone(), key: github_key(&repo, numero) }, String::new(), numero)
    } else {
        return Err(nao());
    };
    if registro.get(&key.tracker).is_none() {
        return Err(ErroIssue::RastreadorDesconhecido);
    }
    let existente = list
        .iter()
        .find(|i| keys_equal(&key_of_issue(i), &key) && (key.tracker != "linear" || i.workspace.eq_ignore_ascii_case(&workspace)))
        .map(|i| i.key.clone());
    Ok(UrlResolvida { key, workspace, numero, existente })
}

/// Traz as issues abertas do GitHub (lidas pela `gh`) como fichas; a que já existe é atualizada.
/// Devolve quantas entraram.
pub fn importar_github(list: &mut Vec<Issue>, repo: &str, vindas: &[(u64, String, String, String)], now_ms: i64) -> usize {
    let mut novas = 0;
    for (numero, title, url, body) in vindas {
        let key = github_key(repo, *numero);
        if let Some(issue) = list.iter_mut().find(|i| i.key == key) {
            if issue.title != *title || issue.body != *body {
                issue.title = title.clone();
                issue.body = body.clone();
                issue.updated_ms = now_ms;
            }
            continue;
        }
        list.push(Issue {
            key,
            title: title.clone(),
            body: body.clone(),
            state: "Aberta".into(),
            category: Category::Open,
            url: url.clone(),
            tracker: "github".into(),
            scope: repo.to_owned(),
            workspace: String::new(),
            thread: String::new(),
            project: String::new(),
            created_ms: now_ms,
            updated_ms: now_ms,
            comments: Vec::new(),
        });
        novas += 1;
    }
    novas
}

/// O repositório `dono/repo` do remoto `origin` (https ou ssh do GitHub).
pub fn repo_do_remoto(remote: &str) -> Option<String> {
    let r = remote.trim().trim_end_matches('/').trim_end_matches(".git");
    let path = r.strip_prefix("https://github.com/").or_else(|| r.strip_prefix("git@github.com:")).or_else(|| r.strip_prefix("ssh://git@github.com/"))?;
    let mut parts = path.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    (parts.next().is_none() && !owner.is_empty() && !repo.is_empty()).then(|| format!("{owner}/{repo}"))
}

/// Uma ligação gravada entre conversa e issue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ligacao {
    pub thread: String,
    #[serde(flatten)]
    pub issue: IssueKey,
    pub at_ms: i64,
}

pub fn load_links(path: &Path) -> Vec<Ligacao> {
    std::fs::read(path).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default()
}

pub fn save_links(path: &Path, list: &[Ligacao]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(list).unwrap_or_default())?;
    std::fs::rename(tmp, path)
}

/// Liga (uma vez só) a conversa à issue. Falso se já estava ligada.
pub fn ligar(links: &mut Vec<Ligacao>, thread: &str, issue: &IssueKey, now_ms: i64) -> bool {
    if thread.is_empty() || links.iter().any(|l| l.thread == thread && keys_equal(&l.issue, issue)) {
        return false;
    }
    links.push(Ligacao { thread: thread.to_owned(), issue: issue.clone(), at_ms: now_ms });
    true
}

pub fn desligar(links: &mut Vec<Ligacao>, thread: &str, issue: &IssueKey) -> bool {
    let antes = links.len();
    links.retain(|l| !(l.thread == thread && keys_equal(&l.issue, issue)));
    links.len() != antes
}

/// O que `linkedThreads` lê de cada conversa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversaRef {
    pub id: String,
    pub project: String,
    pub title: String,
    pub archived: bool,
    pub updated: String,
    pub deleted: bool,
    pub side_chat: bool,
    pub settled: bool,
    pub issues: Vec<IssueKey>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversaLigada {
    pub id: String,
    pub project: String,
    pub title: String,
    pub archived: bool,
    pub settled: bool,
}

/// `listLinkedIssueThreads`: as conversas ligadas a exatamente esta issue, atividade mais recente primeiro;
/// apagadas e conversas laterais ficam de fora, arquivadas e encerradas entram marcadas.
pub fn conversas_ligadas(key: &IssueKey, conversas: &[ConversaRef]) -> Vec<ConversaLigada> {
    let mut achadas: Vec<&ConversaRef> = conversas
        .iter()
        .filter(|c| !c.deleted && !c.side_chat && c.issues.iter().any(|k| keys_equal(k, key)))
        .collect();
    achadas.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.id.cmp(&b.id)));
    achadas
        .into_iter()
        .map(|c| ConversaLigada { id: c.id.clone(), project: c.project.clone(), title: c.title.clone(), archived: c.archived, settled: c.settled })
        .collect()
}

/// As issues de cada conversa: as ligações gravadas mais a conversa de origem de cada ficha.
pub fn issues_da_conversa(thread: &str, links: &[Ligacao], list: &[Issue]) -> Vec<IssueKey> {
    let mut out: Vec<IssueKey> = links.iter().filter(|l| l.thread == thread).map(|l| l.issue.clone()).collect();
    for issue in list.iter().filter(|i| i.thread == thread) {
        let k = key_of_issue(issue);
        if !out.iter().any(|o| keys_equal(o, &k)) {
            out.push(k);
        }
    }
    out
}

/// Uma escrita numa issue do GitHub, feita pela `gh`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperacaoGh {
    Comentar(String),
    Fechar,
    Reabrir,
    Editar { title: String, body: String },
    /// `gh issue close --reason "not planned"`: fechada sem concluir.
    FecharNaoPlanejada,
    Etiqueta { nome: String, acrescentar: bool },
    Responsavel { login: String, acrescentar: bool },
}

/// Os argumentos da `gh` e o texto que vai pela entrada padrão (sem escapar nada na linha de comando).
/// `None` quando a chave não é `dono/repo#n`.
pub fn gh_issue_args(key: &str, op: &OperacaoGh) -> Option<(Vec<String>, Option<String>)> {
    let (repo, numero) = key.rsplit_once('#')?;
    let numero: u64 = numero.parse().ok().filter(|n| *n > 0)?;
    let (owner, name) = repo.split_once('/')?;
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return None;
    }
    let base = |verbo: &str| vec!["issue".to_owned(), verbo.to_owned(), numero.to_string(), "--repo".to_owned(), repo.to_owned()];
    Some(match op {
        OperacaoGh::Comentar(body) => {
            let mut a = base("comment");
            a.extend(["--body-file".to_owned(), "-".to_owned()]);
            (a, Some(body.trim().to_owned()))
        }
        OperacaoGh::Fechar => (base("close"), None),
        OperacaoGh::FecharNaoPlanejada => {
            let mut a = base("close");
            a.extend(["--reason".to_owned(), "not planned".to_owned()]);
            (a, None)
        }
        OperacaoGh::Etiqueta { nome, acrescentar } => (super::issues_extras::gh_args(key, super::issues_extras::Campo::Etiqueta, nome, *acrescentar)?, None),
        OperacaoGh::Responsavel { login, acrescentar } => (super::issues_extras::gh_args(key, super::issues_extras::Campo::Responsavel, login, *acrescentar)?, None),
        OperacaoGh::Reabrir => (base("reopen"), None),
        OperacaoGh::Editar { title, body } => {
            let mut a = base("edit");
            a.extend(["--title".to_owned(), title.trim().to_owned(), "--body-file".to_owned(), "-".to_owned()]);
            (a, Some(body.trim().to_owned()))
        }
    })
}

/// Depois que a `gh` aceitou, a cópia local recebe a mesma mudança.
pub fn aplicar_gh(list: &mut [Issue], registro: &Registro, key: &str, op: &OperacaoGh, now_ms: i64) -> Result<(), ErroIssue> {
    match op {
        OperacaoGh::Comentar(body) => comentar(list, registro, key, body, now_ms),
        OperacaoGh::Fechar => mudar_estado(list, registro, key, Category::Closed, now_ms),
        OperacaoGh::Reabrir => mudar_estado(list, registro, key, Category::Open, now_ms),
        OperacaoGh::Editar { title, body } => atualizar(list, registro, key, Mudanca { title: Some(title.clone()), body: Some(body.clone()), ..Default::default() }, now_ms),
        OperacaoGh::FecharNaoPlanejada => fechar_nao_planejada(list, registro, key, now_ms),
        // Etiquetas e responsáveis moram em `issues_extras`; quem chamou grava lá.
        OperacaoGh::Etiqueta { .. } | OperacaoGh::Responsavel { .. } => Ok(()),
    }
}

#[cfg(test)]
impl Registro {
    pub fn kinds(&self) -> Vec<&'static str> {
        self.trackers.iter().map(|t| t.kind).collect()
    }
}

#[cfg(test)]
impl Registro {
    pub fn standalone(&self) -> Vec<&Rastreador> {
        self.trackers.iter().filter(|t| t.standalone).collect()
    }
}

#[cfg(test)]
/// Em caixa baixa, para o escopo manter o cursor seja qual for a grafia do projeto.
pub fn list_cursor_key(host: &str, scope: &str) -> String {
    format!("{host} {}", scope.to_lowercase())
}
