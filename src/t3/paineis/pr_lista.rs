//! Lista de PRs: envolvimento, estado, filtros, ordenação, grupos e visões salvas.
//! Origem: pullRequestList.logic.ts, pullRequestListGroups.logic.ts, pullRequestListPreferences.ts,
//! pullRequestListOptions.ts, pullRequestSavedViews.ts (apps/web/src/components/pullRequest).
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Envolvimento {
    #[default]
    All,
    Reviewing,
    Authored,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoLista {
    All,
    #[default]
    Open,
    Closed,
    Merged,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ordem {
    #[default]
    Ready,
    Blocked,
    Updated,
    Newest,
    Oldest,
    Largest,
    Smallest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rascunho {
    Only,
    Hide,
}

/// Decisão de revisão como o `gh` devolve (`reviewDecision`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Revisao {
    Approved,
    ChangesRequested,
    Required,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Checagens {
    Passing,
    Failing,
    Pending,
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub numero: u64,
    pub titulo: String,
    pub estado: EstadoLista,
    pub rascunho: bool,
    pub autor: String,
    pub rotulos: Vec<String>,
    pub revisao: Revisao,
    pub checagens: Checagens,
    pub atualizado: String,
    pub criado: String,
    pub adicoes: u64,
    pub remocoes: u64,
    pub revisores: Vec<String>,
    pub ramo: String,
    pub base: String,
    pub url: String,
}

impl Entrada {
    pub fn tamanho(&self) -> u64 {
        self.adicoes + self.remocoes
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferencias {
    pub involvement: Envolvimento,
    pub state: EstadoLista,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<Rascunho>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Revisao>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<Checagens>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    #[serde(default)]
    pub sort: Ordem,
}

/// `pullRequestListPreferences`: tira o que está vazio e limita os textos a 200 e os rótulos a 10.
pub fn normalizar(p: &Preferencias) -> Preferencias {
    let corta = |s: &Option<String>| s.as_ref().filter(|v| !v.is_empty()).map(|v| v.chars().take(200).collect::<String>());
    Preferencias {
        involvement: p.involvement,
        state: p.state,
        q: corta(&p.q),
        draft: p.draft,
        review: p.review,
        checks: p.checks,
        author: corta(&p.author),
        labels: p.labels.iter().take(10).map(|l| l.chars().take(200).collect()).collect(),
        sort: p.sort,
    }
}

/// Lê as preferências salvas; lixo ou ausência devolve o padrão (todos, abertos).
pub fn ler_preferencias(texto: Option<&str>) -> Preferencias {
    texto.and_then(|t| serde_json::from_str::<Preferencias>(t).ok()).map(|p| normalizar(&p)).unwrap_or_default()
}

pub fn gravar_preferencias(p: &Preferencias) -> String {
    serde_json::to_string(&normalizar(p)).unwrap_or_default()
}

/// Busca por texto: todos os termos aparecem no título, no número (`#12` ou `12`), no autor, no ramo ou nos rótulos.
pub fn confere_consulta(e: &Entrada, consulta: &str) -> bool {
    let alvo = format!("#{} {} {} {} {}", e.numero, e.titulo, e.autor, e.ramo, e.rotulos.join(" ")).to_lowercase();
    consulta.to_lowercase().split_whitespace().all(|t| alvo.contains(t) || alvo.contains(t.trim_start_matches('#')))
}

/// `matchesPullRequestFilters`.
pub fn confere_filtros(e: &Entrada, p: &Preferencias) -> bool {
    if p.state != EstadoLista::All && e.estado != p.state {
        return false;
    }
    match p.draft {
        Some(Rascunho::Only) if !e.rascunho => return false,
        Some(Rascunho::Hide) if e.rascunho => return false,
        _ => {}
    }
    if p.review.is_some_and(|r| r != e.revisao) || p.checks.is_some_and(|c| c != e.checagens) {
        return false;
    }
    if p.author.as_ref().is_some_and(|a| !a.eq_ignore_ascii_case(&e.autor)) {
        return false;
    }
    p.labels.iter().all(|l| e.rotulos.iter().any(|r| r.eq_ignore_ascii_case(l)))
}

pub fn envolve(e: &Entrada, eu: &str, modo: Envolvimento) -> bool {
    let reviewing = e.revisores.iter().any(|r| r.eq_ignore_ascii_case(eu));
    let authored = e.autor.eq_ignore_ascii_case(eu);
    match modo {
        Envolvimento::All => true,
        Envolvimento::Reviewing => reviewing,
        Envolvimento::Authored => authored,
    }
}

/// Prontidão para mesclar: 0 = pronto (aprovado, checagens passando), maior = mais bloqueado.
fn bloqueio(e: &Entrada) -> u8 {
    let mut n = 0;
    if e.rascunho {
        n += 4;
    }
    n += match e.checagens {
        Checagens::Failing => 3,
        Checagens::Pending => 1,
        _ => 0,
    };
    n += match e.revisao {
        Revisao::ChangesRequested => 3,
        Revisao::Required => 2,
        _ => 0,
    };
    n
}

pub fn ordenar(lista: &mut [Entrada], ordem: Ordem, eu: &str) {
    match ordem {
        Ordem::Ready => lista.sort_by(|a, b| bloqueio(a).cmp(&bloqueio(b)).then_with(|| b.atualizado.cmp(&a.atualizado))),
        Ordem::Blocked => lista.sort_by(|a, b| {
            let pedido = |e: &Entrada| !e.revisores.iter().any(|r| r.eq_ignore_ascii_case(eu));
            pedido(a).cmp(&pedido(b)).then_with(|| b.atualizado.cmp(&a.atualizado))
        }),
        Ordem::Updated => lista.sort_by(|a, b| b.atualizado.cmp(&a.atualizado)),
        Ordem::Newest => lista.sort_by(|a, b| b.criado.cmp(&a.criado)),
        Ordem::Oldest => lista.sort_by(|a, b| a.criado.cmp(&b.criado)),
        Ordem::Largest => lista.sort_by(|a, b| b.tamanho().cmp(&a.tamanho())),
        Ordem::Smallest => lista.sort_by(|a, b| a.tamanho().cmp(&b.tamanho())),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChaveGrupo {
    PedemMinhaRevisao,
    Meus,
    Outros,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grupo {
    pub chave: ChaveGrupo,
    pub rotulo: &'static str,
    pub itens: Vec<Entrada>,
}

/// Lista visível: envolvimento + filtros + texto, ordenada e (no modo "todos") em grupos como no T3.
pub fn grupos(todas: &[Entrada], p: &Preferencias, eu: &str) -> Vec<Grupo> {
    let mut itens: Vec<Entrada> = todas
        .iter()
        .filter(|e| envolve(e, eu, p.involvement) && confere_filtros(e, p) && p.q.as_deref().is_none_or(|q| confere_consulta(e, q)))
        .cloned()
        .collect();
    ordenar(&mut itens, p.sort, eu);
    if p.involvement != Envolvimento::All {
        return vec![Grupo { chave: ChaveGrupo::Outros, rotulo: "", itens }];
    }
    let (mut pedem, mut meus, mut outros) = (Vec::new(), Vec::new(), Vec::new());
    for e in itens {
        if e.revisores.iter().any(|r| r.eq_ignore_ascii_case(eu)) {
            pedem.push(e);
        } else if e.autor.eq_ignore_ascii_case(eu) {
            meus.push(e);
        } else {
            outros.push(e);
        }
    }
    [(ChaveGrupo::PedemMinhaRevisao, "Pedem minha revisão", pedem), (ChaveGrupo::Meus, "Meus", meus), (ChaveGrupo::Outros, "Outros", outros)]
        .into_iter()
        .filter(|(_, _, v)| !v.is_empty())
        .map(|(chave, rotulo, itens)| Grupo { chave, rotulo, itens })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisaoSalva {
    pub id: String,
    pub nome: String,
    pub preferences: Preferencias,
}

pub fn visao_confere(v: &VisaoSalva, p: &Preferencias) -> bool {
    let chave = |p: &Preferencias| {
        let mut n = normalizar(p);
        n.labels.sort();
        serde_json::to_string(&n).unwrap_or_default()
    };
    chave(&v.preferences) == chave(p)
}

/// Nome sugerido ao salvar a visão atual (`suggestedName` do T3).
pub fn nome_sugerido(p: &Preferencias) -> &'static str {
    if p.involvement == Envolvimento::Reviewing { "PRs que pedem minha revisão" } else { "" }
}

/// Salva a visão atual; o mesmo nome (sem diferenciar caixa) substitui a anterior. Nome vazio não salva.
pub fn salvar_visao(lista: &mut Vec<VisaoSalva>, nome: &str, p: &Preferencias) -> Option<String> {
    let nome = nome.trim();
    if nome.is_empty() {
        return None;
    }
    let prefs = normalizar(p);
    if let Some(v) = lista.iter_mut().find(|v| v.nome.eq_ignore_ascii_case(nome)) {
        v.preferences = prefs;
        return Some(v.id.clone());
    }
    let id = format!("visao-{}", lista.len() + 1);
    lista.push(VisaoSalva { id: id.clone(), nome: nome.to_owned(), preferences: prefs });
    Some(id)
}

pub fn remover_visao(lista: &mut Vec<VisaoSalva>, id: &str) -> bool {
    let antes = lista.len();
    lista.retain(|v| v.id != id);
    lista.len() != antes
}

/// Rótulos das opções (pullRequestListOptions.ts), em pt-BR.
pub const ENVOLVIMENTOS: [(Envolvimento, &str); 3] = [(Envolvimento::All, "Todos"), (Envolvimento::Reviewing, "Em revisão"), (Envolvimento::Authored, "Meus")];
pub const ESTADOS: [(EstadoLista, &str); 4] = [(EstadoLista::All, "Todos"), (EstadoLista::Open, "Abertos"), (EstadoLista::Closed, "Fechados"), (EstadoLista::Merged, "Mesclados")];
pub const ORDENS: [(Ordem, &str); 7] = [
    (Ordem::Ready, "Pronto para mesclar"),
    (Ordem::Blocked, "Esperando por mim"),
    (Ordem::Updated, "Atualizados há pouco"),
    (Ordem::Newest, "Mais novos"),
    (Ordem::Oldest, "Mais antigos"),
    (Ordem::Largest, "Maiores"),
    (Ordem::Smallest, "Menores"),
];

pub const CAMPOS_GH: &str = "number,title,state,headRefName,baseRefName,url,author,isDraft,labels,reviewDecision,statusCheckRollup,updatedAt,createdAt,additions,deletions,reviewRequests";

/// Lê `gh pr list --json <CAMPOS_GH>`.
pub fn ler_lista_gh(raw: &str) -> Result<Vec<Entrada>, String> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|e| format!("Resposta do gh ilegível: {e}"))?;
    let lista = v.as_array().ok_or("Resposta do gh sem lista de PRs.")?;
    let s = |x: &serde_json::Value, k: &str| x.get(k).and_then(|y| y.as_str()).unwrap_or("").to_owned();
    Ok(lista
        .iter()
        .filter_map(|x| {
            let numero = x.get("number")?.as_u64()?;
            let estado = match s(x, "state").as_str() {
                "MERGED" => EstadoLista::Merged,
                "CLOSED" => EstadoLista::Closed,
                _ => EstadoLista::Open,
            };
            let revisao = match s(x, "reviewDecision").as_str() {
                "APPROVED" => Revisao::Approved,
                "CHANGES_REQUESTED" => Revisao::ChangesRequested,
                "REVIEW_REQUIRED" => Revisao::Required,
                _ => Revisao::None,
            };
            let rollup: Vec<&serde_json::Value> = x.get("statusCheckRollup").and_then(|r| r.as_array()).map(|a| a.iter().collect()).unwrap_or_default();
            let conclusao = |c: &serde_json::Value| c.get("conclusion").or_else(|| c.get("state")).and_then(|y| y.as_str()).unwrap_or("").to_uppercase();
            let checagens = if rollup.is_empty() {
                Checagens::None
            } else if rollup.iter().any(|c| matches!(conclusao(c).as_str(), "FAILURE" | "ERROR" | "TIMED_OUT" | "CANCELLED")) {
                Checagens::Failing
            } else if rollup.iter().any(|c| matches!(conclusao(c).as_str(), "" | "PENDING" | "IN_PROGRESS" | "QUEUED")) {
                Checagens::Pending
            } else {
                Checagens::Passing
            };
            let nomes = |k: &str, campo: &str| -> Vec<String> {
                x.get(k).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|i| i.get(campo).and_then(|n| n.as_str()).map(str::to_owned)).collect()).unwrap_or_default()
            };
            Some(Entrada {
                numero,
                titulo: s(x, "title"),
                estado,
                rascunho: x.get("isDraft").and_then(|d| d.as_bool()).unwrap_or(false),
                autor: x.get("author").map(|a| s(a, "login")).unwrap_or_default(),
                rotulos: nomes("labels", "name"),
                revisao,
                checagens,
                atualizado: s(x, "updatedAt"),
                criado: s(x, "createdAt"),
                adicoes: x.get("additions").and_then(|n| n.as_u64()).unwrap_or(0),
                remocoes: x.get("deletions").and_then(|n| n.as_u64()).unwrap_or(0),
                revisores: nomes("reviewRequests", "login"),
                ramo: s(x, "headRefName"),
                base: s(x, "baseRefName"),
                url: s(x, "url"),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(n: u64, autor: &str, estado: EstadoLista) -> Entrada {
        Entrada { numero: n, titulo: format!("Titulo {n}"), estado, rascunho: false, autor: autor.into(), rotulos: vec![], revisao: Revisao::None, checagens: Checagens::None, atualizado: format!("2026-11-{n:02}"), criado: format!("2026-10-{n:02}"), adicoes: n, remocoes: 0, revisores: vec![], base: "main".into(), ramo: format!("b{n}"), url: String::new() }
    }

    #[test]
    fn grupos_separam_pedem_revisao_meus_e_outros() {
        let mut a = e(1, "ana", EstadoLista::Open);
        a.revisores = vec!["eu".into()];
        let b = e(2, "eu", EstadoLista::Open);
        let c = e(3, "zé", EstadoLista::Open);
        let g = grupos(&[a, b, c], &Preferencias::default(), "eu");
        assert_eq!(g.iter().map(|x| x.chave).collect::<Vec<_>>(), [ChaveGrupo::PedemMinhaRevisao, ChaveGrupo::Meus, ChaveGrupo::Outros]);
        assert_eq!(g[0].itens[0].numero, 1);
    }

    #[test]
    fn estado_padrao_e_aberto_e_filtros_combinam() {
        let mut aberto = e(1, "a", EstadoLista::Open);
        aberto.rotulos = vec!["bug".into(), "ui".into()];
        aberto.rascunho = true;
        let fechado = e(2, "a", EstadoLista::Closed);
        let todas = [aberto, fechado];
        assert_eq!(grupos(&todas, &Preferencias::default(), "eu")[0].itens.len(), 1);
        let p = Preferencias { state: EstadoLista::All, labels: vec!["BUG".into()], draft: Some(Rascunho::Only), ..Default::default() };
        assert_eq!(grupos(&todas, &p, "eu")[0].itens[0].numero, 1);
        let p = Preferencias { state: EstadoLista::All, draft: Some(Rascunho::Hide), ..Default::default() };
        assert_eq!(grupos(&todas, &p, "eu")[0].itens[0].numero, 2);
    }

    #[test]
    fn modo_revisando_nao_agrupa_e_texto_acha_numero() {
        let mut a = e(7, "ana", EstadoLista::Open);
        a.revisores = vec!["Eu".into()];
        let b = e(8, "ana", EstadoLista::Open);
        let p = Preferencias { involvement: Envolvimento::Reviewing, ..Default::default() };
        let g = grupos(&[a.clone(), b.clone()], &p, "eu");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].itens.len(), 1);
        let p = Preferencias { q: Some("#8".into()), ..Default::default() };
        assert_eq!(grupos(&[a, b], &p, "eu")[0].itens[0].numero, 8);
    }

    #[test]
    fn ordenacoes_do_t3() {
        let mut v = vec![e(1, "a", EstadoLista::Open), e(3, "a", EstadoLista::Open), e(2, "a", EstadoLista::Open)];
        ordenar(&mut v, Ordem::Largest, "eu");
        assert_eq!(v.iter().map(|x| x.numero).collect::<Vec<_>>(), [3, 2, 1]);
        ordenar(&mut v, Ordem::Oldest, "eu");
        assert_eq!(v[0].numero, 1);
        ordenar(&mut v, Ordem::Updated, "eu");
        assert_eq!(v[0].numero, 3);
        v[0].checagens = Checagens::Failing;
        ordenar(&mut v, Ordem::Ready, "eu");
        assert_eq!(v.last().unwrap().numero, 3, "bloqueado por checagem vai para o fim");
    }

    #[test]
    fn preferencias_normalizam_e_lixo_volta_ao_padrao() {
        assert_eq!(ler_preferencias(Some("{lixo")), Preferencias::default());
        assert_eq!(ler_preferencias(None).state, EstadoLista::Open);
        let p = Preferencias { q: Some(String::new()), labels: (0..15).map(|i| i.to_string()).collect(), ..Default::default() };
        let n = normalizar(&p);
        assert_eq!(n.q, None);
        assert_eq!(n.labels.len(), 10);
        let ida_volta = ler_preferencias(Some(&gravar_preferencias(&Preferencias { sort: Ordem::Newest, author: Some("ana".into()), ..Default::default() })));
        assert_eq!(ida_volta.sort, Ordem::Newest);
        assert_eq!(ida_volta.author.as_deref(), Some("ana"));
    }

    #[test]
    fn visoes_salvas_substituem_mesmo_nome_e_conferem_sem_ordem_de_rotulos() {
        let mut lista = Vec::new();
        let p1 = Preferencias { labels: vec!["a".into(), "b".into()], ..Default::default() };
        let id = salvar_visao(&mut lista, " Minhas ", &p1).unwrap();
        let p2 = Preferencias { sort: Ordem::Oldest, ..Default::default() };
        assert_eq!(salvar_visao(&mut lista, "minhas", &p2), Some(id.clone()));
        assert_eq!(lista.len(), 1);
        assert!(salvar_visao(&mut lista, "  ", &p2).is_none());
        assert!(visao_confere(&lista[0], &p2));
        let a = VisaoSalva { id: "x".into(), nome: "n".into(), preferences: p1 };
        let inv = Preferencias { labels: vec!["b".into(), "a".into()], ..Default::default() };
        assert!(visao_confere(&a, &inv));
        assert!(remover_visao(&mut lista, &id) && lista.is_empty());
        assert_eq!(nome_sugerido(&Preferencias { involvement: Envolvimento::Reviewing, ..Default::default() }), "PRs que pedem minha revisão");
    }

    #[test]
    fn le_json_do_gh_com_checagens_e_revisao() {
        let raw = r#"[{"number":5,"title":"Algo","state":"OPEN","isDraft":true,"author":{"login":"ana"},"labels":[{"name":"bug"}],
          "reviewDecision":"CHANGES_REQUESTED","statusCheckRollup":[{"conclusion":"SUCCESS"},{"conclusion":"FAILURE"}],
          "reviewRequests":[{"login":"bia"}],"additions":10,"deletions":2,"headRefName":"f","url":"u","updatedAt":"x","createdAt":"y"}]"#;
        let l = ler_lista_gh(raw).unwrap();
        assert_eq!(l.len(), 1);
        assert!(l[0].rascunho);
        assert_eq!(l[0].revisao, Revisao::ChangesRequested);
        assert_eq!(l[0].checagens, Checagens::Failing);
        assert_eq!(l[0].revisores, ["bia"]);
        assert_eq!(l[0].tamanho(), 12);
        assert!(ler_lista_gh("{}").is_err());
    }
}
