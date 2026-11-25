//! Uma passada sobre as rotinas: o que venceu agora (marcando o horário como tratado) e o que se perdeu. Sem rajada:
//! cada rotina sai no máximo uma vez por passada, um horário perdido vira uma execução "perdida" só, e uma rotina de
//! thread nova que ainda está rodando pula a ocorrência.

use super::armazem::Dados;
use super::calendario::{Quando, Vencimento};
use super::{Destino, Detalhe, EstadoExecucao, Execucao, Gatilho, Origem, novo_id};
use crate::agenda::{Estado, MISSED_ERROR};

pub(crate) const PERDIDA_TEXTO: &str = "O app estava fechado no horário.";
pub(crate) const ABERTA_TEXTO: &str = "A execução anterior ainda está rodando.";

/// O horário atual já foi tratado (rodado, pulado ou perdido)? Vale para o pendente do Agendador do Windows, que
/// chega depois de o app já ter disparado no horário.
pub(crate) fn tratado(q: &Quando, agora_ms: i64, offset_secs: i64) -> bool {
    match q.gatilho {
        Gatilho::Manual | Gatilho::AoAbrirApp => true,
        Gatilho::Intervalo { .. } => agora_ms - q.ultimo_ms < q.intervalo() / 2,
        Gatilho::Unica { quando_ms } => q.ultimo_ms >= *quando_ms,
        Gatilho::Cron { .. } => q.ultimo_horario(agora_ms, offset_secs).is_none_or(|h| h <= q.ultimo_ms),
        Gatilho::Diario { .. } => q.ultimo_horario(agora_ms, offset_secs).is_some_and(|h| h <= q.ultimo_ms),
    }
}

/// Devolve o que deve rodar agora, na ordem do arquivo. `pendentes`: ids deixados pelo Agendador do Windows.
/// `ao_abrir`: primeira passada desde que o app abriu.
pub(crate) fn conferir(dados: &mut Dados, pendentes: &[String], agora_ms: i64, offset_secs: i64, ao_abrir: bool) -> Vec<(String, Origem)> {
    let mut vencidas = Vec::new();
    let mut historico = Vec::new();
    let abertas: Vec<String> = dados.execucoes.iter().filter(|e| e.estado == EstadoExecucao::Rodando).map(|e| e.rotina_id.clone()).collect();
    for registro in &mut dados.rotinas {
        let r = &registro.rotina;
        // Uma rotina ainda começando não dispara de novo; o horário espera por ela.
        if !r.ativa || r.instrucoes.trim().is_empty() || registro.situacao.ultimo_estado == Estado::Running {
            continue;
        }
        let q = Quando::de(&r.gatilho, &r.opcoes, registro.situacao.ultimo_ms);
        let vencimento = q.vencimento(agora_ms, offset_secs);
        let windows = pendentes.contains(&r.id) && !tratado(&q, agora_ms, offset_secs);
        let origem = match vencimento {
            Vencimento::Rodar { recuperada: true } => Some(Origem::Recuperada),
            Vencimento::Rodar { recuperada: false } => Some(Origem::Agenda),
            _ if windows => Some(Origem::Windows),
            _ if ao_abrir && r.gatilho == Gatilho::AoAbrirApp => Some(Origem::AoAbrir),
            _ => None,
        };
        let encerrada = |estado, detalhe, quando: i64, motivo: &str| Execucao {
            id: novo_id('x', agora_ms),
            rotina_id: r.id.clone(),
            inicio_ms: quando,
            fim_ms: Some(quando),
            estado,
            erro: Some(motivo.to_owned()),
            detalhe,
            ..Default::default()
        };
        if let Some(origem) = origem {
            // Com thread nova nada segura a segunda cópia; a thread ligada tem a fila dela.
            if abertas.contains(&r.id) && !matches!(r.destino, Destino::Thread(_)) {
                historico.push(encerrada(EstadoExecucao::Cancelada, Detalhe::Pulada, agora_ms, ABERTA_TEXTO));
            } else {
                vencidas.push((r.id.clone(), origem));
            }
            registro.situacao.ultimo_ms = agora_ms;
        } else if let Vencimento::Perdida(horario) = vencimento {
            historico.push(encerrada(EstadoExecucao::Perdida, Detalhe::Nenhum, horario, PERDIDA_TEXTO));
            registro.situacao.ultimo_ms = agora_ms;
            // A próxima é recalculada e a rotina mostra o motivo.
            registro.situacao.ultimo_estado = Estado::Failed;
            registro.situacao.ultimo_erro = MISSED_ERROR.to_owned();
        }
    }
    for execucao in historico {
        dados.registrar(execucao);
    }
    vencidas
}
