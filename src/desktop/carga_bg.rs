//! Carga em segundo plano com cache, para o que a interface precisa ler do disco (listas de arquivos, scripts,
//! metadados). O quadro nunca espera o disco: `obter` devolve na hora o que já chegou (ou `None`, e o desenho mostra
//! "Carregando…") e, na primeira vez que vê uma chave, lança o trabalho numa thread. Quando o trabalho termina, a janela
//! é acordada. Uma chave só é lida de novo se `invalidar` for chamado (por exemplo, ao fim do turno do agente) ou se a
//! chave mudar (ela costuma levar o `mtime` do que foi lido).

use eframe::egui;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

enum Casa<V> {
    Lendo,
    Pronta(V),
}

pub struct CargaBg<K, V> {
    mapa: Arc<Mutex<HashMap<K, Casa<V>>>>,
    lancadas: Arc<AtomicUsize>,
}

impl<K, V> Clone for CargaBg<K, V> {
    fn clone(&self) -> Self {
        Self { mapa: self.mapa.clone(), lancadas: self.lancadas.clone() }
    }
}

impl<K, V> Default for CargaBg<K, V> {
    fn default() -> Self {
        Self { mapa: Arc::new(Mutex::new(HashMap::new())), lancadas: Arc::new(AtomicUsize::new(0)) }
    }
}

fn travar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl<K: Hash + Eq + Clone + Send + 'static, V: Clone + Send + 'static> CargaBg<K, V> {
    /// O valor pronto da chave, ou `None` enquanto ele é lido (o trabalho é lançado na primeira chamada).
    pub fn obter(&self, ctx: &egui::Context, chave: K, trabalho: impl FnOnce() -> V + Send + 'static) -> Option<V> {
        {
            let mut mapa = travar(&self.mapa);
            match mapa.get(&chave) {
                Some(Casa::Pronta(v)) => return Some(v.clone()),
                Some(Casa::Lendo) => return None,
                None => {}
            }
            mapa.insert(chave.clone(), Casa::Lendo);
        }
        self.lancadas.fetch_add(1, Ordering::SeqCst);
        let (mapa, ctx) = (self.mapa.clone(), ctx.clone());
        std::thread::spawn(move || {
            let valor = trabalho();
            travar(&mapa).insert(chave, Casa::Pronta(valor));
            ctx.request_repaint();
        });
        None
    }

    /// Só olha: o valor pronto, sem lançar nada.
    pub fn pronto(&self, chave: &K) -> Option<V> {
        match travar(&self.mapa).get(chave) {
            Some(Casa::Pronta(v)) => Some(v.clone()),
            _ => None,
        }
    }

    /// Esquece as chaves que casam: a próxima `obter` lê de novo. O valor antigo some só quando o novo chega? Não:
    /// some já, e a tela mostra "Carregando…" por um instante (a leitura é rápida e fora do quadro).
    pub fn invalidar(&self, casa: impl Fn(&K) -> bool) {
        travar(&self.mapa).retain(|k, c| !(casa(k) && matches!(c, Casa::Pronta(_))));
    }

    pub fn limpar(&self) {
        self.invalidar(|_| true);
    }

    /// Quantos trabalhos foram lançados (para os testes provarem que o quadro não relê).
    pub fn lancadas(&self) -> usize {
        self.lancadas.load(Ordering::SeqCst)
    }
}

/// Atraso de digitação: só deixa passar a consulta quando ela ficou parada por `espera`. Guarda o último valor visto.
#[derive(Default, Clone)]
pub struct Atraso {
    ultimo: Option<(String, std::time::Instant)>,
}

impl Atraso {
    /// `true` quando `valor` já ficou parado por `espera`. Enquanto não, agenda um novo quadro para daqui a pouco.
    pub fn assentou(&mut self, ctx: &egui::Context, valor: &str, espera: std::time::Duration) -> bool {
        let agora = std::time::Instant::now();
        match &self.ultimo {
            Some((v, desde)) if v == valor => {
                if agora.duration_since(*desde) >= espera {
                    true
                } else {
                    ctx.request_repaint_after(espera - agora.duration_since(*desde));
                    false
                }
            }
            _ => {
                self.ultimo = Some((valor.to_owned(), agora));
                ctx.request_repaint_after(espera);
                false
            }
        }
    }
}

/// `mtime` de um caminho em milissegundos (0 se não der para ler). Uma chamada de `stat`; use só em thread de trabalho
/// ou quando o resultado já está guardado.
pub fn mtime_ms(caminho: &std::path::Path) -> u128 {
    std::fs::metadata(caminho).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obter_nao_le_na_thread_que_chamou_e_o_resultado_chega_depois() {
        let carga: CargaBg<u32, std::thread::ThreadId> = CargaBg::default();
        let ctx = egui::Context::default();
        let (liberar, espera) = std::sync::mpsc::channel::<()>();
        let primeiro = carga.obter(&ctx, 1, move || {
            let _ = espera.recv_timeout(std::time::Duration::from_secs(20));
            std::thread::current().id()
        });
        assert!(primeiro.is_none(), "o resultado não existe antes de o trabalho acabar");
        assert!(carga.obter(&ctx, 1, || unreachable!("já está lendo")).is_none());
        liberar.send(()).unwrap();
        let fim = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let id = loop {
            if let Some(id) = carga.obter(&ctx, 1, || unreachable!("não relê")) {
                break id;
            }
            assert!(std::time::Instant::now() < fim, "o trabalho nunca terminou");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_ne!(id, std::thread::current().id(), "o trabalho rodou em outra thread");
        assert_eq!(carga.lancadas(), 1);
    }

    #[test]
    fn invalidar_faz_ler_de_novo() {
        let carga: CargaBg<u32, u32> = CargaBg::default();
        let ctx = egui::Context::default();
        let esperar = |c: &CargaBg<u32, u32>, k| {
            let fim = std::time::Instant::now() + std::time::Duration::from_secs(20);
            loop {
                if let Some(v) = c.obter(&ctx, k, || 99) {
                    return v;
                }
                assert!(std::time::Instant::now() < fim);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        carga.obter(&ctx, 1, || 7);
        assert_eq!(esperar(&carga, 1), 7);
        carga.invalidar(|k| *k == 1);
        assert_eq!(esperar(&carga, 1), 99);
        assert_eq!(carga.lancadas(), 2);
    }
}
