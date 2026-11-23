//! Ordem manual das threads na barra lateral: aplica por seção (fixadas, ativas…) e grava em `ordem-threads.json`.
use super::*;
use crate::t3::ordem_manual::OrdemManual;
use crate::threads::Thread;

/// Reordena cada trecho seguido da mesma seção pela ordem manual, sem misturar threads de seções diferentes.
pub(super) fn aplicar_por_secao(threads: &[Thread], lista: Vec<usize>, ordem: &OrdemManual, agora_ms: u64) -> Vec<usize> {
    if ordem.0.is_empty() {
        return lista;
    }
    let mut saida = Vec::with_capacity(lista.len());
    let mut i = 0;
    while i < lista.len() {
        let secao = super::barra_logica::section_of_thread(&threads[lista[i]], agora_ms);
        let mut j = i;
        while j < lista.len() && super::barra_logica::section_of_thread(&threads[lista[j]], agora_ms) == secao {
            j += 1;
        }
        let ids: Vec<String> = lista[i..j].iter().map(|k| threads[*k].id.clone()).collect();
        for id in ordem.aplicar(&ids) {
            if let Some(k) = lista[i..j].iter().find(|k| threads[**k].id == id) {
                saida.push(*k);
            }
        }
        i = j;
    }
    saida
}

impl Desktop {
    pub(super) fn save_ordem_threads(&self) {
        let Some(local) = &self.local else { return };
        let (path, json) = (local.data_path("ordem-threads.json"), self.t3.side.ordem.to_json());
        thread::spawn(move || {
            let _ = std::fs::write(path, json);
        });
    }
}
