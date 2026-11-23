//! Progresso da leitura de uso e itens de preparo:
//! - `packages/client-runtime/src/state/usageProgress.ts` (fases por ambiente e o rótulo "Atualizando…");
//! - `packages/client-runtime/src/state/turnItemPresentation.ts` (item de preparo do workspace e rodadas
//!   que podem tentar de novo).

use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FaseUso {
    Inactive,
    Loading,
    Stale,
    Ready,
    Partway(Vec<String>),
}

#[derive(Debug, Clone)]
pub struct FonteUso {
    pub provedor: String,
    pub atualizando: bool,
}

#[derive(Debug, Clone)]
pub struct AmbienteUso {
    pub rotulo: String,
    pub conectado: bool,
    pub pendente: bool,
    pub erro: Option<String>,
    /// `None` enquanto o resumo não chegou.
    pub fontes: Option<Vec<FonteUso>>,
}

pub fn usage_environment_progress(a: &AmbienteUso, atualizando: bool) -> FaseUso {
    if !a.conectado || a.erro.is_some() {
        return FaseUso::Inactive;
    }
    let Some(fontes) = &a.fontes else { return FaseUso::Loading };
    if atualizando {
        return FaseUso::Stale;
    }
    if !a.pendente {
        return FaseUso::Ready;
    }
    let mut provs: Vec<String> = Vec::new();
    for f in fontes.iter().filter(|f| f.atualizando) {
        if !provs.contains(&f.provedor) {
            provs.push(f.provedor.clone());
        }
    }
    if provs.is_empty() { FaseUso::Stale } else { FaseUso::Partway(provs) }
}

pub fn updating_providers_label(provs: &[String], rotulo: impl Fn(&str) -> String) -> String {
    if provs.len() == 1 {
        format!("Atualizando {}…", rotulo(&provs[0]))
    } else {
        format!("Atualizando {} provedores…", provs.len())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressoUso {
    pub esmaecido: bool,
    pub rotulo: Option<String>,
}

pub fn usage_progress(ambientes: &[AmbienteUso], atualizando: bool, rotulo: impl Fn(&str) -> String) -> ProgressoUso {
    let fases: Vec<(String, FaseUso)> = ambientes.iter().map(|a| (a.rotulo.clone(), usage_environment_progress(a, atualizando))).collect();
    let esperando: Vec<&String> = fases.iter().filter(|(_, f)| matches!(f, FaseUso::Loading | FaseUso::Stale)).map(|(r, _)| r).collect();
    let mut provs: Vec<String> = Vec::new();
    for (_, f) in &fases {
        if let FaseUso::Partway(p) = f {
            for x in p {
                if !provs.contains(x) {
                    provs.push(x.clone());
                }
            }
        }
    }
    let respondeu = fases.iter().any(|(_, f)| matches!(f, FaseUso::Partway(_) | FaseUso::Ready));
    let rotulo_txt = if esperando.is_empty() {
        (!provs.is_empty()).then(|| updating_providers_label(&provs, &rotulo))
    } else if ambientes.len() == 1 {
        Some("Atualizando…".to_string())
    } else if esperando.len() == 1 {
        Some(format!("Atualizando {}…", esperando[0]))
    } else {
        Some(format!("Atualizando {} ambientes…", esperando.len()))
    };
    ProgressoUso { esmaecido: !respondeu && fases.iter().any(|(_, f)| *f == FaseUso::Stale), rotulo: rotulo_txt }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarregamentoUso {
    pub parcial: bool,
    pub todos: bool,
    pub provedores: BTreeSet<String>,
}

pub fn usage_loading_state(ambientes: &[AmbienteUso], atualizando: bool) -> CarregamentoUso {
    let mut provedores = BTreeSet::new();
    let mut todos = false;
    for a in ambientes {
        match usage_environment_progress(a, atualizando) {
            FaseUso::Loading | FaseUso::Stale => todos = true,
            FaseUso::Partway(p) => provedores.extend(p),
            _ => {}
        }
    }
    CarregamentoUso { parcial: todos || !provedores.is_empty(), todos, provedores }
}

pub const WORKSPACE_PREPARATION_FAILURE_CODE: &str = "workspace_preparation_failed";
const WORKSPACE_PREPARATION_INPUT: &str = "Preparing workspace";

/// Item da linha do tempo, só com o que a decisão usa.
#[derive(Debug, Clone)]
pub enum ItemTurno {
    Comando { entrada: String },
    Erro { status: String, codigo: String, rodada: Option<String> },
    Outro,
}

pub fn turn_item_is_workspace_preparation(item: &ItemTurno) -> bool {
    match item {
        ItemTurno::Comando { entrada } => entrada == WORKSPACE_PREPARATION_INPUT,
        ItemTurno::Erro { status, codigo, .. } => status == "cancelled" && codigo == WORKSPACE_PREPARATION_FAILURE_CODE,
        ItemTurno::Outro => false,
    }
}

pub struct RodadaPreparo<'a> {
    pub id: &'a str,
    pub status: &'a str,
    pub com_preparo: bool,
}

/// Rodadas falhas no preparo do workspace que ganham "Tentar de novo".
pub fn workspace_preparation_retry_run_ids(rodadas: &[RodadaPreparo], itens: &[ItemTurno]) -> BTreeSet<String> {
    let falhas: BTreeSet<&str> = rodadas.iter().filter(|r| r.status == "failed" && r.com_preparo).map(|r| r.id).collect();
    let mut saida = BTreeSet::new();
    if falhas.is_empty() {
        return saida;
    }
    for i in itens {
        if let ItemTurno::Erro { status, codigo, rodada: Some(r) } = i {
            if status == "failed" && codigo == WORKSPACE_PREPARATION_FAILURE_CODE && falhas.contains(r.as_str()) {
                saida.insert(r.clone());
            }
        }
    }
    saida
}
