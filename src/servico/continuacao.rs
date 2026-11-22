//! Depois de um reinício, o turno cortado só continua se a conversa ainda pode receber trabalho.
//! Origem: `apps/server/src/orchestration-v2/RestartContinuation.ts`.

pub const PROMPT: &str = "Continue de onde parou. O último turno foi cortado, então um comando ou outra ação \
que ele começou pode ter terminado ou ainda estar rodando. Antes de repetir algo que muda o estado, confirme \
que não surtiu efeito e que não continua rodando; se não der para saber, diga isso em vez de repetir.";

pub const CORRENTE_MAXIMA: u32 = 3;
pub const JANELA_DE_LOOP_MS: i64 = 5 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoTurno {
    Correndo,
    Concluido,
    Falhou,
    Interrompido,
    Outro,
}

#[derive(Clone, Debug)]
pub struct PedidoPendente {
    pub tipo: &'static str,
    pub status: &'static str,
    pub resposta: &'static str,
    pub mesmo_turno: bool,
}

#[derive(Clone, Debug)]
pub struct Segredo {
    pub mesmo_run: bool,
    pub status: &'static str,
    pub terminou_junto: bool,
}

pub struct Bloqueio {
    pub arquivada: bool,
    pub apagada: bool,
    pub resolvida: bool,
    pub adiada: bool,
    pub turno: Option<EstadoTurno>,
    pub pedidos: Vec<PedidoPendente>,
    pub segredos: Vec<Segredo>,
    pub resolvida_pelo_provedor: bool,
}

pub fn continuacao_bloqueada(b: &Bloqueio) -> bool {
    if b.arquivada || b.apagada || b.resolvida || b.adiada {
        return true;
    }
    if !b.resolvida_pelo_provedor
        && matches!(b.turno, Some(EstadoTurno::Concluido | EstadoTurno::Falhou | EstadoTurno::Interrompido))
    {
        return true;
    }
    if b.pedidos.iter().any(|p| {
        p.tipo != "dynamic_tool_call"
            && p.tipo != "auth_refresh"
            && p.resposta != "message"
            && (p.status == "pending" || ((p.status == "expired" || p.status == "cancelled") && p.resposta == "not_resumable" && p.mesmo_turno && b.turno.is_some()))
    }) {
        return true;
    }
    b.segredos.iter().any(|s| s.mesmo_run && (s.status == "pending" || (s.status == "cancelled" && s.terminou_junto)))
}

pub fn corrente_estourou(continuacoes_na_janela: u32) -> bool {
    continuacoes_na_janela >= CORRENTE_MAXIMA
}
