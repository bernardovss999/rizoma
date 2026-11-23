//! Lógica de pull request do cliente do T3:
//! - `packages/client-runtime/src/pullRequestDiffFold.ts` (dobra por arquivo, dobrar tudo, testes em grupo próprio);
//! - `packages/client-runtime/src/pullRequestProjectFilter.ts` (um projeto por repositório, títulos desambiguados);
//! - `packages/client-runtime/src/pullRequestReviewers.ts` (candidatos a revisor carregados + busca no host).

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DobraGeral {
    Expanded,
    Folded,
}

pub type EscolhasDobra = HashMap<String, bool>;

pub fn is_file_diff_collapsed(chave: &str, geral: Option<DobraGeral>, escolhas: &EscolhasDobra, visto: bool) -> bool {
    escolhas.get(chave).copied().unwrap_or(match geral {
        None => visto,
        Some(g) => g == DobraGeral::Folded,
    })
}

/// Grava a escolha do leitor (absoluta: um "Visto" que chega depois não a desfaz); `None` apaga.
pub fn with_file_diff_fold(escolhas: &EscolhasDobra, chave: &str, dobrado: Option<bool>) -> EscolhasDobra {
    let mut n = escolhas.clone();
    match dobrado {
        None => {
            n.remove(chave);
        }
        Some(d) => {
            n.insert(chave.to_string(), d);
        }
    }
    n
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GrupoDobra {
    pub geral: Option<DobraGeral>,
    pub escolhas: EscolhasDobra,
}

/// Arquivos de teste têm grupo próprio: dobrar tudo com eles ocultos os deixa como estavam.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DobrasPr {
    pub fonte: GrupoDobra,
    pub teste: GrupoDobra,
}

pub fn with_pull_request_diff_fold(d: &DobrasPr, teste: bool, atualiza: impl FnOnce(&EscolhasDobra) -> EscolhasDobra) -> DobrasPr {
    let mut n = d.clone();
    let g = if teste { &mut n.teste } else { &mut n.fonte };
    g.escolhas = atualiza(&g.escolhas);
    n
}

/// Expande ou dobra tudo, inclusive nas próximas páginas. Com testes ocultos, só os testes ainda
/// mostrados seguem; o resto mantém escolhas e padrão.
pub fn fold_all_pull_request_diffs(d: &DobrasPr, geral: DobraGeral, testes_mostrados_com_ocultos: Option<&[&str]>) -> DobrasPr {
    let todos = GrupoDobra { geral: Some(geral), escolhas: HashMap::new() };
    match testes_mostrados_com_ocultos {
        None => DobrasPr { fonte: todos.clone(), teste: todos },
        Some(mostrados) => {
            let escolhas = mostrados.iter().fold(d.teste.escolhas.clone(), |e, k| with_file_diff_fold(&e, k, Some(geral == DobraGeral::Folded)));
            DobrasPr { fonte: todos, teste: GrupoDobra { geral: d.teste.geral, escolhas } }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjetoFiltro {
    pub id: String,
    pub ambiente: String,
    pub repositorio: Option<String>,
    pub titulo: String,
    pub raiz: String,
}

fn distingue(projetos: Vec<ProjetoFiltro>, sufixo: impl Fn(&ProjetoFiltro) -> String) -> Vec<ProjetoFiltro> {
    let mut contagem: HashMap<String, usize> = HashMap::new();
    for p in &projetos {
        *contagem.entry(p.titulo.clone()).or_default() += 1;
    }
    projetos
        .into_iter()
        .map(|p| if contagem[&p.titulo] > 1 { ProjetoFiltro { titulo: format!("{} · {}", p.titulo, sufixo(&p)), ..p } } else { p })
        .collect()
}

/// Projetos do filtro de PRs: um por repositório (o selecionado vence), títulos repetidos ganham
/// o ambiente, depois a pasta, depois o id; ordem alfabética.
pub fn pull_request_filter_projects(projetos: &[ProjetoFiltro], rotulos: &HashMap<String, String>, selecionado: Option<(&str, &str)>) -> Vec<ProjetoFiltro> {
    let mut ordem: Vec<String> = Vec::new();
    let mut por_repo: HashMap<String, ProjetoFiltro> = HashMap::new();
    for p in projetos {
        let chave = match p.repositorio.as_ref().map(|r| r.to_lowercase()) {
            Some(r) => format!("{}|repo|{}", p.ambiente, r),
            None => format!("{}|projeto|{}", p.ambiente, p.id),
        };
        let eh_sel = selecionado.is_some_and(|(id, amb)| id == p.id && amb == p.ambiente);
        if !por_repo.contains_key(&chave) {
            ordem.push(chave.clone());
            por_repo.insert(chave, p.clone());
        } else if eh_sel {
            por_repo.insert(chave, p.clone());
        }
    }
    let lista: Vec<ProjetoFiltro> = ordem.into_iter().map(|k| por_repo.remove(&k).unwrap()).collect();
    let lista = distingue(lista, |p| rotulos.get(&p.ambiente).cloned().unwrap_or_else(|| p.ambiente.clone()));
    let lista = distingue(lista, |p| p.raiz.clone());
    let lista = distingue(lista, |p| p.ambiente.clone());
    let mut lista = distingue(lista, |p| p.id.clone());
    lista.sort_by(|a, b| a.titulo.to_lowercase().cmp(&b.titulo.to_lowercase()).then(a.titulo.cmp(&b.titulo)));
    lista
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidatoRevisor {
    pub tipo: String,
    pub id: String,
    pub login: String,
    pub nome: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListaRevisores {
    pub candidatos: Vec<CandidatoRevisor>,
    pub truncada: bool,
}

pub fn merge_reviewer_candidates(carregados: &[CandidatoRevisor], buscados: &[CandidatoRevisor], busca: &str) -> Vec<CandidatoRevisor> {
    let agulha = busca.trim().to_lowercase();
    let chave = |c: &CandidatoRevisor| format!("{}:{}", c.tipo, c.id);
    let conhecidos: Vec<String> = carregados.iter().map(chave).collect();
    let do_host: Vec<String> = buscados.iter().map(chave).collect();
    carregados
        .iter()
        .filter(|c| {
            do_host.contains(&chave(c))
                || agulha.is_empty()
                || c.login.to_lowercase().contains(&agulha)
                || c.nome.as_deref().unwrap_or("").to_lowercase().contains(&agulha)
        })
        .chain(buscados.iter().filter(|c| !conhecidos.contains(&chave(c))))
        .cloned()
        .collect()
}

pub struct BuscaRevisor<'a> {
    pub carregados: Option<&'a ListaRevisores>,
    pub pesquisavel: bool,
    pub busca: &'a str,
    pub busca_adiada: &'a str,
}

/// O que pedir ao host, ou `None` quando a página carregada já responde.
pub fn host_reviewer_query(e: &BuscaRevisor) -> Option<String> {
    let adiada = e.busca_adiada.trim();
    (e.pesquisavel && e.carregados.is_some_and(|l| l.truncada) && !adiada.is_empty()).then(|| adiada.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorteRevisores {
    Unsearchable,
    Searchable,
    SearchFailed,
    SearchTruncated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VistaRevisores {
    pub candidatos: Vec<CandidatoRevisor>,
    pub busca_pendente: bool,
    pub erro_busca: Option<String>,
    pub corte: Option<CorteRevisores>,
}

pub fn reviewer_candidate_view(e: &BuscaRevisor, dados: Option<&ListaRevisores>, pendente: bool, erro: Option<&str>) -> VistaRevisores {
    let busca = e.busca.trim();
    let consulta = host_reviewer_query(e);
    let buscou = consulta.as_deref() == Some(busca);
    let vazio = Vec::new();
    let candidatos = merge_reviewer_candidates(
        e.carregados.map(|l| &l.candidatos).unwrap_or(&vazio),
        if buscou { dados.map(|d| d.candidatos.as_slice()).unwrap_or(&[]) } else { &[] },
        busca,
    );
    let truncada = e.carregados.is_some_and(|l| l.truncada);
    let buscando = e.pesquisavel && truncada && !busca.is_empty();
    let erro_busca = if buscou { erro.map(str::to_string) } else { None };
    let corte = if !truncada {
        None
    } else if !e.pesquisavel {
        Some(CorteRevisores::Unsearchable)
    } else if busca.is_empty() {
        Some(CorteRevisores::Searchable)
    } else if !buscou {
        None
    } else if erro_busca.is_some() {
        Some(CorteRevisores::SearchFailed)
    } else if dados.is_some_and(|d| d.truncada) {
        Some(CorteRevisores::SearchTruncated)
    } else {
        None
    };
    VistaRevisores { busca_pendente: candidatos.is_empty() && buscando && (!buscou || pendente), candidatos, erro_busca, corte }
}
