//! Limite de memória e estado do escopo de processo dos agentes.
//! Origem: `apps/server/src/process/agentScope.ts`. No Windows não há systemd; os números servem
//! para a mesma decisão (quanto sobra para o app) e a classificação do estado.

const GIB: u64 = 1024 * 1024 * 1024;

pub struct LimitesMemoria {
    /// `None` quando não há swap: o teto alto fica sem efeito, para não travar todo agente.
    pub alto: Option<u64>,
    pub maximo: u64,
}

pub fn limites_de_memoria(total_bytes: u64, tem_swap: bool) -> LimitesMemoria {
    LimitesMemoria {
        alto: tem_swap.then(|| (total_bytes.saturating_sub(6 * GIB)).max(total_bytes / 2)),
        maximo: (total_bytes.saturating_sub(4 * GIB)).max(total_bytes * 3 / 4),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstadoEscopo {
    pub carregado: bool,
    pub ativo: &'static str,
    pub resultado: &'static str,
    pub mortes_oom: u32,
    pub populado: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClasseEscopo {
    MortoPorMemoria,
    Sumiu,
    Parando,
    Rodando,
}

pub fn classificar(estado: &EstadoEscopo) -> ClasseEscopo {
    if estado.resultado == "oom-kill" {
        return ClasseEscopo::MortoPorMemoria;
    }
    if !estado.carregado || estado.ativo == "inactive" || estado.ativo == "failed" {
        return ClasseEscopo::Sumiu;
    }
    if estado.ativo == "deactivating" || estado.mortes_oom > 0 || estado.populado == Some(false) {
        return ClasseEscopo::Parando;
    }
    ClasseEscopo::Rodando
}

pub fn nome_da_fatia(pasta_de_estado: &str) -> String {
    format!("app-rizoma-agents-{}", &hash12(pasta_de_estado))
}

fn hash12(texto: &str) -> String {
    // FNV-1a 64, doze hex: estável, sem crate, só para distinguir pastas de estado.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in texto.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")[..12].to_owned()
}
