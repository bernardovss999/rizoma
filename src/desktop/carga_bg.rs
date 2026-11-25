//! Carga em segundo plano com cache, para o que a interface precisa ler do disco (listas de arquivos, scripts,
//! metadados). O quadro nunca espera o disco: `obter` devolve na hora o que já chegou (ou `None`, e o desenho mostra
//! "Carregando…") e, na primeira vez que vê uma chave, lança o trabalho numa thread. Quando o trabalho termina, a janela
//! é acordada. Uma chave só é lida de novo se `invalidar` for chamado, se a chave mudar (ela costuma levar o `mtime`
//! do que foi lido) ou, com `obter_renovando`, quando o valor envelhece: aí o valor antigo continua na tela e o novo
//! chega em segundo plano (nada de `stat` por quadro para saber se a pasta mudou).

use eframe::egui;
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

enum Casa<V> {
    Lendo,
    Pronta(Pronta<V>),
}

struct Pronta<V> {
    valor: V,
    quando: Instant,
    /// Uma releitura já está a caminho.
    renovando: bool,
    /// Alguém disse que o conteúdo pode ter mudado (fim de turno do agente): relê na próxima vez que for pedido.
    velha: bool,
}

#[cfg(test)]
thread_local! {
    static ASSINCRONO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Só nos testes: nesta thread de teste, `obter` não espera o trabalho (como em produção). Sem isto, `obter` espera o
/// trabalho terminar, para os testes de tela que clicam logo depois de abrir uma lista continuarem determinísticos.
#[cfg(test)]
pub fn modo_assincrono_neste_teste() {
    ASSINCRONO.with(|c| c.set(true));
}

/// Só nos testes: este teste pediu o modo assíncrono (gravações e leituras como em produção)?
#[cfg(test)]
pub fn assincrono_neste_teste() -> bool {
    ASSINCRONO.with(|c| c.get())
}

pub struct CargaBg<K, V> {
    mapa: Arc<Mutex<HashMap<K, Casa<V>>>>,
    lancadas: Arc<AtomicUsize>,
    /// Em que thread rodou o último trabalho (os testes provam que não foi a da janela).
    trabalhador: Arc<Mutex<Option<std::thread::ThreadId>>>,
}

impl<K, V> Clone for CargaBg<K, V> {
    fn clone(&self) -> Self {
        Self { mapa: self.mapa.clone(), lancadas: self.lancadas.clone(), trabalhador: self.trabalhador.clone() }
    }
}

impl<K, V> Default for CargaBg<K, V> {
    fn default() -> Self {
        Self { mapa: Arc::new(Mutex::new(HashMap::new())), lancadas: Arc::new(AtomicUsize::new(0)), trabalhador: Arc::new(Mutex::new(None)) }
    }
}

fn travar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl<K: Hash + Eq + Clone + Send + 'static, V: Clone + Send + 'static> CargaBg<K, V> {
    fn lancar(&self, ctx: &egui::Context, chave: K, trabalho: impl FnOnce() -> V + Send + 'static) {
        self.lancadas.fetch_add(1, Ordering::SeqCst);
        let (mapa, ctx, trabalhador) = (self.mapa.clone(), ctx.clone(), self.trabalhador.clone());
        std::thread::spawn(move || {
            *travar(&trabalhador) = Some(std::thread::current().id());
            let valor = trabalho();
            travar(&mapa).insert(chave, Casa::Pronta(Pronta { valor, quando: Instant::now(), renovando: false, velha: false }));
            ctx.request_repaint();
        });
    }

    /// Nos testes (fora do modo assíncrono) espera o valor novo chegar: devolve o valor pronto e já renovado.
    #[cfg(test)]
    fn esperar_em_teste(&self, chave: &K) -> Option<V> {
        if ASSINCRONO.with(|c| c.get()) {
            return None;
        }
        let fim = Instant::now() + Duration::from_secs(10);
        while Instant::now() < fim {
            if let Some(Casa::Pronta(p)) = travar(&self.mapa).get(chave)
                && !p.renovando
                && !p.velha
            {
                return Some(p.valor.clone());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        None
    }

    /// O valor pronto da chave, ou `None` enquanto ele é lido (o trabalho é lançado na primeira chamada).
    pub fn obter(&self, ctx: &egui::Context, chave: K, trabalho: impl FnOnce() -> V + Send + 'static) -> Option<V> {
        {
            let mut mapa = travar(&self.mapa);
            match mapa.get(&chave) {
                Some(Casa::Pronta(p)) => return Some(p.valor.clone()),
                Some(Casa::Lendo) => return None,
                None => {}
            }
            mapa.insert(chave.clone(), Casa::Lendo);
        }
        #[cfg(test)]
        let para_esperar = chave.clone();
        self.lancar(ctx, chave, trabalho);
        #[cfg(test)]
        if let Some(v) = self.esperar_em_teste(&para_esperar) {
            return Some(v);
        }
        None
    }

    /// Como `obter`, mas o valor pronto com mais de `idade` (ou marcado com `envelhecer`) é devolvido na hora e relido
    /// em segundo plano: a lista de uma pasta mostra o que o agente criou sem nenhum `stat` no quadro.
    pub fn obter_renovando(&self, ctx: &egui::Context, chave: K, idade: Duration, trabalho: impl FnOnce() -> V + Send + 'static) -> Option<V> {
        let antigo = {
            let mut mapa = travar(&self.mapa);
            match mapa.get_mut(&chave) {
                Some(Casa::Pronta(p)) => {
                    if p.renovando || (!p.velha && p.quando.elapsed() < idade) {
                        return Some(p.valor.clone());
                    }
                    p.renovando = true;
                    Some(p.valor.clone())
                }
                _ => None,
            }
        };
        let Some(antigo) = antigo else { return self.obter(ctx, chave, trabalho) };
        #[cfg(test)]
        let para_esperar = chave.clone();
        self.lancar(ctx, chave, trabalho);
        #[cfg(test)]
        if let Some(v) = self.esperar_em_teste(&para_esperar) {
            return Some(v);
        }
        Some(antigo)
    }

    /// Só olha: o valor pronto, sem lançar nada.
    pub fn pronto(&self, chave: &K) -> Option<V> {
        match travar(&self.mapa).get(chave) {
            Some(Casa::Pronta(p)) => Some(p.valor.clone()),
            _ => None,
        }
    }

    /// Tira o valor pronto do cache (e o devolve): para resultados de uso único, como o arquivo recém-aberto.
    pub fn tirar(&self, chave: &K) -> Option<V> {
        let mut mapa = travar(&self.mapa);
        match mapa.remove(chave) {
            Some(Casa::Pronta(p)) => Some(p.valor),
            Some(Casa::Lendo) => {
                mapa.insert(chave.clone(), Casa::Lendo);
                None
            }
            None => None,
        }
    }

    /// Põe um valor já conhecido (por exemplo, o que acabou de ser gravado) no lugar do lido.
    pub fn definir(&self, chave: K, valor: V) {
        travar(&self.mapa).insert(chave, Casa::Pronta(Pronta { valor, quando: Instant::now(), renovando: false, velha: false }));
    }

    /// Esquece as chaves que casam: a próxima `obter` lê de novo e a tela mostra "Carregando…" por um instante.
    pub fn invalidar(&self, casa: impl Fn(&K) -> bool) {
        travar(&self.mapa).retain(|k, c| !(casa(k) && matches!(c, Casa::Pronta(_))));
    }

    /// Marca as chaves que casam como possivelmente velhas: o valor atual continua na tela e `obter_renovando` o relê.
    pub fn envelhecer(&self, casa: impl Fn(&K) -> bool) {
        for (k, c) in travar(&self.mapa).iter_mut() {
            if let Casa::Pronta(p) = c
                && casa(k)
            {
                p.velha = true;
            }
        }
    }

    pub fn limpar(&self) {
        self.invalidar(|_| true);
    }

    /// A thread do último trabalho que rodou.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn thread_do_trabalho(&self) -> Option<std::thread::ThreadId> {
        *travar(&self.trabalhador)
    }

    /// Quantos trabalhos foram lançados (para os testes provarem que o quadro não relê).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn lancadas(&self) -> usize {
        self.lancadas.load(Ordering::SeqCst)
    }
}

/// Atraso de digitação: só deixa passar a consulta quando ela ficou parada por `espera`. Guarda o último valor visto.
#[derive(Default, Clone)]
pub struct Atraso {
    ultimo: Option<(String, Instant)>,
}

impl Atraso {
    /// `true` quando `valor` já ficou parado por `espera`. Enquanto não, agenda um novo quadro para daqui a pouco.
    pub fn assentou(&mut self, ctx: &egui::Context, valor: &str, espera: Duration) -> bool {
        let agora = Instant::now();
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

/// Só nos testes: anota que o disco foi lido para `tipo` e `chave` (os testes contam quantas leituras o quadro fez).
#[cfg(test)]
static LEITURAS: Mutex<Vec<(&'static str, String)>> = Mutex::new(Vec::new());

#[cfg(test)]
pub fn registrar_leitura(tipo: &'static str, chave: &str) {
    travar(&LEITURAS).push((tipo, chave.to_owned()));
}

#[cfg(not(test))]
#[inline(always)]
pub fn registrar_leitura(_tipo: &'static str, _chave: &str) {}

/// Só nos testes: quantas leituras de `tipo` tiveram uma chave que contém `trecho`.
#[cfg(test)]
pub fn leituras_registradas(tipo: &str, trecho: &str) -> usize {
    travar(&LEITURAS).iter().filter(|(t, k)| *t == tipo && k.contains(trecho)).count()
}

/// `lock()` que não derruba o app: se outra thread deu pânico segurando o cadeado, usa o valor que ficou.
pub fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    travar(m)
}

/// `try_lock()` para o quadro: `None` se alguém está segurando agora (a janela não espera; tenta no próximo quadro).
/// Cadeado envenenado conta como livre, com o valor que ficou.
pub fn tentar<T>(m: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match m.try_lock() {
        Ok(g) => Some(g),
        Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

/// Roda `trabalho` numa thread e espera no máximo `prazo` pelo resultado. Passou do prazo: `None` e o quadro segue (o
/// resultado tardio é descartado). Serve para o que precisa de resposta no mesmo quadro, como o Ctrl+V do compositor
/// (área de transferência e `is_file` em caminho de rede): o pior caso deixa de ser a janela congelada.
pub fn com_prazo<T: Send + 'static>(prazo: Duration, trabalho: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(trabalho());
    });
    rx.recv_timeout(prazo).ok()
}

/// `caminho.is_file()` sem tocar o disco no quadro: a resposta vem do cache em segundo plano (renovada a cada segundo).
pub(in crate::desktop) fn arquivo_existe(ctx: &egui::Context, caminho: &std::path::Path) -> bool {
    #[cfg(test)]
    if !assincrono_neste_teste() {
        return caminho.is_file();
    }
    static C: std::sync::OnceLock<CargaBg<std::path::PathBuf, bool>> = std::sync::OnceLock::new();
    let p = caminho.to_path_buf();
    C.get_or_init(Default::default).obter_renovando(ctx, caminho.to_path_buf(), Duration::from_secs(1), move || p.is_file()).unwrap_or(false)
}

/// A lista de arquivos da paleta no modo `/` (por pasta), guardada enquanto a paleta está aberta.
pub(in crate::desktop) fn paleta_arquivos() -> &'static CargaBg<String, Vec<String>> {
    static C: std::sync::OnceLock<CargaBg<String, Vec<String>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

/// As linhas achadas pela paleta no modo `?` (por pasta e texto).
pub(in crate::desktop) fn paleta_conteudo() -> &'static CargaBg<(String, String), Vec<crate::t3::navegacao::ContentHit>> {
    static C: std::sync::OnceLock<CargaBg<(String, String), Vec<crate::t3::navegacao::ContentHit>>> = std::sync::OnceLock::new();
    C.get_or_init(Default::default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obter_nao_le_na_thread_que_chamou_e_o_resultado_chega_depois() {
        modo_assincrono_neste_teste();
        let carga: CargaBg<u32, std::thread::ThreadId> = CargaBg::default();
        let ctx = egui::Context::default();
        let (liberar, espera) = std::sync::mpsc::channel::<()>();
        let primeiro = carga.obter(&ctx, 1, move || {
            let _ = espera.recv_timeout(Duration::from_secs(20));
            std::thread::current().id()
        });
        assert!(primeiro.is_none(), "o resultado não existe antes de o trabalho acabar");
        assert!(carga.obter(&ctx, 1, || unreachable!("já está lendo")).is_none());
        liberar.send(()).unwrap();
        let fim = Instant::now() + Duration::from_secs(20);
        let id = loop {
            if let Some(id) = carga.obter(&ctx, 1, || unreachable!("não relê")) {
                break id;
            }
            assert!(Instant::now() < fim, "o trabalho nunca terminou");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_ne!(id, std::thread::current().id(), "o trabalho rodou em outra thread");
        assert_eq!(carga.lancadas(), 1);
    }

    #[test]
    fn invalidar_faz_ler_de_novo_e_envelhecer_mantem_o_valor_antigo_na_tela() {
        let carga: CargaBg<u32, u32> = CargaBg::default();
        let ctx = egui::Context::default();
        assert_eq!(carga.obter(&ctx, 1, || 7), Some(7));
        carga.invalidar(|k| *k == 1);
        assert_eq!(carga.obter(&ctx, 1, || 99), Some(99));
        assert_eq!(carga.lancadas(), 2);
        // Envelhecida: devolve o que já tinha até a releitura chegar (modo assíncrono) e relê uma única vez.
        modo_assincrono_neste_teste();
        carga.envelhecer(|_| true);
        let (liberar, espera) = std::sync::mpsc::channel::<()>();
        assert_eq!(carga.obter_renovando(&ctx, 1, Duration::from_secs(3600), move || { let _ = espera.recv_timeout(Duration::from_secs(20)); 5 }), Some(99), "o antigo continua na tela");
        assert_eq!(carga.obter_renovando(&ctx, 1, Duration::from_secs(3600), || unreachable!("já está renovando")), Some(99));
        liberar.send(()).unwrap();
        let fim = Instant::now() + Duration::from_secs(20);
        while carga.pronto(&1) != Some(5) {
            assert!(Instant::now() < fim);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(carga.lancadas(), 3);
    }
}
