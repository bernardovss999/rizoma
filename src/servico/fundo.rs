//! Quem pode trabalhar em segundo plano. Origem: `apps/server/src/background/BackgroundPolicy.ts`.
//! O aluguel do cliente dura no máximo dois minutos; cada conexão guarda dezesseis escopos.

pub const ALUGUEL_PADRAO_MS: i64 = 45_000;
pub const ALUGUEL_MAXIMO_MS: i64 = 120_000;
pub const MAX_ALUGUEIS_POR_CONEXAO: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Escopo {
    Configuracao,
    Diagnostico,
    EstadoProvedor { instancia: String },
    EstadoVcs { pasta: String },
    RefsGit { pasta: String },
    Conversa { id: String },
}

impl Escopo {
    pub fn chave(&self) -> String {
        match self {
            Self::Configuracao => "server-config".into(),
            Self::Diagnostico => "diagnostics".into(),
            Self::EstadoProvedor { instancia } if instancia.is_empty() => "provider-status".into(),
            Self::EstadoProvedor { instancia } => format!("provider-status:{instancia}"),
            Self::EstadoVcs { pasta } => format!("vcs-status:{pasta}"),
            Self::RefsGit { pasta } => format!("git-refs:{pasta}"),
            Self::Conversa { id } => format!("thread:{id}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Termico {
    Nominal,
    Fair,
    Serious,
    Critical,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Energia {
    pub obsoleto: bool,
    pub suspenso: bool,
    pub bloqueado: bool,
    pub bateria: bool,
    pub economia: bool,
    pub termico: Termico,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perfil {
    Equilibrado,
    Desempenho,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ajustes {
    pub perfil: Perfil,
    pub pausar_bloqueado: bool,
    pub pausar_economia_do_host: bool,
    pub pausar_na_bateria: bool,
    pub pausar_economia_do_cliente: bool,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self { perfil: Perfil::Equilibrado, pausar_bloqueado: true, pausar_economia_do_host: true, pausar_na_bateria: false, pausar_economia_do_cliente: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aluguel {
    pub sessao: String,
    pub conexao: String,
    pub cliente: String,
    pub visivel: bool,
    pub focado: bool,
    pub interagiu: bool,
    pub economia: bool,
    pub atualizado_em_ms: i64,
    pub expira_em_ms: i64,
    pub escopos: Vec<Escopo>,
}

pub fn duracao_do_aluguel(pedido_ms: i64) -> i64 {
    pedido_ms.clamp(1, ALUGUEL_MAXIMO_MS)
}

pub fn host_apertado(energia: &Energia, ajustes: &Ajustes) -> bool {
    if energia.obsoleto {
        return false;
    }
    if energia.suspenso || (ajustes.pausar_bloqueado && energia.bloqueado) || matches!(energia.termico, Termico::Serious | Termico::Critical) {
        return true;
    }
    if ajustes.pausar_economia_do_host && energia.economia {
        return true;
    }
    ajustes.pausar_na_bateria && energia.bateria
}

fn primeiro_plano(aluguel: &Aluguel, agora_ms: i64) -> bool {
    aluguel.expira_em_ms > agora_ms && aluguel.visivel && (aluguel.focado || aluguel.interagiu)
}

fn cliente_apertado(aluguel: &Aluguel, ajustes: &Ajustes) -> bool {
    ajustes.pausar_economia_do_cliente && aluguel.economia
}

pub fn pode_escopo(aluguel: &Aluguel, escopo: &Escopo, agora_ms: i64, ajustes: &Ajustes) -> bool {
    let ativo = aluguel.expira_em_ms > agora_ms && aluguel.escopos.iter().any(|e| e.chave() == escopo.chave());
    if !ativo || cliente_apertado(aluguel, ajustes) {
        return false;
    }
    ajustes.perfil == Perfil::Desempenho || primeiro_plano(aluguel, agora_ms)
}

pub fn trabalho_oportuno(alugueis: &[Aluguel], energia: &Energia, agora_ms: i64, ajustes: &Ajustes) -> bool {
    alugueis.iter().any(|a| primeiro_plano(a, agora_ms) && !cliente_apertado(a, ajustes)) && !host_apertado(energia, ajustes)
}

/// Inclui o aluguel, apaga os vencidos e, acima de dezesseis na mesma conexão, tira o mais antigo.
pub fn incluir_aluguel(lista: &mut Vec<Aluguel>, novo: Aluguel, agora_ms: i64) {
    lista.retain(|a| a.expira_em_ms > agora_ms);
    let chave = |a: &Aluguel| (a.sessao.clone(), a.conexao.clone(), a.cliente.clone());
    if let Some(pos) = lista.iter().position(|a| chave(a) == chave(&novo)) {
        lista[pos] = novo;
        return;
    }
    let mesmos: Vec<usize> = lista.iter().enumerate().filter(|(_, a)| a.sessao == novo.sessao && a.conexao == novo.conexao).map(|(i, _)| i).collect();
    if mesmos.len() >= MAX_ALUGUEIS_POR_CONEXAO {
        let velho = mesmos.into_iter().min_by_key(|i| lista[*i].atualizado_em_ms);
        if let Some(i) = velho {
            lista.remove(i);
        }
    }
    lista.push(novo);
}
