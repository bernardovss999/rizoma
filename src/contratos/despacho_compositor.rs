//! Despacho do compositor com turno rodando:
//! - `packages/client-runtime/src/state/composerDispatch.ts` (enfileirar, conduzir ou reiniciar; a compactação
//!   bloqueia a condução; rascunhos que o próprio compositor executa);
//! - comandos de barra usados aí: `/clear` e `/side`/`/btw` (`packages/shared/src/composerTrigger.ts`),
//!   `/usage-limits` (`usageLimits.ts`) e `/feedback` (`state/threadFeedback.ts`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoDespacho {
    Auto,
    Queue,
    Steer,
    Restart,
}

/// `resolveComposerDispatchMode`. `padrao` é a ação padrão do turno ativo (conduzir, se `None`);
/// `pode_conduzir` é falso durante um `/compact` explícito.
pub fn resolve_composer_dispatch_mode(rodando: bool, modificador_alternativo: bool, padrao: Option<ModoDespacho>, pode_conduzir: bool) -> ModoDespacho {
    if !rodando {
        return ModoDespacho::Auto;
    }
    if !pode_conduzir {
        return ModoDespacho::Queue;
    }
    let padrao = padrao.unwrap_or(ModoDespacho::Steer);
    if modificador_alternativo {
        return if padrao == ModoDespacho::Queue { ModoDespacho::Steer } else { ModoDespacho::Queue };
    }
    padrao
}

pub fn alternate_composer_dispatch_action(padrao: Option<ModoDespacho>) -> ModoDespacho {
    resolve_composer_dispatch_mode(true, true, padrao, true)
}

pub struct MensagemDoTurno<'a> {
    pub id: &'a str,
    pub texto: &'a str,
    pub anexos: usize,
}

fn eh_compact(texto: &str) -> bool {
    let t = texto.trim();
    t.len() >= 8 && t[..8].eq_ignore_ascii_case("/compact") && t[8..].chars().next().is_none_or(char::is_whitespace)
}

/// A compactação automática só aceita condução quando o provedor diz que ela continua rodando.
pub fn compaction_blocks_steering(
    compact_ativo: bool,
    compactacao_rodando: bool,
    conduz_durante_compactacao: bool,
    mensagem_da_rodada: Option<&str>,
    mensagens: &[MensagemDoTurno],
) -> bool {
    if compact_ativo {
        return true;
    }
    if !compactacao_rodando {
        return false;
    }
    if !conduz_durante_compactacao {
        return true;
    }
    let Some(id) = mensagem_da_rodada else { return false };
    let m = mensagens.iter().find(|m| m.id == id);
    m.is_none_or(|m| m.anexos == 0) && eh_compact(m.map(|m| m.texto).unwrap_or(""))
}

/// `/clear` como mensagem inteira arma uma sessão nova em vez de enviar.
pub fn is_clear_composer_command(texto: &str) -> bool {
    texto.trim().eq_ignore_ascii_case("/clear")
}

fn comando_com_resto<'a>(texto: &'a str, nomes: &[&str]) -> Option<&'a str> {
    let t = texto.trim();
    let resto = t.strip_prefix('/')?;
    for n in nomes {
        if resto.len() >= n.len() && resto[..n.len()].eq_ignore_ascii_case(n) {
            let depois = &resto[n.len()..];
            if depois.is_empty() {
                return Some("");
            }
            if depois.starts_with(char::is_whitespace) {
                return Some(depois.trim());
            }
        }
    }
    None
}

/// `/side [pedido]` ou o apelido `/btw [pedido]`, como mensagem inteira.
pub fn parse_side_chat_command(texto: &str) -> Option<String> {
    comando_com_resto(texto, &["side", "btw"]).map(str::to_string)
}

pub fn is_usage_limits_command(texto: &str) -> bool {
    texto.trim().to_lowercase() == "/usage-limits"
}

/// `/feedback [motivo]`: `Some(None)` sem motivo, `Some(Some(m))` com motivo.
pub fn parse_codex_feedback_command(texto: &str) -> Option<Option<String>> {
    comando_com_resto(texto, &["feedback"]).map(|r| (!r.is_empty()).then(|| r.to_string()))
}

/// `replaceTextRange` (índices em caracteres).
pub fn replace_text_range(texto: &str, inicio: usize, fim: usize, troca: &str) -> (String, usize) {
    super::colar_e_refs::replace_text_selection(texto, inicio, fim, troca)
}

pub struct RascunhoLocal<'a> {
    pub texto: &'a str,
    pub so_texto: bool,
    pub conversa_lateral: bool,
    pub limites_de_uso: bool,
    pub feedback_codex: bool,
    pub sessao_nova: bool,
}

/// O compositor executa estes rascunhos sozinho; nunca entram na fila nem conduzem o turno.
pub fn composer_runs_draft_locally(r: &RascunhoLocal) -> bool {
    if r.conversa_lateral && parse_side_chat_command(r.texto).is_some() {
        return true;
    }
    if !r.so_texto {
        return false;
    }
    (r.limites_de_uso && is_usage_limits_command(r.texto))
        || (r.feedback_codex && parse_codex_feedback_command(r.texto).is_some())
        || (r.sessao_nova && is_clear_composer_command(r.texto))
}

/// Capacidades de turno do provedor (`OrchestrationV2ProviderCapabilities["turns"]`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CapacidadesTurno {
    pub conducao_ativa: bool,
    pub interromper: bool,
    pub conduzir_reiniciando: bool,
    pub conduz_durante_compactacao: bool,
}

/// `supportsSteering` (T3 #40767): reiniciar só conduz se o provedor também interrompe.
pub fn suporta_conducao(t: &CapacidadesTurno) -> bool {
    t.conducao_ativa || (t.interromper && t.conduzir_reiniciando)
}

/// `threadCanSteer`: sem sessão ligada ainda, a condução espera pelo turno; sessão que não conduz mostra "Fila".
pub fn thread_can_steer(
    turnos: Option<&CapacidadesTurno>,
    compact_ativo: bool,
    compactacao_rodando: bool,
    mensagem_da_rodada: Option<&str>,
    mensagens: &[MensagemDoTurno],
) -> bool {
    if let Some(t) = turnos
        && !suporta_conducao(t)
    {
        return false;
    }
    let durante = turnos.is_some_and(|t| t.conduz_durante_compactacao);
    !compaction_blocks_steering(compact_ativo, compactacao_rodando, durante, mensagem_da_rodada, mensagens)
}
