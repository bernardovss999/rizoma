//! Estados da conversa que o T3 mostra no fim da timeline e nos banners do compositor.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT.
//! Origens: `chat/ThreadActivityBanners.tsx` (Stop sem resposta, branch, pergunta), `chat/UsageLimitRecoveryBanner.tsx`
//! e `client-runtime/state/threadExecution.ts` (`limitRecoveryOwnsSnooze`), `chat/ThreadNow.tsx`, `chat/ThreadStatusLine.tsx`,
//! `chat/timelineMinimapItems.ts`, `chat/MessagesTimeline.logic.ts` (minimapa e turn-fold), `chat/ThreadVisitWatermark.tsx`,
//! `timestampFormat.ts` (`relative_refresh_ms`), `client-runtime/state/threadActivityAnnouncement.ts`,
//! `chat/useTimelineRewind.ts` e `chat/ChatOverlayHosts.tsx` (confirmação de voltar a conversa),
//! `apps/server` (`CODEX_STOP_CONFIRM_TIMEOUT_MS` = 10 s).

use super::editar::{self, Rewind};
use super::timeline::{self, ThreadStatus};
use crate::threads::{Role, Thread};

/// O Stop que o provedor não confirmou vira "não responde" depois deste prazo (o mesmo 10 s do Codex no T3).
pub const PARADA_SEM_RESPOSTA_MS: u64 = 10_000;
pub const MARCA_VISITA: &str = "Novas desde a última visita";
pub const MIN_PONTOS_MINIMAPA: usize = 2;
/// Turnos recentes que ficam abertos; o que vier antes dobra numa linha só.
pub const TURNOS_ABERTOS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinhaParada {
    pub titulo: &'static str,
    pub detalhe: Option<&'static str>,
    /// `Some` quando o botão "Forçar parada" aparece.
    pub acao: Option<&'static str>,
    pub ocupada: bool,
}

/// `Parando…` enquanto o Stop anda; depois do prazo, "Agente não responde ao Stop" e "Forçar parada".
pub fn linha_parada(decorrido_ms: u64, forcando: bool, pode_forcar: bool) -> LinhaParada {
    if forcando {
        return LinhaParada { titulo: "Parando…", detalhe: None, acao: Some("Forçando parada…"), ocupada: true };
    }
    if decorrido_ms >= PARADA_SEM_RESPOSTA_MS && pode_forcar {
        LinhaParada {
            titulo: "Agente não responde ao Stop",
            detalhe: Some("Pode estar sem memória. Forçar parada encerra os processos."),
            acao: Some("Forçar parada"),
            ocupada: false,
        }
    } else {
        LinhaParada { titulo: "Parando…", detalhe: None, acao: None, ocupada: false }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerBranch {
    pub titulo: String,
    pub dica: String,
    pub acao: &'static str,
}

/// Banner só quando a branch da conversa e a da pasta existem e diferem, e o aviso não foi dispensado.
pub fn banner_branch(da_thread: Option<&str>, atual: Option<&str>, dispensada: bool, restaurando: bool) -> Option<BannerBranch> {
    if dispensada {
        return None;
    }
    let (da_thread, atual) = (da_thread?.trim(), atual?.trim());
    if da_thread.is_empty() || atual.is_empty() || da_thread == atual {
        return None;
    }
    Some(BannerBranch {
        titulo: format!("A branch mudou de {da_thread}"),
        dica: format!("Esta conversa rodou por último em {da_thread}. Enviar continua em {atual}."),
        acao: if restaurando { "Restaurando…" } else { "Restaurar branch" },
    })
}

/// Chave do aviso dispensado: muda se a branch da conversa ou a da pasta mudar.
pub fn chave_branch(thread: &str, da_thread: &str, atual: &str) -> String {
    format!("{thread}|{da_thread}|{atual}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recuperacao {
    pub turno: String,
    pub reset_ms: u64,
    /// "Retomar no reset" ligado.
    pub auto: bool,
    /// "Soneca até o reset" ligada. O prazo da soneca é o próprio reset.
    pub soneca: bool,
}

/// A soneca desta recuperação ainda vale: o T3 só trata como soneca o prazo igual ao reset.
pub fn soneca_desta(rec: Option<&Recuperacao>, turno: &str, reset_ms: u64) -> bool {
    rec.is_some_and(|r| r.soneca && r.turno == turno && r.reset_ms == reset_ms)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerLimite {
    pub titulo: &'static str,
    pub descricao: String,
    /// "Retomar no reset" ou "Cancelar retomada".
    pub retomar: Option<&'static str>,
    /// "Soneca até o reset" ou "Acordar agora".
    pub soneca: Option<&'static str>,
}

fn relogio(ms: u64) -> String {
    if ms == 0 {
        return "horário desconhecido".into();
    }
    let total = ms / 1000;
    let (h, m) = ((total / 3600) % 24, (total / 60) % 60);
    format!("{h:02}:{m:02}")
}

/// Lê "tente de novo em 5 minutos" (e horas/segundos) do texto do provedor. Sem número, não inventa horário.
pub fn reset_no_texto(erro: &str, agora_ms: u64) -> Option<u64> {
    let m = erro.to_lowercase();
    let achar = |unidade: &[&str], mult: u64| -> Option<u64> {
        for u in unidade {
            let Some(indice) = m.find(u) else { continue };
            let antes = m[..indice].trim_end();
            let Some(n) = antes.rsplit(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse::<u64>().ok()) else { continue };
            if n == 0 {
                continue;
            }
            return Some(agora_ms.saturating_add(n.saturating_mul(mult)));
        }
        None
    };
    achar(&["segundos", "seconds", "second"], 1_000)
        .or_else(|| achar(&["minutos", "minuto", "minutes", "minute"], 60_000))
        .or_else(|| achar(&["horas", "hora", "hours", "hour"], 3_600_000))
}

pub fn banner_limite(erro_de_limite: bool, reset_ms: Option<u64>, parado_ms: u64, agora_ms: u64, pedido_pendente: bool, rec: Option<&Recuperacao>, salvando: bool) -> Option<BannerLimite> {
    if !erro_de_limite {
        return None;
    }
    let pode = !pedido_pendente && reset_ms.is_some_and(|r| r > parado_ms);
    let reset = reset_ms.filter(|_| pode);
    let retoma = reset.is_some_and(|r| rec.is_some_and(|g| g.auto && g.reset_ms == r));
    let soneca = reset.is_some_and(|r| soneca_desta(rec, rec.map(|g| g.turno.as_str()).unwrap_or(""), r));
    let quando = reset.unwrap_or(0);
    let passou = reset.is_some_and(|r| r <= agora_ms);
    let descricao = match reset {
        None => "Horário de reinício indisponível; tente de novo à mão".to_owned(),
        // T3 #39889: depois do horário o texto vai para o passado, com a hora em que reiniciou.
        Some(_) if passou => format!("Reiniciou às {}", relogio(quando)),
        Some(_) if retoma => format!("Retoma em {}", relogio(quando)),
        Some(_) => format!("Reinicia em {}", relogio(quando)),
    };
    let (retomar, soneca_rotulo) = if !pode {
        (None, None)
    } else if salvando {
        (Some("Salvando…"), Some("Salvando…"))
    } else {
        (
            Some(if retoma { "Cancelar retomada" } else { "Retomar no reset" }),
            Some(if soneca { "Acordar agora" } else { "Soneca até o reset" }),
        )
    };
    Some(BannerLimite { titulo: "Limite de uso atingido", descricao, retomar, soneca: soneca_rotulo })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcaoLimite {
    AlternarRetomada,
    AlternarSoneca,
}

/// Aplica o clique. Soneca com o reset já passado não muda nada e devolve o erro do T3.
pub fn aplicar_limite(rec: &mut Recuperacao, acao: AcaoLimite, agora_ms: u64) -> Result<(), &'static str> {
    match acao {
        AcaoLimite::AlternarRetomada => rec.auto = !rec.auto,
        AcaoLimite::AlternarSoneca => {
            if !rec.soneca && rec.reset_ms <= agora_ms {
                return Err("O horário de reinício já passou. Tente de novo à mão.");
            }
            rec.soneca = !rec.soneca;
        }
    }
    Ok(())
}

/// Hora de mandar a continuação: retomada ligada, sem soneca, reset vencido.
pub fn deve_retomar(rec: Option<&Recuperacao>, agora_ms: u64, ocupada: bool) -> bool {
    rec.is_some_and(|r| r.auto && !r.soneca && r.reset_ms > 0 && agora_ms >= r.reset_ms && !ocupada)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinhaPergunta {
    pub titulo: &'static str,
    pub acao: &'static str,
}

/// A linha dos banners e do fim da timeline. Aprovação ganha da pergunta.
pub fn linha_pergunta(aprovacao: bool, pergunta: bool) -> Option<LinhaPergunta> {
    if aprovacao {
        Some(LinhaPergunta { titulo: "Aprovação pendente", acao: "Abrir aprovação" })
    } else if pergunta {
        Some(LinhaPergunta { titulo: "Pergunta pendente", acao: "Abrir pergunta" })
    } else {
        None
    }
}

/// Estado da thread na própria timeline (o ponto da barra lateral, em palavras).
pub fn rotulo_na_timeline(status: ThreadStatus) -> &'static str {
    match status {
        ThreadStatus::Idle => "Pronto",
        ThreadStatus::Working => "Rodando",
        ThreadStatus::NeedsAttention => "Aprovação",
        ThreadStatus::Error => "Erro",
        ThreadStatus::Done => "Não lido",
        ThreadStatus::Limited => "Limite de uso",
    }
}

/// Primeira mensagem com carimbo depois da visita. Sem visita, ou com carimbo vazio, não marca.
pub fn primeira_nova(carimbos_ms: &[u64], visita_ms: Option<u64>) -> Option<usize> {
    let visita = visita_ms?;
    carimbos_ms.iter().position(|ms| *ms > visita && *ms > 0)
}

/// O menor prazo até algum rótulo relativo mudar. `None` sem carimbo válido.
pub fn menor_repintura(agora_ms: u64, carimbos_ms: &[u64]) -> Option<u64> {
    carimbos_ms.iter().copied().filter(|ms| *ms > 0 && *ms <= agora_ms).map(|ms| timeline::relative_refresh_ms(agora_ms, ms)).min()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PontoMinimapa {
    pub mensagem: usize,
    pub pedido: String,
    pub resposta: String,
}

fn uma_linha(texto: &str) -> String {
    let mut limpo = String::new();
    for ch in texto.chars() {
        if limpo.chars().count() >= 160 {
            limpo.push('…');
            break;
        }
        limpo.push(if ch.is_whitespace() { ' ' } else { ch });
    }
    limpo.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Um ponto por pedido da pessoa; a resposta é o último texto do agente antes do pedido seguinte.
pub fn minimapa(mensagens: &[(Role, &str)]) -> Vec<PontoMinimapa> {
    let mut pontos = Vec::new();
    for (i, (papel, texto)) in mensagens.iter().enumerate() {
        if *papel != Role::User {
            continue;
        }
        let mut resposta = String::new();
        for (papel, texto) in mensagens.iter().skip(i + 1) {
            if *papel == Role::User {
                break;
            }
            if *papel == Role::Agent && !texto.trim().is_empty() {
                resposta = uma_linha(texto);
            }
        }
        pontos.push(PontoMinimapa { mensagem: i, pedido: uma_linha(texto), resposta });
    }
    pontos
}

pub fn minimapa_visivel(n: usize) -> bool {
    n >= MIN_PONTOS_MINIMAPA
}

/// Índice do ponto sob o ponteiro (`resolveTimelineMinimapIndexFromPointer`).
pub fn indice_pelo_ponteiro(n: usize, topo: f32, altura: f32, y: f32) -> Option<usize> {
    if n == 0 || altura <= 0.0 {
        return None;
    }
    if n == 1 {
        return Some(0);
    }
    let t = ((y - topo) / altura).clamp(0.0, 1.0);
    Some(((t * (n as f32 - 1.0)).round() as usize).min(n - 1))
}

/// Turno anterior ou próximo. No fim não há próximo; no começo não há anterior. Sem atual, o próximo é o primeiro.
pub fn turno_adjacente(atual: Option<usize>, n: usize, frente: bool) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let Some(atual) = atual else {
        return if frente { Some(0) } else { None };
    };
    if atual >= n {
        return None;
    }
    if frente { (atual + 1 < n).then_some(atual + 1) } else { atual.checked_sub(1) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DobraTurnos {
    /// Mensagens `[0, ate)` ficam atrás da linha.
    pub ate: usize,
    pub turnos: usize,
    pub rotulo: String,
}

/// Dobra os turnos antigos e deixa os `manter` pedidos mais novos à mostra. Menos que isso, não dobra.
pub fn dobra_de_turnos(papeis: &[Role], manter: usize) -> Option<DobraTurnos> {
    let pedidos: Vec<usize> = papeis.iter().enumerate().filter(|(_, p)| **p == Role::User).map(|(i, _)| i).collect();
    if manter == 0 || pedidos.len() <= manter {
        return None;
    }
    let escondidos = pedidos.len() - manter;
    let ate = pedidos[escondidos];
    if ate == 0 {
        return None;
    }
    let rotulo = if escondidos == 1 { "1 turno antigo".to_owned() } else { format!("{escondidos} turnos antigos") };
    Some(DobraTurnos { ate, turnos: escondidos, rotulo })
}

/// Faixas (bytes, em fronteira de caractere) em que a consulta aparece, sem ligar para maiúsculas.
pub fn faixas(texto: &str, consulta: &str) -> Vec<(usize, usize)> {
    let q: Vec<char> = consulta.trim().chars().flat_map(|c| c.to_lowercase()).collect();
    if q.is_empty() {
        return Vec::new();
    }
    let mapa: Vec<(usize, char)> = texto.char_indices().flat_map(|(i, c)| c.to_lowercase().map(move |l| (i, l)).collect::<Vec<_>>()).collect();
    let mut saida = Vec::new();
    let mut i = 0;
    while i + q.len() <= mapa.len() {
        if mapa[i..i + q.len()].iter().map(|(_, c)| *c).eq(q.iter().copied()) {
            let ini = mapa[i].0;
            let fim = mapa.get(i + q.len()).map(|(b, _)| *b).unwrap_or(texto.len());
            saida.push((ini, fim));
            i += q.len();
        } else {
            i += 1;
        }
    }
    saida
}

fn continua_o_grafema(c: char) -> bool {
    matches!(c, '\u{200d}' | '\u{fe0e}' | '\u{fe0f}' | '\u{20e3}' | '\u{300}'..='\u{36f}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}')
}

fn indicador_regional(c: char) -> bool {
    ('\u{1f1e6}'..='\u{1f1ff}').contains(&c)
}

/// O corte entre `chars[i - 1]` e `chars[i]` separaria um grafema (bandeira, emoji composto, letra com acento solto)?
fn corta_grafema(chars: &[(usize, char)], i: usize) -> bool {
    if i == 0 || i >= chars.len() {
        return false;
    }
    let (antes, depois) = (chars[i - 1].1, chars[i].1);
    if continua_o_grafema(depois) || antes == '\u{200d}' {
        return true;
    }
    // Bandeira: duas letras regionais formam um par; um corte depois de quantidade ímpar a parte ao meio.
    indicador_regional(antes) && indicador_regional(depois) && chars[..i].iter().rev().take_while(|(_, c)| indicador_regional(*c)).count() % 2 == 1
}

/// Janela curta em volta do primeiro achado, para a barra de busca realçar o trecho. Não corta bandeira, emoji composto
/// nem acento combinado ao meio (o `buildSearchSnippet` do T3 para entre grafemas).
pub fn trecho(texto: &str, consulta: &str) -> Option<String> {
    let (ini, fim) = faixas(texto, consulta).into_iter().next()?;
    let chars: Vec<(usize, char)> = texto.char_indices().collect();
    let mut a = chars.iter().position(|(b, _)| *b >= ini).unwrap_or(0);
    let mut z = chars.iter().position(|(b, _)| *b >= fim).unwrap_or(chars.len());
    let achado_z = z;
    a = a.saturating_sub(24);
    z = (z + 24).min(chars.len());
    while a > 0 && corta_grafema(&chars, a) {
        a -= 1;
    }
    while z > achado_z && corta_grafema(&chars, z) {
        z -= 1;
    }
    let mut s: String = chars[a..z].iter().map(|(_, c)| *c).collect();
    if a > 0 {
        s.insert(0, '…');
    }
    if z < chars.len() {
        s.push('…');
    }
    Some(s.split_whitespace().collect::<Vec<_>>().join(" "))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Atividade {
    Trabalhando,
    Aprovacao,
    Entrada,
    Ociosa,
}

/// Os estados do turno no vocabulário do t3code; alguns (`NaFila`, `Preparando`, `Comecando`, `Cancelado`) ainda não são
/// produzidos pelo motor local, mas as perguntas de baixo (`em_andamento`, `parada`...) já os tratam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum EstadoTurno {
    NaFila,
    Preparando,
    Comecando,
    Rodando,
    Esperando,
    Concluido,
    Falhou,
    Interrompido,
    Cancelado,
    Desfeito,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foto {
    pub atividade: Atividade,
    pub pedido: Option<String>,
    pub turno: Option<String>,
    pub estado: Option<EstadoTurno>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Curso {
    Nenhum,
    Desconhecido,
    Id(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoriaAnuncio {
    foto: Foto,
    curso: Curso,
    liquidado: Option<String>,
    ocioso: Option<String>,
}

fn em_andamento(e: Option<EstadoTurno>) -> bool {
    matches!(e, Some(EstadoTurno::Preparando | EstadoTurno::Comecando | EstadoTurno::Rodando | EstadoTurno::Esperando))
}

fn comecando(e: Option<EstadoTurno>) -> bool {
    matches!(e, Some(EstadoTurno::NaFila | EstadoTurno::Preparando | EstadoTurno::Comecando))
}

fn desfecho(e: Option<EstadoTurno>) -> Option<&'static str> {
    match e {
        Some(EstadoTurno::Concluido) => Some("Concluída"),
        Some(EstadoTurno::Falhou) => Some("Falhou"),
        Some(EstadoTurno::Interrompido | EstadoTurno::Cancelado) => Some("Parada"),
        _ => None,
    }
}

/// O que o leitor de tela ouve quando o turno muda. A primeira foto de uma conversa fica em silêncio.
pub fn proximo_anuncio(anterior: Option<&MemoriaAnuncio>, proxima: &Foto) -> (MemoriaAnuncio, Option<&'static str>) {
    let ociosa = proxima.atividade == Atividade::Ociosa;
    let ocioso = if ociosa && !comecando(proxima.estado) { proxima.turno.clone() } else { anterior.and_then(|a| a.ocioso.clone()) };
    let novo = if !ociosa && em_andamento(proxima.estado) && proxima.turno != ocioso { proxima.turno.clone() } else { None };
    if anterior.is_none() {
        let curso = if ociosa { Curso::Nenhum } else { novo.clone().map(Curso::Id).unwrap_or(Curso::Desconhecido) };
        let liquidado = desfecho(proxima.estado).is_some().then(|| proxima.turno.clone()).flatten();
        return (MemoriaAnuncio { foto: proxima.clone(), curso, liquidado, ocioso }, None);
    }
    let anterior = anterior.unwrap();
    let mut memoria = MemoriaAnuncio { foto: proxima.clone(), curso: anterior.curso.clone(), liquidado: anterior.liquidado.clone(), ocioso: ocioso.clone() };
    if !ociosa {
        let comecou = match &anterior.curso {
            Curso::Nenhum => true,
            Curso::Desconhecido => false,
            Curso::Id(id) => novo.as_ref().is_some_and(|n| n != id),
        };
        memoria.curso = if comecou || matches!(anterior.curso, Curso::Desconhecido) { novo.clone().map(Curso::Id).unwrap_or(Curso::Desconhecido) } else { anterior.curso.clone() };
        let anuncio = match proxima.atividade {
            Atividade::Aprovacao if anterior.foto.atividade == Atividade::Aprovacao && anterior.foto.pedido == proxima.pedido => None,
            Atividade::Aprovacao => Some("Precisa de aprovação"),
            Atividade::Entrada if anterior.foto.atividade == Atividade::Entrada && anterior.foto.pedido == proxima.pedido => None,
            Atividade::Entrada => Some("Precisa de você"),
            _ if comecou => Some("Trabalhando"),
            _ => None,
        };
        return (memoria, anuncio);
    }
    let fim = desfecho(proxima.estado);
    if matches!(anterior.curso, Curso::Nenhum) {
        if fim.is_some() {
            memoria.liquidado = proxima.turno.clone();
        }
        return (memoria, None);
    }
    if proxima.estado == Some(EstadoTurno::Desfeito) {
        memoria.curso = Curso::Nenhum;
        memoria.liquidado = proxima.turno.clone();
        return (memoria, None);
    }
    if fim.is_none() {
        return (memoria, None);
    }
    if proxima.turno == anterior.liquidado {
        memoria.curso = Curso::Nenhum;
        return (memoria, None);
    }
    if matches!(anterior.curso, Curso::Desconhecido) && proxima.turno == anterior.ocioso {
        memoria.liquidado = proxima.turno.clone();
        return (memoria, None);
    }
    memoria.curso = Curso::Nenhum;
    memoria.liquidado = proxima.turno.clone();
    (memoria, fim)
}

/// Volta a conversa até o pedido `at`. Sem `desfazer_arquivos`, o ponto de restauração não é aplicado.
pub fn rewind_unificado(thread: &mut Thread, at: usize, now: &str, desfazer_arquivos: bool) -> Option<Rewind> {
    let mut rewind = editar::rewind(thread, at, now)?;
    if !desfazer_arquivos {
        rewind.checkpoint = None;
    }
    Some(rewind)
}

pub fn pode_desfazer_arquivos(thread: &Thread, at: usize) -> bool {
    thread.messages.get(at + 1..).is_some_and(|resto| resto.iter().any(|m| m.role == Role::Agent && !m.checkpoint.is_empty()))
}

/// Resumo do botão "Rolar até o fim" (`scrollToEndSummary` do `ChatView.tsx`): o que espera no fim da conversa.
pub fn resumo_ao_fim(aguardando: Option<&str>, na_fila: usize) -> Option<String> {
    let fila = (na_fila > 0).then(|| format!("{na_fila} na fila"));
    let partes: Vec<String> = aguardando.map(str::to_owned).into_iter().chain(fila).collect();
    (!partes.is_empty()).then(|| partes.join(" · "))
}

#[cfg(test)]
#[path = "../../tests/regression/conversa_resumo_ao_fim.rs"]
mod resumo;
#[cfg(test)]
#[path = "../../tests/regression/estado-agente-nao-responde-ao-stop.rs"]
mod parada;
#[cfg(test)]
#[path = "../../tests/regression/estado-branch-mudou.rs"]
mod branch;
#[cfg(test)]
#[path = "../../tests/regression/estado-limite-de-uso-na-conversa.rs"]
mod limite;
#[cfg(test)]
#[path = "../../tests/regression/estado-linha-de-pergunta-pendente.rs"]
mod pergunta;
#[cfg(test)]
#[path = "../../tests/regression/estado-busca-realce-na-conversa.rs"]
mod realce;
#[cfg(test)]
#[path = "../../tests/regression/estado-minimapa-da-conversa.rs"]
mod minimapa;
#[cfg(test)]
#[path = "../../tests/regression/estado-marca-de-visita-e-estado-da-thread.rs"]
mod visita;
#[cfg(test)]
#[path = "../../tests/regression/estado-tempo-relativo-nao-atualizava.rs"]
mod tempo;
#[cfg(test)]
#[path = "../../tests/regression/estado-anuncio-de-acessibilidade.rs"]
mod anuncio;
#[cfg(test)]
#[path = "../../tests/regression/estado-dobra-de-turnos-e-rewind.rs"]
mod dobra;
#[cfg(test)]
#[path = "../../tests/regression/trecho-da-busca-nao-corta-emoji.rs"]
mod trecho_emoji;
