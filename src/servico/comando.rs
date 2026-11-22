//! Política de comando: fila, desvio, interrupção, bifurcação, desfazer e handoff.
//! Origem: `apps/server/src/orchestration-v2/CommandPolicy.ts`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turnos {
    pub desvia_ativo: bool,
    pub interrompe: bool,
    pub desvia_reiniciando: bool,
    pub enfileira: bool,
    pub expoe_turno_nativo: bool,
    pub status_forte: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threads {
    pub bifurca: bool,
    pub bifurca_do_turno: bool,
    pub bifurca_com_origem_ocupada: bool,
    pub desfaz: bool,
    pub ids_nativos_fortes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contexto {
    pub consome_handoff: bool,
    pub aceita_contexto_sintetico: bool,
    pub handoff_delta: bool,
    pub handoff_completo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub provedor_desfaz_conversa: bool,
    pub desfazer_devolve_retrato: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capacidades {
    pub turnos: Turnos,
    pub threads: Threads,
    pub contexto: Contexto,
    pub checkpoint: Checkpoint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recusa {
    pub capacidade: &'static str,
    pub detalhe: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desvio {
    Ativo,
    InterromperEReiniciar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bifurcacao {
    Nativa,
    ContextoPortatil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstrategiaHandoff {
    DeltaDaBifurcacao,
    Delta,
    ResumoCompleto,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntencaoEntrega {
    Automatica,
    Desviar,
    Reiniciar,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Despacho {
    ComecarJa,
    Desviar { turno: String },
    Reiniciar { turno: String },
    Enfileirar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComandoMeta {
    Definir,
    Retomar,
    Limpar,
    Pausar,
    Mostrar,
}

pub fn eh_saida_de_conta(texto: &str, anexos: usize) -> bool {
    anexos == 0 && texto.trim().eq_ignore_ascii_case("/logout")
}

pub fn eh_manutencao_nativa(texto: &str, anexos: usize) -> bool {
    anexos == 0 && matches!(texto.trim().to_ascii_lowercase().as_str(), "/compact" | "/logout")
}

pub fn meta_para_o_turno(comando: ComandoMeta, meta_ativa: bool) -> bool {
    match comando {
        ComandoMeta::Definir | ComandoMeta::Retomar => true,
        ComandoMeta::Limpar | ComandoMeta::Pausar => meta_ativa,
        ComandoMeta::Mostrar => false,
    }
}

pub fn turno_ativo(status: &str) -> bool {
    matches!(status, "preparing" | "starting" | "running" | "waiting")
}

pub fn troca_espera_o_turno(turnos: Turnos) -> bool {
    turnos.enfileira && !(turnos.interrompe && turnos.desvia_reiniciando)
}

pub fn pode_bifurcar_origem_ocupada(caps: Capacidades, tem_fronteira_nativa: bool) -> bool {
    caps.threads.bifurca_com_origem_ocupada && (tem_fronteira_nativa || !caps.turnos.expoe_turno_nativo)
}

pub fn resolver_intencao(
    pedido: Despacho,
    intencao: Option<IntencaoEntrega>,
    turno_ativo_id: Option<&str>,
    status_ativo: Option<&str>,
    turno_do_provedor_correndo: bool,
    caps: Option<Turnos>,
) -> Despacho {
    let Some(intencao) = intencao else { return pedido };
    let Some(id) = turno_ativo_id else { return Despacho::ComecarJa };
    match intencao {
        IntencaoEntrega::Desviar => Despacho::Desviar { turno: id.to_owned() },
        IntencaoEntrega::Reiniciar => Despacho::Reiniciar { turno: id.to_owned() },
        IntencaoEntrega::Automatica => {
            let cedo = matches!(status_ativo, Some("preparing" | "starting")) || !turno_do_provedor_correndo;
            if cedo {
                return Despacho::Enfileirar;
            }
            match caps {
                Some(c) if c.desvia_ativo => Despacho::Desviar { turno: id.to_owned() },
                Some(c) if c.enfileira => Despacho::Enfileirar,
                Some(c) if c.desvia_reiniciando => Despacho::Reiniciar { turno: id.to_owned() },
                _ => Despacho::Enfileirar,
            }
        }
    }
}

/// Compactação e saída de conta não aceitam desvio: o acompanhamento vai para a fila.
/// Quem não desvia nem reinicia o turno também espera o turno acabar.
pub fn intencao_da_mensagem(
    pedido: Despacho,
    intencao: Option<IntencaoEntrega>,
    turno_ativo_id: Option<&str>,
    status_ativo: Option<&str>,
    turno_do_provedor_correndo: bool,
    caps: Option<Turnos>,
    texto_do_turno: Option<&str>,
    anexos_do_turno: usize,
) -> Despacho {
    let modo = resolver_intencao(pedido, intencao, turno_ativo_id, status_ativo, turno_do_provedor_correndo, caps);
    let Despacho::Desviar { .. } = &modo else { return modo };
    if texto_do_turno.is_some_and(|texto| eh_manutencao_nativa(texto, anexos_do_turno)) {
        return Despacho::Enfileirar;
    }
    if let Some(caps) = caps
        && !caps.desvia_ativo
        && troca_espera_o_turno(caps)
        && status_ativo.is_some_and(turno_ativo)
    {
        return Despacho::Enfileirar;
    }
    modo
}

pub fn exigir_fila(caps: Capacidades) -> Result<(), Recusa> {
    if caps.turnos.enfileira {
        Ok(())
    } else {
        Err(recusa("queued_messages", "o provedor não enfileira turnos pelo aplicativo"))
    }
}

pub fn decidir_desvio(caps: Capacidades, forcar_reinicio: bool) -> Result<Desvio, Recusa> {
    if !forcar_reinicio && caps.turnos.desvia_ativo {
        return Ok(Desvio::Ativo);
    }
    if caps.turnos.interrompe && caps.turnos.desvia_reiniciando {
        return Ok(Desvio::InterromperEReiniciar);
    }
    Err(recusa(
        if forcar_reinicio || caps.turnos.interrompe { "interrupt_restart_steering" } else { "active_steering" },
        if forcar_reinicio {
            "o provedor não consegue interromper e recomeçar"
        } else {
            "o provedor não desvia o turno ativo"
        },
    ))
}

pub fn exigir_interrupcao(caps: Capacidades) -> Result<(), Recusa> {
    if caps.turnos.interrompe { Ok(()) } else { Err(recusa("interrupt", "o provedor não interrompe um turno já começado")) }
}

pub fn exigir_bifurcacao_nativa(caps: Capacidades, de_um_turno: bool) -> Result<(), Recusa> {
    if !caps.threads.bifurca {
        return Err(recusa("native_fork", "o provedor não bifurca a conversa"));
    }
    if de_um_turno && !caps.threads.bifurca_do_turno {
        return Err(recusa("fork_from_turn", "o provedor não bifurca a partir de um turno"));
    }
    if !caps.threads.ids_nativos_fortes {
        return Err(recusa("native_fork", "o provedor não expõe um id nativo forte da conversa"));
    }
    Ok(())
}

pub fn exigir_desfazer(caps: Capacidades) -> Result<(), Recusa> {
    if !caps.threads.desfaz || (!caps.checkpoint.provedor_desfaz_conversa && !caps.contexto.consome_handoff) {
        return Err(recusa("rollback", "o provedor não rebobina a conversa"));
    }
    if !caps.checkpoint.desfazer_devolve_retrato {
        return Err(recusa("rollback_snapshot", "o rebobinar não devolveu o estado da conversa"));
    }
    Ok(())
}

pub fn exigir_handoff(caps: Capacidades, estrategia: EstrategiaHandoff) -> Result<(), Recusa> {
    if !caps.contexto.consome_handoff {
        return Err(recusa("context_handoff", "o provedor não recebe o handoff"));
    }
    if !caps.contexto.aceita_contexto_sintetico {
        return Err(recusa("context_handoff", "o provedor não recebe contexto sintético"));
    }
    if matches!(estrategia, EstrategiaHandoff::Delta | EstrategiaHandoff::DeltaDaBifurcacao) && !caps.contexto.handoff_delta {
        return Err(recusa("context_handoff", "o provedor não recebe handoff por diferença"));
    }
    if matches!(estrategia, EstrategiaHandoff::ResumoCompleto) && !caps.contexto.handoff_completo {
        return Err(recusa("context_handoff", "o provedor não recebe o handoff da conversa inteira"));
    }
    Ok(())
}

pub fn decidir_bifurcacao(
    caps: Capacidades,
    mesmo_provedor: bool,
    origem_forte: bool,
    fronteira_nativa: bool,
    status: &str,
    de_um_turno: bool,
    origem_ocupada: bool,
) -> Result<Bifurcacao, Recusa> {
    let nativa = matches!(status, "completed" | "waiting")
        && mesmo_provedor
        && origem_forte
        && (!origem_ocupada || pode_bifurcar_origem_ocupada(caps, fronteira_nativa))
        && caps.threads.bifurca
        && (!de_um_turno || caps.threads.bifurca_do_turno)
        && caps.threads.ids_nativos_fortes;
    if nativa {
        return Ok(Bifurcacao::Nativa);
    }
    exigir_handoff(caps, EstrategiaHandoff::ResumoCompleto)?;
    Ok(Bifurcacao::ContextoPortatil)
}

fn recusa(capacidade: &'static str, detalhe: &str) -> Recusa {
    Recusa { capacidade, detalhe: detalhe.to_owned() }
}

fn base(turnos: Turnos, threads: Threads) -> Capacidades {
    Capacidades {
        turnos,
        threads,
        contexto: Contexto { consome_handoff: true, aceita_contexto_sintetico: true, handoff_delta: true, handoff_completo: true },
        checkpoint: Checkpoint { provedor_desfaz_conversa: true, desfazer_devolve_retrato: true },
    }
}

/// Capacidades que a política consulta, copiadas dos adaptadores do T3 v0.1.11.
pub fn do_claude() -> Capacidades {
    base(
        Turnos { desvia_ativo: true, interrompe: true, desvia_reiniciando: false, enfileira: true, expoe_turno_nativo: false, status_forte: true },
        Threads { bifurca: true, bifurca_do_turno: true, bifurca_com_origem_ocupada: true, desfaz: true, ids_nativos_fortes: true },
    )
}

pub fn do_codex() -> Capacidades {
    base(
        Turnos { desvia_ativo: true, interrompe: true, desvia_reiniciando: true, enfileira: true, expoe_turno_nativo: true, status_forte: true },
        Threads { bifurca: true, bifurca_do_turno: true, bifurca_com_origem_ocupada: true, desfaz: true, ids_nativos_fortes: true },
    )
}

pub fn do_opencode() -> Capacidades {
    base(
        Turnos { desvia_ativo: true, interrompe: true, desvia_reiniciando: true, enfileira: true, expoe_turno_nativo: false, status_forte: true },
        Threads { bifurca: true, bifurca_do_turno: true, bifurca_com_origem_ocupada: false, desfaz: true, ids_nativos_fortes: true },
    )
}

pub fn do_cursor() -> Capacidades {
    base(
        Turnos { desvia_ativo: true, interrompe: true, desvia_reiniciando: true, enfileira: true, expoe_turno_nativo: true, status_forte: true },
        Threads { bifurca: false, bifurca_do_turno: false, bifurca_com_origem_ocupada: false, desfaz: true, ids_nativos_fortes: true },
    )
}

pub fn do_pi() -> Capacidades {
    base(
        Turnos { desvia_ativo: true, interrompe: true, desvia_reiniciando: false, enfileira: true, expoe_turno_nativo: false, status_forte: true },
        Threads { bifurca: true, bifurca_do_turno: true, bifurca_com_origem_ocupada: false, desfaz: true, ids_nativos_fortes: true },
    )
}

pub fn do_acp() -> Capacidades {
    Capacidades {
        turnos: Turnos { desvia_ativo: false, interrompe: true, desvia_reiniciando: true, enfileira: true, expoe_turno_nativo: false, status_forte: true },
        threads: Threads { bifurca: false, bifurca_do_turno: false, bifurca_com_origem_ocupada: false, desfaz: true, ids_nativos_fortes: true },
        contexto: Contexto { consome_handoff: true, aceita_contexto_sintetico: true, handoff_delta: true, handoff_completo: true },
        checkpoint: Checkpoint { provedor_desfaz_conversa: false, desfazer_devolve_retrato: true },
    }
}

pub fn do_grok() -> Capacidades {
    let mut caps = do_acp();
    caps.turnos.desvia_ativo = true;
    caps.turnos.desvia_reiniciando = false;
    caps.threads.bifurca = false;
    caps.threads.bifurca_do_turno = false;
    caps
}

pub fn conhecidas(driver: &str) -> Option<Capacidades> {
    Some(match driver {
        "claude" | "claudeAgent" => do_claude(),
        "codex" => do_codex(),
        "opencode" => do_opencode(),
        "cursor" => do_cursor(),
        "pi" => do_pi(),
        "acp" => do_acp(),
        "grok" => do_grok(),
        _ => return None,
    })
}
