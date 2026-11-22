//! Cliente local da API do Linear (GraphQL), sem servidor e sem crate de rede: o pedido sai pelo `curl` do sistema
//! com a chave e o corpo pela entrada padrão (`curl -K -`, nada na linha de comando). A chave pessoal vai como está
//! no cabeçalho `Authorization` (não é `Bearer`), fica no cofre do usuário do Windows (DPAPI) ou em `LINEAR_API_KEY`,
//! e a conexão é testada lendo o `viewer` antes de gravar. A lista não pede descrição (a linha não mostra corpo), o
//! filtro de "atribuídas a mim" convive com o de responsável (os dois valem), mover de estado usa um estado da
//! própria equipe pelo nome e recusa chave de outra equipe, e limite de uso devolve quando tentar de novo.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT — `packages/issue-tracker-linear/src/server/`
//! (`LinearApi.ts`, `LinearApi.graphql.ts`, `LinearIssueTracker.ts`) e `apps/server/src/issue/`
//! (`IssueTrackerConnections.ts`, `IssueTrackerHostLive.ts`).

use super::issues::{Category, Issue};
use serde_json::{Value, json};

pub const API_URL: &str = "https://api.linear.app/graphql";

const USUARIO: &str = "fragment LinearUser on User{id name displayName email avatarUrl}";
const ESTADO: &str = "fragment LinearWorkflowState on WorkflowState{id name type position}";
const ISSUE: &str = "fragment LinearIssue on Issue{id identifier number title url createdAt updatedAt completedAt canceledAt state{...LinearWorkflowState}team{key}creator{...LinearUser}assignee{...LinearUser}labels{nodes{id name color}}}";

pub fn doc_viewer() -> String {
    format!("query T3Viewer{{viewer{{...LinearUser}}organization{{urlKey}}teams(first:250){{nodes{{id key name}}}}}} {USUARIO}")
}

pub fn doc_issues() -> String {
    format!("query T3Issues($first:Int! $after:String $filter:IssueFilter! $orderBy:PaginationOrderBy!){{issues(first:$first after:$after filter:$filter orderBy:$orderBy){{nodes{{...LinearIssue}}pageInfo{{hasNextPage endCursor}}}}}} {ISSUE} {ESTADO} {USUARIO}")
}

pub fn doc_issue() -> String {
    format!("query T3Issue($id:String! $comments:Int!){{issue(id:$id){{...LinearIssue description team{{states(first:100){{nodes{{...LinearWorkflowState}}}}}}comments(first:$comments orderBy:createdAt){{nodes{{id body createdAt url user{{...LinearUser}}}}pageInfo{{hasNextPage endCursor}}}}}}}} {ISSUE} {ESTADO} {USUARIO}")
}

pub fn doc_equipe() -> String {
    format!("query T3Team($key:String!){{teams(first:1 filter:{{key:{{eq:$key}}}}){{nodes{{id key name states(first:100){{nodes{{...LinearWorkflowState}}}}}}}}}} {ESTADO}")
}

pub const DOC_ATUALIZAR: &str = "mutation T3IssueUpdate($id:String! $input:IssueUpdateInput!){issueUpdate(id:$id input:$input){success}}";
pub const DOC_COMENTAR: &str = "mutation T3CommentCreate($input:CommentCreateInput!){commentCreate(input:$input){success}}";

/// O corpo JSON de um pedido GraphQL.
pub fn corpo(doc: &str, variaveis: Value) -> String {
    json!({ "query": doc, "variables": variaveis }).to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoLista {
    Abertas,
    Fechadas,
    Todas,
}

/// O filtro da lista de uma equipe. "Atribuídas a mim" e um responsável escolhido valem os dois (o segundo vai no
/// `and`), e cada etiqueta também.
pub fn filtro_lista(equipe: &str, estado: EstadoLista, eu: Option<&str>, etiquetas: &[String], responsavel: Option<&str>) -> Value {
    let mut f = json!({ "team": { "key": { "eq": equipe } } });
    let fechados = json!(["completed", "canceled", "duplicate"]);
    match estado {
        EstadoLista::Abertas => f["state"] = json!({ "type": { "nin": fechados } }),
        EstadoLista::Fechadas => f["state"] = json!({ "type": { "in": fechados } }),
        EstadoLista::Todas => {}
    }
    if let Some(eu) = eu {
        f["assignee"] = json!({ "displayName": { "eq": eu } });
    }
    let mut e: Vec<Value> = Vec::new();
    if let Some(r) = responsavel {
        e.push(json!({ "assignee": { "displayName": { "eq": r } } }));
    }
    e.extend(etiquetas.iter().map(|l| json!({ "labels": { "some": { "name": { "eq": l } } } })));
    if !e.is_empty() {
        f["and"] = json!(e);
    }
    f
}

/// As opções do `curl` lidas da entrada padrão (`curl -K -`): a chave e o corpo não aparecem na lista de processos.
pub fn config_curl(chave: &str, url: &str, corpo: &str) -> String {
    let aspas = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r");
    format!(
        "url = \"{}\"\nrequest = \"POST\"\nsilent\nshow-error\ndump-header = \"-\"\nheader = \"Content-Type: application/json\"\nheader = \"Authorization: {}\"\ndata-binary = \"{}\"\n",
        aspas(url),
        aspas(chave.trim()),
        aspas(corpo)
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErroLinear {
    /// Sem chave, chave recusada ou revogada.
    SemAutorizacao(String),
    /// Limite de uso; `tentar_em` é o instante (ms) do cabeçalho de reinício.
    Limite { tentar_em: Option<i64> },
    Falhou(String),
}

impl std::fmt::Display for ErroLinear {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErroLinear::SemAutorizacao(d) => write!(f, "Linear sem autorização: {d}"),
            ErroLinear::Limite { .. } => write!(f, "O Linear pediu uma pausa (limite de uso). Tente de novo daqui a pouco."),
            ErroLinear::Falhou(d) => write!(f, "O Linear recusou: {d}"),
        }
    }
}

/// Lê a saída do `curl` com cabeçalhos (`dump-header -`): status, limite de uso e os erros GraphQL.
pub fn ler_resposta(saida: &str) -> Result<Value, ErroLinear> {
    let saida = saida.replace("\r\n", "\n");
    // Pode haver mais de um bloco de cabeçalho (100 Continue); o corpo vem depois do último.
    let mut resto = saida.as_str();
    let mut cabecalho = "";
    while resto.starts_with("HTTP/") {
        match resto.split_once("\n\n") {
            Some((c, r)) => {
                cabecalho = c;
                resto = r;
            }
            None => {
                cabecalho = resto;
                resto = "";
            }
        }
    }
    let status: u16 = cabecalho.lines().next().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse().ok()).unwrap_or(200);
    let reinicio = cabecalho.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case("x-ratelimit-requests-reset").then(|| v.trim().parse::<i64>().ok()).flatten()
    });
    if status == 429 {
        return Err(ErroLinear::Limite { tentar_em: reinicio });
    }
    let corpo: Value = serde_json::from_str(resto.trim()).map_err(|_| ErroLinear::Falhou(format!("resposta HTTP {status} sem JSON")))?;
    if let Some(erros) = corpo["errors"].as_array().filter(|e| !e.is_empty()) {
        let codigo = |c: &str| erros.iter().any(|e| e["extensions"]["code"].as_str() == Some(c));
        let msg = erros[0]["message"].as_str().unwrap_or("erro").to_owned();
        if status == 401 || codigo("AUTHENTICATION_ERROR") || codigo("FORBIDDEN") {
            return Err(ErroLinear::SemAutorizacao(msg));
        }
        if codigo("RATELIMITED") {
            return Err(ErroLinear::Limite { tentar_em: reinicio });
        }
        return Err(ErroLinear::Falhou(msg));
    }
    if status == 401 || status == 403 {
        return Err(ErroLinear::SemAutorizacao(format!("HTTP {status}")));
    }
    if status >= 400 {
        return Err(ErroLinear::Falhou(format!("HTTP {status}")));
    }
    Ok(corpo["data"].clone())
}

/// O estado de uma issue do Linear no formato do T3: (categoria, nome, motivo de fechamento).
pub fn estado(no: &Value) -> (Category, String, Option<String>) {
    let nome = no["state"]["name"].as_str().unwrap_or("?").to_owned();
    match no["state"]["type"].as_str().unwrap_or("") {
        "completed" => (Category::Closed, nome, Some("completed".into())),
        t @ ("canceled" | "duplicate") => (Category::Closed, nome, Some(t.into())),
        _ => (Category::Open, nome, None),
    }
}

fn ms(iso: Option<&str>) -> i64 {
    let Some(s) = iso.filter(|s| s.len() >= 19) else { return 0 };
    let n = |a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    let (y, m, d) = (n(0, 4), n(5, 7), n(8, 10));
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let dias = era * 146_097 + doe - 719_468;
    (dias * 86_400 + n(11, 13) * 3600 + n(14, 16) * 60 + n(17, 19)) * 1000
}

/// Uma linha da lista vira ficha do Rizoma (chave = identificador, equipe = escopo, espaço tirado da URL).
pub fn ficha(no: &Value) -> Option<Issue> {
    let key = no["identifier"].as_str()?.to_owned();
    let url = no["url"].as_str().unwrap_or("").to_owned();
    let (category, state, motivo) = estado(no);
    // A ficha não guarda o motivo; um nome próprio de estado cancelado leva a marca para o glifo cortado.
    let state = match motivo.as_deref() {
        Some("canceled") | Some("duplicate") if super::issue_apresentacao::motivo_de_fechamento(&state, None).is_none() => format!("{state} (cancelada)"),
        _ => state,
    };
    let workspace = super::issues::parse_linear_url(&url).map(|u| u.workspace).unwrap_or_default();
    Some(Issue {
        title: no["title"].as_str().unwrap_or("").to_owned(),
        body: no["description"].as_str().unwrap_or("").to_owned(),
        state,
        category,
        url,
        tracker: "linear".into(),
        scope: no["team"]["key"].as_str().unwrap_or_else(|| key.split('-').next().unwrap_or("")).to_owned(),
        workspace,
        thread: String::new(),
        project: String::new(),
        created_ms: ms(no["createdAt"].as_str()),
        updated_ms: ms(no["updatedAt"].as_str()),
        comments: Vec::new(),
        key,
    })
}

/// Página da lista: as fichas e o cursor seguinte.
pub fn pagina(dados: &Value) -> (Vec<Issue>, Option<String>) {
    let nos = dados["issues"]["nodes"].as_array().cloned().unwrap_or_default();
    let info = &dados["issues"]["pageInfo"];
    let cursor = if info["hasNextPage"].as_bool() == Some(true) { info["endCursor"].as_str().map(str::to_owned) } else { None };
    (nos.iter().filter_map(ficha).collect(), cursor)
}

/// Traz as fichas do Linear para a lista: atualiza as que já existem (título, estado, URL), acrescenta as novas.
pub fn importar(lista: &mut Vec<Issue>, vindas: Vec<Issue>) -> usize {
    let mut novas = 0;
    for v in vindas {
        match lista.iter_mut().find(|i| i.tracker == "linear" && i.key.eq_ignore_ascii_case(&v.key)) {
            Some(i) => {
                i.title = v.title;
                i.state = v.state;
                i.category = v.category;
                i.url = v.url;
                i.updated_ms = i.updated_ms.max(v.updated_ms);
            }
            None => {
                lista.push(v);
                novas += 1;
            }
        }
    }
    novas
}

/// `setState`: o estado da equipe com esse nome. Chave de outra equipe é recusada antes de escrever.
pub fn escolher_estado(equipe: &str, estados: &[Value], chave: &str, nome: &str) -> Result<String, String> {
    let da_chave = chave.split('-').next().unwrap_or("");
    if !da_chave.eq_ignore_ascii_case(equipe) {
        return Err(format!("A issue {chave} é da equipe {da_chave}, não de {equipe}."));
    }
    estados
        .iter()
        .find(|s| s["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(nome.trim())))
        .and_then(|s| s["id"].as_str().map(str::to_owned))
        .ok_or_else(|| format!("A equipe {equipe} não tem estado \"{}\".", nome.trim()))
}

/// O estado de conclusão da equipe (o de menor posição entre os `completed`), para "Fechar como concluída".
pub fn estado_concluido(estados: &[Value], tipo: &str) -> Option<String> {
    estados
        .iter()
        .filter(|s| s["type"].as_str() == Some(tipo))
        .min_by(|a, b| a["position"].as_f64().unwrap_or(0.0).total_cmp(&b["position"].as_f64().unwrap_or(0.0)))
        .and_then(|s| s["name"].as_str().map(str::to_owned))
}

/// Faz um pedido pelo `curl`. Sem chave: sem autorização, sem rede.
pub fn pedir(chave: Option<&str>, corpo: &str) -> Result<Value, ErroLinear> {
    let chave = chave.map(str::trim).filter(|c| !c.is_empty()).ok_or_else(|| ErroLinear::SemAutorizacao("o Linear não está conectado.".into()))?;
    let cwd = std::env::temp_dir();
    let saida = crate::gitops::run_program("curl", &cwd, &["-K", "-"], Some(&config_curl(chave, API_URL, corpo))).map_err(ErroLinear::Falhou)?;
    ler_resposta(&saida)
}

/// `IssueTrackerConnections.test`: lê o `viewer` com a chave nova e devolve (nome, espaço).
pub fn testar_chave(chave: &str) -> Result<(String, String), ErroLinear> {
    let dados = pedir(Some(chave), &corpo(&doc_viewer(), json!({})))?;
    let nome = dados["viewer"]["displayName"].as_str().or(dados["viewer"]["name"].as_str()).unwrap_or("?").to_owned();
    Ok((nome, dados["organization"]["urlKey"].as_str().unwrap_or("").to_owned()))
}

/// O arquivo do cofre (DPAPI do usuário atual) com a chave do Linear.
pub fn arquivo_do_cofre(pasta: &std::path::Path) -> std::path::PathBuf {
    pasta.join("linear-chave.dpapi")
}

/// O script do PowerShell que protege (ou abre) a chave com a DPAPI do usuário; a chave passa pela entrada padrão.
pub fn script_cofre(proteger: bool) -> &'static str {
    if proteger {
        "Add-Type -AssemblyName System.Security; $s=[Console]::In.ReadToEnd(); $b=[Text.Encoding]::UTF8.GetBytes($s.Trim()); [IO.File]::WriteAllBytes($env:RZ_COFRE,[Security.Cryptography.ProtectedData]::Protect($b,$null,'CurrentUser'))"
    } else {
        "Add-Type -AssemblyName System.Security; $b=[IO.File]::ReadAllBytes($env:RZ_COFRE); [Console]::Out.Write([Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect($b,$null,'CurrentUser')))"
    }
}

fn powershell_cofre(arquivo: &std::path::Path, proteger: bool, entrada: Option<&str>) -> Result<String, String> {
    use std::io::Write;
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script_cofre(proteger)]).env("RZ_COFRE", arquivo);
    cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut filho = cmd.spawn().map_err(|e| e.to_string())?;
    if let Some(mut si) = filho.stdin.take() {
        let _ = si.write_all(entrada.unwrap_or("").as_bytes());
    }
    let saida = filho.wait_with_output().map_err(|e| e.to_string())?;
    if saida.status.success() { Ok(String::from_utf8_lossy(&saida.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&saida.stderr).trim().to_owned()) }
}

/// `IssueTrackerHostLive.credentials.set`.
pub fn guardar_chave(pasta: &std::path::Path, chave: &str) -> Result<(), String> {
    powershell_cofre(&arquivo_do_cofre(pasta), true, Some(chave)).map(|_| ())
}

/// `credentials.get`: `LINEAR_API_KEY` vence; senão o cofre.
pub fn ler_chave(pasta: &std::path::Path) -> Option<String> {
    if let Ok(k) = std::env::var("LINEAR_API_KEY")
        && !k.trim().is_empty()
    {
        return Some(k.trim().to_owned());
    }
    let arquivo = arquivo_do_cofre(pasta);
    if !arquivo.is_file() {
        return None;
    }
    powershell_cofre(&arquivo, false, None).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// `credentials.remove`.
pub fn esquecer_chave(pasta: &std::path::Path) -> bool {
    std::fs::remove_file(arquivo_do_cofre(pasta)).is_ok()
}

/// Uma escrita numa issue do Linear: (documento, variáveis). Mudar de estado usa os `estados` da `equipe` lidos antes;
/// chave de outra equipe é recusada.
pub fn pedido_de_escrita(equipe: &str, chave_issue: &str, op: &super::issues_servico::OperacaoGh, estados: &[Value]) -> Result<(&'static str, Value), String> {
    use super::issues_servico::OperacaoGh as Op;
    let mover = |tipo: &str| -> Result<(&'static str, Value), String> {
        let nome = estado_concluido(estados, tipo).ok_or_else(|| format!("A equipe {equipe} não tem estado do tipo {tipo}."))?;
        let id = escolher_estado(equipe, estados, chave_issue, &nome)?;
        Ok((DOC_ATUALIZAR, json!({ "id": chave_issue, "input": { "stateId": id } })))
    };
    match op {
        Op::Comentar(texto) if !texto.trim().is_empty() => Ok((DOC_COMENTAR, json!({ "input": { "issueId": chave_issue, "body": texto.trim() } }))),
        Op::Comentar(_) => Err("Escreva o comentário.".into()),
        Op::Editar { title, body } if !title.trim().is_empty() => Ok((DOC_ATUALIZAR, json!({ "id": chave_issue, "input": { "title": title.trim(), "description": body.trim() } }))),
        Op::Editar { .. } => Err("O título não pode ficar vazio.".into()),
        Op::Fechar => mover("completed"),
        Op::FecharNaoPlanejada => mover("canceled"),
        // Reabrir volta para o primeiro estado "a fazer" da equipe (ou o backlog).
        Op::Reabrir => mover("unstarted").or_else(|_| mover("backlog")),
        Op::Etiqueta { .. } | Op::Responsavel { .. } => Err("Etiquetas e responsáveis do Linear ficam nesta lista.".into()),
    }
}

/// Faz a escrita: lê os estados da equipe quando precisa, manda a mutação e confere `success`.
pub fn escrever(chave: Option<&str>, chave_issue: &str, op: &super::issues_servico::OperacaoGh) -> Result<String, ErroLinear> {
    use super::issues_servico::OperacaoGh as Op;
    let equipe = chave_issue.split('-').next().unwrap_or("");
    let estados: Vec<Value> = if matches!(op, Op::Fechar | Op::FecharNaoPlanejada | Op::Reabrir) {
        let dados = pedir(chave, &corpo(&doc_equipe(), json!({ "key": equipe })))?;
        dados["teams"]["nodes"][0]["states"]["nodes"].as_array().cloned().unwrap_or_default()
    } else {
        Vec::new()
    };
    let (doc, vars) = pedido_de_escrita(equipe, chave_issue, op, &estados).map_err(ErroLinear::Falhou)?;
    let dados = pedir(chave, &corpo(doc, vars))?;
    let ok = dados["issueUpdate"]["success"].as_bool().or(dados["commentCreate"]["success"].as_bool()).unwrap_or(false);
    if ok { Ok(String::new()) } else { Err(ErroLinear::Falhou("o Linear não aplicou a mudança.".into())) }
}
