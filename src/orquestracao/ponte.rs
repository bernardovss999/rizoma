//! A ponte entre o app (que ainda guarda a lista de conversas na janela) e o motor de eventos.
//!
//! - Ao abrir: `carregar` reidrata as conversas do log (`harness-threads.eventos.jsonl`). Sem log, migra o
//!   `harness-threads.json` da v0.1.1 (um registro `importar_threads`). Se o JSON existe e é diferente do que o log
//!   projeta (versão antiga do app mexeu nele, ou a queda veio entre a gravação do JSON e a do log), o JSON vence e a
//!   diferença entra no log.
//! - Ao gravar: a thread de gravação chama `sincronizar` com a lista da tela, que vira comandos pelo decisor.
//!   O JSON continua sendo gravado (cópia legível e caminho de volta para versões antigas).

use super::{
    comando::{Comando, Envelope},
    motor::Motor,
};
use crate::threads::{self, Thread};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

pub const ID_MIGRACAO: &str = "migracao-harness-threads-v1";

/// O log fica ao lado do JSON: `harness-threads.json` → `harness-threads.eventos.jsonl`.
pub fn caminho_log(json: &Path) -> PathBuf {
    let nome = json.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "threads".into());
    json.with_file_name(format!("{nome}.eventos.jsonl"))
}

fn motores() -> &'static Mutex<HashMap<PathBuf, Motor>> {
    static MOTORES: OnceLock<Mutex<HashMap<PathBuf, Motor>>> = OnceLock::new();
    MOTORES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// As conversas ao abrir o app. Nunca falha: sem log nem JSON, lista vazia.
pub fn carregar(json: &Path) -> Vec<Thread> {
    let log = caminho_log(json);
    let mut motor = Motor::abrir(&log);
    avisar_linhas_descartadas(&log, motor.descartadas);
    let do_json = threads::load_opt(json);
    let lista = match do_json {
        Some(lista) if !log.exists() => {
            // Migração: a v0.1.1 só tinha o JSON.
            let _ = motor.despachar(Envelope { id: ID_MIGRACAO.into(), comando: Comando::ImportarThreads { threads: lista.clone() } });
            lista
        }
        Some(mut lista) => {
            if lista != motor.threads() {
                motor.reconciliar(&mut lista);
            }
            lista
        }
        None => motor.threads().to_vec(),
    };
    if let Some(erro) = motor.erro.take() {
        threads::report_save_error(format!("log de eventos: {erro}"));
    }
    if let Ok(mut mapa) = motores().lock() {
        mapa.insert(json.to_path_buf(), motor);
    }
    lista
}

/// Linhas do log que não se leem: guarda uma cópia do arquivo como está (antes de qualquer reconciliação ou
/// compactação reescrevê-lo) e avisa a pessoa pelo mesmo canal dos erros de gravação.
fn avisar_linhas_descartadas(log: &Path, descartadas: usize) {
    if descartadas == 0 {
        return;
    }
    let tamanho = std::fs::metadata(log).map(|m| m.len()).unwrap_or(0);
    let nome = log.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "log".into());
    let copia = log.with_file_name(format!("{nome}.corrompido-{tamanho}"));
    let guardada = copia.exists() || std::fs::copy(log, &copia).is_ok();
    threads::report_save_error(format!(
        "O log de eventos das conversas tinha {descartadas} linha(s) ilegível(is) e elas foram ignoradas.{}",
        if guardada { format!(" Uma cópia do arquivo ficou em {}.", copia.display()) } else { String::new() }
    ));
}

/// Quantas linhas do log de `json` foram ignoradas por estarem ilegíveis (0 se está tudo bem ou o log não foi aberto).
pub fn descartadas_de(json: &Path) -> usize {
    motores().lock().ok().and_then(|m| m.get(json).map(|motor| motor.descartadas)).unwrap_or(0)
}

/// Chamada pela thread de gravação depois de gravar o JSON: alinha o log com a lista e compacta se ficou grande.
pub(crate) fn sincronizar(json: &Path, lista: &mut [Thread]) {
    let Ok(mut mapa) = motores().lock() else { return };
    let motor = mapa.entry(json.to_path_buf()).or_insert_with(|| Motor::abrir(&caminho_log(json)));
    motor.reconciliar(lista);
    if motor.deve_compactar()
        && let Err(erro) = motor.compactar()
    {
        motor.erro = Some(erro);
    }
    if let Some(erro) = motor.erro.take() {
        threads::report_save_error(format!("log de eventos: {erro}"));
    }
}

/// Despacha um comando já na thread de gravação (`DiskMsg::Comando`). Recusas ficam em `ultima_recusa`.
pub(crate) fn despachar(json: &Path, envelope: Envelope) {
    let Ok(mut mapa) = motores().lock() else { return };
    let motor = mapa.entry(json.to_path_buf()).or_insert_with(|| Motor::abrir(&caminho_log(json)));
    if let Err(rejeicao) = motor.despachar(envelope)
        && let Ok(mut slot) = recusa().lock()
    {
        *slot = Some(rejeicao.texto);
    }
    if let Some(erro) = motor.erro.take() {
        threads::report_save_error(format!("log de eventos: {erro}"));
    }
}

fn recusa() -> &'static Mutex<Option<String>> {
    static SLOT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// O motivo da última recusa de um comando enviado em segundo plano, se houve (e limpa).
#[allow(dead_code)]
pub fn ultima_recusa() -> Option<String> {
    recusa().lock().ok().and_then(|mut s| s.take())
}

/// As conversas que o motor desta pasta projeta agora (para teste e diagnóstico).
pub fn projecao_atual(json: &Path) -> Option<Vec<Thread>> {
    motores().lock().ok().and_then(|m| m.get(json).map(|motor| motor.threads().to_vec()))
}

#[cfg(test)]
#[path = "../../tests/regression/log_de_eventos_descarta_linha_sem_avisar.rs"]
mod log_de_eventos_descarta_linha_sem_avisar;
