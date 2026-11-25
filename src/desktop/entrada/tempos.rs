//! Diagnóstico da partida (v0.2.0): com `RIZOMA_TEMPOS_INICIO=1`, cada etapa entre abrir o processo e o primeiro quadro
//! da abertura grava o tempo em `inicio-tempos.log` na pasta de dados. Sem a variável, não faz nada.

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

fn relogio() -> &'static Instant {
    static T0: OnceLock<Instant> = OnceLock::new();
    T0.get_or_init(Instant::now)
}

fn ligado() -> bool {
    static LIGADO: OnceLock<bool> = OnceLock::new();
    *LIGADO.get_or_init(|| std::env::var_os("RIZOMA_TEMPOS_INICIO").is_some())
}

static LINHAS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Marca o fim de uma etapa.
pub(in crate::desktop) fn marcar(etapa: &str) {
    let t = relogio().elapsed().as_secs_f64() * 1000.0;
    if ligado() {
        LINHAS.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{t:9.1} ms  {etapa}"));
    }
}

/// Grava o que foi marcado (uma vez, no primeiro quadro da abertura).
pub(in crate::desktop) fn gravar(pasta: Option<&std::path::Path>) {
    if !ligado() {
        return;
    }
    let Some(pasta) = pasta else { return };
    let linhas = std::mem::take(&mut *LINHAS.lock().unwrap_or_else(|e| e.into_inner()));
    if !linhas.is_empty() {
        let _ = std::fs::write(pasta.join("inicio-tempos.log"), linhas.join("\n") + "\n");
    }
}
