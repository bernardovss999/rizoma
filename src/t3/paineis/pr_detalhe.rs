//! Detalhe do PR: abas Resumo, Linha do tempo, Código e Guia; ações pelo `gh` local.
//! Origem: pullRequestDetail.logic.ts, PullRequestSummaryTab/TimelineTab/CodeTab/GuideTab, ChangeBreakdownGrid,
//! PullRequestStack*, PullRequestLabelPicker, PullRequestReviewerPicker, PullRequestReactions, changeRequestTerm.
use serde_json::Value;

pub const CAMPOS_DETALHE: &str = "number,title,body,state,isDraft,author,baseRefName,headRefName,labels,reviewRequests,reviews,comments,commits,files,additions,deletions,url,mergeable,reactionGroups,statusCheckRollup,reviewDecision";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aba {
    Resumo,
    LinhaDoTempo,
    Codigo,
    Guia,
}

pub const ABAS: [(Aba, &str); 4] = [(Aba::Resumo, "Resumo"), (Aba::LinhaDoTempo, "Linha do tempo"), (Aba::Codigo, "Código"), (Aba::Guia, "Guia")];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arquivo {
    pub caminho: String,
    pub adicoes: u64,
    pub remocoes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TipoEvento {
    Commit,
    Comentario,
    Aprovou,
    PediuMudancas,
    Revisou,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evento {
    pub tipo: TipoEvento,
    pub autor: String,
    pub texto: String,
    pub data: String,
    pub reacoes: Vec<(String, u64)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Detalhe {
    pub numero: u64,
    pub titulo: String,
    pub corpo: String,
    pub estado: String,
    pub rascunho: bool,
    pub autor: String,
    pub base: String,
    pub ramo: String,
    pub rotulos: Vec<String>,
    pub revisores: Vec<String>,
    pub arquivos: Vec<Arquivo>,
    pub adicoes: u64,
    pub remocoes: u64,
    pub url: String,
    pub mesclavel: String,
    pub reacoes: Vec<(String, u64)>,
    pub eventos: Vec<Evento>,
    /// Checagens (nome, resultado: `sucesso`, `falha` ou `pendente`).
    pub checagens: Vec<(String, String)>,
}

fn texto(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_owned()
}

fn login(v: &Value) -> String {
    v.get("author").or_else(|| v.get("login").map(|_| v)).map(|a| texto(a, "login")).unwrap_or_default()
}

fn emoji(conteudo: &str) -> &'static str {
    match conteudo {
        "THUMBS_UP" => "👍",
        "THUMBS_DOWN" => "👎",
        "LAUGH" => "😄",
        "HOORAY" => "🎉",
        "CONFUSED" => "😕",
        "HEART" => "❤️",
        "ROCKET" => "🚀",
        "EYES" => "👀",
        _ => "•",
    }
}

fn reacoes(v: &Value, chave: &str) -> Vec<(String, u64)> {
    v.get(chave)
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    let n = g.get("users").and_then(|u| u.get("totalCount")).and_then(|n| n.as_u64()).unwrap_or(0);
                    (n > 0).then(|| (emoji(&texto(g, "content")).to_owned(), n))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Lê `gh pr view --json <CAMPOS_DETALHE>`.
pub fn ler_detalhe(raw: &str) -> Result<Detalhe, String> {
    let v: Value = serde_json::from_str(raw).map_err(|e| format!("Resposta do gh ilegível: {e}"))?;
    let numero = v.get("number").and_then(|n| n.as_u64()).ok_or("Resposta do gh sem número de PR.")?;
    let lista = |k: &str| v.get(k).and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let mut eventos = Vec::new();
    for c in lista("commits") {
        eventos.push(Evento { tipo: TipoEvento::Commit, autor: c.get("authors").and_then(|a| a.get(0)).map(|a| texto(a, "login")).unwrap_or_default(), texto: texto(&c, "messageHeadline"), data: texto(&c, "committedDate"), reacoes: vec![] });
    }
    for c in lista("comments") {
        eventos.push(Evento { tipo: TipoEvento::Comentario, autor: login(&c), texto: texto(&c, "body"), data: texto(&c, "createdAt"), reacoes: reacoes(&c, "reactionGroups") });
    }
    for r in lista("reviews") {
        let tipo = match texto(&r, "state").as_str() {
            "APPROVED" => TipoEvento::Aprovou,
            "CHANGES_REQUESTED" => TipoEvento::PediuMudancas,
            _ => TipoEvento::Revisou,
        };
        eventos.push(Evento { tipo, autor: login(&r), texto: texto(&r, "body"), data: texto(&r, "submittedAt"), reacoes: vec![] });
    }
    eventos.sort_by(|a, b| a.data.cmp(&b.data));
    let nomes = |k: &str, campo: &str| -> Vec<String> { lista(k).iter().filter_map(|i| i.get(campo).and_then(|n| n.as_str()).map(str::to_owned)).collect() };
    Ok(Detalhe {
        numero,
        titulo: texto(&v, "title"),
        corpo: texto(&v, "body"),
        estado: texto(&v, "state"),
        rascunho: v.get("isDraft").and_then(|d| d.as_bool()).unwrap_or(false),
        autor: login(&v),
        base: texto(&v, "baseRefName"),
        ramo: texto(&v, "headRefName"),
        rotulos: nomes("labels", "name"),
        revisores: nomes("reviewRequests", "login"),
        arquivos: lista("files").iter().map(|f| Arquivo { caminho: texto(f, "path"), adicoes: f.get("additions").and_then(|n| n.as_u64()).unwrap_or(0), remocoes: f.get("deletions").and_then(|n| n.as_u64()).unwrap_or(0) }).collect(),
        adicoes: v.get("additions").and_then(|n| n.as_u64()).unwrap_or(0),
        remocoes: v.get("deletions").and_then(|n| n.as_u64()).unwrap_or(0),
        url: texto(&v, "url"),
        mesclavel: texto(&v, "mergeable"),
        reacoes: reacoes(&v, "reactionGroups"),
        eventos,
        checagens: checagens_do_json(&v),
    })
}

/// `statusCheckRollup` do `gh`: cada item é uma checagem (`CheckRun`) ou um status (`StatusContext`).
pub fn checagens_do_json(v: &Value) -> Vec<(String, String)> {
    v.get("statusCheckRollup")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .map(|c| {
                    let nome = ["name", "context"].iter().map(|k| texto(c, k)).find(|n| !n.is_empty()).unwrap_or_else(|| "checagem".into());
                    let resultado = [texto(c, "conclusion"), texto(c, "state")].into_iter().find(|r| !r.is_empty()).unwrap_or_default();
                    let r = match resultado.to_ascii_uppercase().as_str() {
                        "SUCCESS" | "NEUTRAL" | "SKIPPED" => "sucesso",
                        "FAILURE" | "ERROR" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE" => "falha",
                        _ => "pendente",
                    };
                    (nome, r.to_owned())
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Termo da forge (`changeRequestTerm.ts`): GitHub usa "pull request".
pub fn termo(forge: &str) -> &'static str {
    match forge {
        "gitlab" => "merge request",
        "gerrit" => "change request",
        _ => "pull request",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Categoria {
    Codigo,
    Testes,
    Docs,
    Config,
    Outros,
}

pub fn categoria(caminho: &str) -> Categoria {
    let c = caminho.to_lowercase();
    let ext = c.rsplit('.').next().unwrap_or("");
    if c.contains("/test") || c.contains("tests/") || c.contains(".test.") || c.contains(".spec.") || c.contains("_test.") {
        Categoria::Testes
    } else if matches!(ext, "md" | "mdx" | "txt" | "rst") || c.starts_with("docs/") {
        Categoria::Docs
    } else if matches!(ext, "json" | "toml" | "yaml" | "yml" | "lock" | "ini" | "env") || c.starts_with(".github/") {
        Categoria::Config
    } else if matches!(ext, "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "java" | "c" | "cpp" | "h" | "cs" | "css" | "html" | "rb" | "php" | "kt" | "swift") {
        Categoria::Codigo
    } else {
        Categoria::Outros
    }
}

pub fn rotulo_categoria(c: Categoria) -> &'static str {
    match c {
        Categoria::Codigo => "Código",
        Categoria::Testes => "Testes",
        Categoria::Docs => "Documentação",
        Categoria::Config => "Configuração",
        Categoria::Outros => "Outros",
    }
}

/// `ChangeBreakdownGrid`: linhas alteradas por categoria, da maior para a menor.
pub fn detalhamento(arquivos: &[Arquivo]) -> Vec<(Categoria, u64, u64)> {
    let mut mapa: std::collections::BTreeMap<Categoria, (u64, u64)> = Default::default();
    for a in arquivos {
        let e = mapa.entry(categoria(&a.caminho)).or_default();
        e.0 += a.adicoes;
        e.1 += a.remocoes;
    }
    let mut v: Vec<_> = mapa.into_iter().map(|(c, (a, r))| (c, a, r)).collect();
    v.sort_by(|x, y| (y.1 + y.2).cmp(&(x.1 + x.2)));
    v
}

/// Uma parada do Guia: um grupo de arquivos lido de uma vez, do mais central para o mais periférico.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parada {
    pub titulo: String,
    pub arquivos: Vec<String>,
    pub adicoes: u64,
    pub remocoes: u64,
}

/// Guia local do PR: agrupa por pasta de primeiro nível (código antes de testes, docs e config por último).
pub fn guia(arquivos: &[Arquivo]) -> Vec<Parada> {
    let mut grupos: std::collections::BTreeMap<(Categoria, String), Parada> = Default::default();
    for a in arquivos {
        let pasta = a.caminho.split('/').next().filter(|_| a.caminho.contains('/')).unwrap_or("(raiz)").to_owned();
        let p = grupos.entry((categoria(&a.caminho), pasta.clone())).or_insert_with(|| Parada { titulo: pasta, arquivos: vec![], adicoes: 0, remocoes: 0 });
        p.arquivos.push(a.caminho.clone());
        p.adicoes += a.adicoes;
        p.remocoes += a.remocoes;
    }
    grupos.into_values().collect()
}

/// Pilha de PRs (`PullRequestStack*`): a cadeia ramo→base que passa pelo PR, da base para a ponta.
/// Cada item é (número, ramo, base).
pub fn pilha(prs: &[(u64, String, String)], atual: u64) -> Vec<u64> {
    let Some(inicio) = prs.iter().find(|p| p.0 == atual) else { return vec![] };
    let mut para_baixo = vec![inicio.0];
    let mut cabeca = inicio;
    while let Some(pai) = prs.iter().find(|p| p.1 == cabeca.2 && !para_baixo.contains(&p.0)) {
        para_baixo.push(pai.0);
        cabeca = pai;
    }
    para_baixo.reverse();
    let mut ponta = inicio;
    while let Some(filho) = prs.iter().find(|p| p.2 == ponta.1 && !para_baixo.contains(&p.0)) {
        para_baixo.push(filho.0);
        ponta = filho;
    }
    if para_baixo.len() < 2 { vec![] } else { para_baixo }
}

fn args(base: &[&str], extra: &[&str]) -> Vec<String> {
    base.iter().chain(extra.iter()).map(|s| (*s).to_owned()).collect()
}

fn n(pr: u64) -> String {
    pr.to_string()
}

pub fn args_comentar(pr: u64, corpo: &str) -> Vec<String> {
    args(&["pr", "comment", &n(pr), "--body", corpo], &[])
}

/// `acao`: `approve`, `request-changes` ou `comment`. Pedir mudanças e comentar exigem corpo.
pub fn args_revisar(pr: u64, acao: &str, corpo: &str) -> Result<Vec<String>, String> {
    if !matches!(acao, "approve" | "request-changes" | "comment") {
        return Err(format!("Ação de revisão desconhecida: {acao}"));
    }
    if acao != "approve" && corpo.trim().is_empty() {
        return Err("Escreva um comentário para enviar a revisão.".into());
    }
    let flag = format!("--{acao}");
    Ok(if corpo.trim().is_empty() { args(&["pr", "review", &n(pr), &flag], &[]) } else { args(&["pr", "review", &n(pr), &flag, "--body", corpo], &[]) })
}

pub fn args_titulo(pr: u64, titulo: &str) -> Result<Vec<String>, String> {
    let t = titulo.trim();
    if t.is_empty() {
        return Err("O título não pode ficar vazio.".into());
    }
    Ok(args(&["pr", "edit", &n(pr), "--title", t], &[]))
}

pub fn args_base(pr: u64, base: &str) -> Result<Vec<String>, String> {
    let b = base.trim();
    if b.is_empty() {
        return Err("Escolha o ramo base.".into());
    }
    Ok(args(&["pr", "edit", &n(pr), "--base", b], &[]))
}

pub fn args_rotulo(pr: u64, rotulo: &str, adicionar: bool) -> Vec<String> {
    args(&["pr", "edit", &n(pr), if adicionar { "--add-label" } else { "--remove-label" }, rotulo], &[])
}

pub fn args_revisor(pr: u64, login: &str, adicionar: bool) -> Vec<String> {
    args(&["pr", "edit", &n(pr), if adicionar { "--add-reviewer" } else { "--remove-reviewer" }, login], &[])
}

/// `gh pr ready` tira do rascunho; com `--undo` volta para rascunho.
pub fn args_rascunho(pr: u64, voltar: bool) -> Vec<String> {
    if voltar { args(&["pr", "ready", &n(pr), "--undo"], &[]) } else { args(&["pr", "ready", &n(pr)], &[]) }
}

pub fn args_fechar_ou_reabrir(pr: u64, reabrir: bool) -> Vec<String> {
    args(&["pr", if reabrir { "reopen" } else { "close" }, &n(pr)], &[])
}

/// Reação a um comentário pela API (`gh api`), conteúdo do GitHub (`+1`, `heart`…).
pub fn args_reacao(repo_e_comentario: &str, conteudo: &str) -> Vec<String> {
    args(&["api", "-X", "POST", &format!("{repo_e_comentario}/reactions"), "-f", &format!("content={conteudo}")], &[])
}

/// Resolve um thread de revisão (mutation GraphQL).
pub fn args_resolver_thread(id: &str, resolver: bool) -> Vec<String> {
    let mutation = if resolver { "resolveReviewThread" } else { "unresolveReviewThread" };
    args(&["api", "graphql", "-f", &format!("query=mutation($id:ID!){{{mutation}(input:{{threadId:$id}}){{thread{{isResolved}}}}}}"), "-f", &format!("id={id}")], &[])
}

#[cfg(test)]
mod tests_checagens {
    use super::*;

    // statusCheckRollup real do gh: sucesso, falha, pendente (sem conclusão) e contexto de status antigo.
    #[test]
    fn checagens_viram_sucesso_falha_ou_pendente() {
        let raw = r#"{"number":1,"statusCheckRollup":[
            {"name":"build","status":"COMPLETED","conclusion":"SUCCESS"},
            {"name":"lint","status":"COMPLETED","conclusion":"FAILURE"},
            {"name":"e2e","status":"IN_PROGRESS","conclusion":""},
            {"context":"ci/legado","state":"SUCCESS"}]}"#;
        let d = ler_detalhe(raw).unwrap();
        assert_eq!(d.checagens, vec![("build".into(), "sucesso".into()), ("lint".into(), "falha".into()), ("e2e".into(), "pendente".into()), ("ci/legado".into(), "sucesso".into())]);
        assert!(ler_detalhe(r#"{"number":2}"#).unwrap().checagens.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = r#"{"number":9,"title":"Nova tela","body":"corpo","state":"OPEN","isDraft":false,"author":{"login":"ana"},
      "baseRefName":"main","headRefName":"feat","labels":[{"name":"ui"}],"reviewRequests":[{"login":"bia"}],
      "reviews":[{"author":{"login":"bia"},"state":"CHANGES_REQUESTED","body":"ajuste","submittedAt":"2026-11-02T10:00:00Z"},
                 {"author":{"login":"caio"},"state":"APPROVED","body":"","submittedAt":"2026-11-04T10:00:00Z"}],
      "comments":[{"author":{"login":"ana"},"body":"oi","createdAt":"2026-11-03T10:00:00Z","reactionGroups":[{"content":"HEART","users":{"totalCount":2}},{"content":"EYES","users":{"totalCount":0}}]}],
      "commits":[{"messageHeadline":"primeiro","committedDate":"2026-11-01T10:00:00Z","authors":[{"login":"ana"}]}],
      "files":[{"path":"src/a.rs","additions":10,"deletions":2},{"path":"tests/a.rs","additions":5,"deletions":0},{"path":"README.md","additions":1,"deletions":1}],
      "additions":16,"deletions":3,"url":"u","mergeable":"MERGEABLE","reactionGroups":[]}"#;

    #[test]
    fn linha_do_tempo_junta_commits_comentarios_e_revisoes_em_ordem() {
        let d = ler_detalhe(RAW).unwrap();
        let tipos: Vec<_> = d.eventos.iter().map(|e| e.tipo.clone()).collect();
        assert_eq!(tipos, [TipoEvento::Commit, TipoEvento::PediuMudancas, TipoEvento::Comentario, TipoEvento::Aprovou]);
        assert_eq!(d.eventos[2].reacoes, [("❤️".to_owned(), 2)]);
        assert_eq!(d.revisores, ["bia"]);
        assert_eq!(d.base, "main");
        assert!(ler_detalhe("[]").is_err());
    }

    #[test]
    fn detalhamento_e_guia_agrupam_por_categoria_e_pasta() {
        let d = ler_detalhe(RAW).unwrap();
        let det = detalhamento(&d.arquivos);
        assert_eq!(det[0], (Categoria::Codigo, 10, 2));
        assert!(det.iter().any(|x| x.0 == Categoria::Testes && x.1 == 5));
        assert!(det.iter().any(|x| x.0 == Categoria::Docs));
        let g = guia(&d.arquivos);
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].titulo, "src", "código vem antes de testes e docs");
        assert_eq!(g[0].adicoes, 10);
    }

    #[test]
    fn pilha_segue_a_cadeia_de_ramos() {
        let prs = vec![(1, "a".to_owned(), "main".to_owned()), (2, "b".to_owned(), "a".to_owned()), (3, "c".to_owned(), "b".to_owned()), (9, "x".to_owned(), "main".to_owned())];
        assert_eq!(pilha(&prs, 2), [1, 2, 3]);
        assert_eq!(pilha(&prs, 3), [1, 2, 3]);
        assert!(pilha(&prs, 9).is_empty(), "PR sozinho não é pilha");
        assert!(pilha(&prs, 77).is_empty());
    }

    #[test]
    fn comandos_do_gh_para_cada_acao() {
        assert_eq!(args_comentar(3, "ok"), ["pr", "comment", "3", "--body", "ok"]);
        assert_eq!(args_revisar(3, "approve", "").unwrap(), ["pr", "review", "3", "--approve"]);
        assert_eq!(args_revisar(3, "request-changes", "falta teste").unwrap(), ["pr", "review", "3", "--request-changes", "--body", "falta teste"]);
        assert!(args_revisar(3, "request-changes", "  ").is_err());
        assert!(args_revisar(3, "merge", "x").is_err());
        assert_eq!(args_titulo(3, " Novo ").unwrap(), ["pr", "edit", "3", "--title", "Novo"]);
        assert!(args_titulo(3, "").is_err());
        assert_eq!(args_base(3, "dev").unwrap(), ["pr", "edit", "3", "--base", "dev"]);
        assert_eq!(args_rotulo(3, "bug", true), ["pr", "edit", "3", "--add-label", "bug"]);
        assert_eq!(args_rotulo(3, "bug", false)[3], "--remove-label");
        assert_eq!(args_revisor(3, "bia", true)[3], "--add-reviewer");
        assert_eq!(args_rascunho(3, true), ["pr", "ready", "3", "--undo"]);
        assert_eq!(args_fechar_ou_reabrir(3, true), ["pr", "reopen", "3"]);
        assert!(args_resolver_thread("T1", true)[3].contains("resolveReviewThread"));
        assert!(args_resolver_thread("T1", false)[3].contains("unresolveReviewThread"));
        assert_eq!(args_reacao("repos/o/r/issues/comments/5", "heart")[3], "repos/o/r/issues/comments/5/reactions");
        assert_eq!(termo("gitlab"), "merge request");
        assert_eq!(termo("github"), "pull request");
    }
}
