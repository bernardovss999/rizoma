//! Primitivas de concorrência do T3 com threads do std (o T3 usa fibras do Effect):
//! - `packages/shared/src/KeyedLock.ts` (trava por chave, não reentrante; `KeyedRunner` roda na ordem por chave);
//! - `packages/shared/src/DrainableWorker.ts` (fila com `drain`; item que falha é registrado e pulado);
//! - `packages/shared/src/KeyedCoalescingWorker.ts` (último valor por chave, mesclado enquanto a chave está ocupada).

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

type Tarefa = Box<dyn FnOnce() + Send + 'static>;

/// Trava por chave. Não é reentrante: pegar a mesma chave já segurando trava a thread.
pub struct KeyedLock<K> {
    travas: Mutex<HashMap<K, (Arc<Mutex<()>>, usize)>>,
}

impl<K: Eq + Hash + Clone> Default for KeyedLock<K> {
    fn default() -> Self {
        Self { travas: Mutex::new(HashMap::new()) }
    }
}

impl<K: Eq + Hash + Clone> KeyedLock<K> {
    pub fn with_lock<R>(&self, chave: K, f: impl FnOnce() -> R) -> R {
        let trava = {
            let mut m = self.travas.lock().unwrap();
            let e = m.entry(chave.clone()).or_insert_with(|| (Arc::new(Mutex::new(())), 0));
            e.1 += 1;
            e.0.clone()
        };
        let resultado = {
            let _g = trava.lock().unwrap_or_else(|e| e.into_inner());
            catch_unwind(AssertUnwindSafe(f))
        };
        {
            let mut m = self.travas.lock().unwrap();
            if let Some(e) = m.get_mut(&chave) {
                if e.1 == 1 {
                    m.remove(&chave);
                } else {
                    e.1 -= 1;
                }
            }
        }
        match resultado {
            Ok(r) => r,
            Err(p) => std::panic::resume_unwind(p),
        }
    }

    /// Chaves com alguém segurando ou esperando.
    pub fn active_keys(&self) -> Vec<K> {
        self.travas.lock().unwrap().keys().cloned().collect()
    }
}

/// `KeyedRunner`: cada tarefa roda depois de todas as anteriores da mesma chave; chaves diferentes
/// não esperam umas pelas outras.
pub struct KeyedRunner<K> {
    filas: Arc<Mutex<HashMap<K, VecDeque<Tarefa>>>>,
}

impl<K: Eq + Hash + Clone + Send + 'static> Default for KeyedRunner<K> {
    fn default() -> Self {
        Self { filas: Arc::new(Mutex::new(HashMap::new())) }
    }
}

impl<K: Eq + Hash + Clone + Send + 'static> KeyedRunner<K> {
    pub fn run(&self, chave: K, tarefa: impl FnOnce() + Send + 'static) {
        let mut filas = self.filas.lock().unwrap();
        if let Some(fila) = filas.get_mut(&chave) {
            fila.push_back(Box::new(tarefa));
            return;
        }
        filas.insert(chave.clone(), VecDeque::new());
        drop(filas);
        let filas = self.filas.clone();
        thread::spawn(move || {
            let mut proxima: Option<Tarefa> = Some(Box::new(tarefa));
            while let Some(t) = proxima.take() {
                let _ = catch_unwind(AssertUnwindSafe(t));
                let mut m = filas.lock().unwrap();
                match m.get_mut(&chave).and_then(VecDeque::pop_front) {
                    Some(n) => proxima = Some(n),
                    None => {
                        m.remove(&chave);
                    }
                }
            }
        });
    }
}

struct EstadoTrabalhador<A> {
    fila: VecDeque<A>,
    pendentes: usize,
    encerrado: bool,
}

/// Fila com um trabalhador. `drain` espera os itens já enfileirados; um item que entra em pânico é
/// registrado e pulado. Ao soltar, os itens na fila são descartados.
pub struct DrainableWorker<A: Send + 'static> {
    estado: Arc<(Mutex<EstadoTrabalhador<A>>, Condvar)>,
    pub falhas: Arc<Mutex<Vec<String>>>,
}

impl<A: Send + 'static> DrainableWorker<A> {
    pub fn new(processar: impl Fn(A) + Send + 'static) -> Self {
        let estado = Arc::new((Mutex::new(EstadoTrabalhador { fila: VecDeque::new(), pendentes: 0, encerrado: false }), Condvar::new()));
        let falhas = Arc::new(Mutex::new(Vec::new()));
        let (e2, f2) = (estado.clone(), falhas.clone());
        thread::spawn(move || loop {
            let item = {
                let (m, cv) = &*e2;
                let mut s = m.lock().unwrap();
                loop {
                    if s.encerrado {
                        return;
                    }
                    if let Some(i) = s.fila.pop_front() {
                        break i;
                    }
                    s = cv.wait(s).unwrap();
                }
            };
            if let Err(p) = catch_unwind(AssertUnwindSafe(|| processar(item))) {
                let msg = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
                f2.lock().unwrap().push(format!("DrainableWorker item failed: {msg}"));
            }
            let (m, cv) = &*e2;
            m.lock().unwrap().pendentes -= 1;
            cv.notify_all();
        });
        Self { estado, falhas }
    }

    /// Enfileira; devolve `false` depois de encerrado.
    pub fn enqueue(&self, item: A) -> bool {
        let (m, cv) = &*self.estado;
        let mut s = m.lock().unwrap();
        if s.encerrado {
            return false;
        }
        s.fila.push_back(item);
        s.pendentes += 1;
        cv.notify_all();
        true
    }

    pub fn drain(&self) {
        let (m, cv) = &*self.estado;
        let mut s = m.lock().unwrap();
        while s.pendentes > 0 {
            s = cv.wait(s).unwrap();
        }
    }
}

impl<A: Send + 'static> Drop for DrainableWorker<A> {
    fn drop(&mut self) {
        let (m, cv) = &*self.estado;
        let mut s = m.lock().unwrap();
        let descartados = s.fila.len();
        s.fila.clear();
        s.pendentes -= descartados;
        s.encerrado = true;
        cv.notify_all();
    }
}

struct EstadoCoalescente<K, V> {
    ultimo: HashMap<K, V>,
    na_fila: HashSet<K>,
    ativas: HashSet<K>,
    fila: VecDeque<K>,
    encerrado: bool,
}

/// Guarda o último valor por chave (mesclado com `merge`) e processa uma vez por chave de cada vez.
pub struct KeyedCoalescingWorker<K: Send + 'static, V: Send + 'static> {
    estado: Arc<(Mutex<EstadoCoalescente<K, V>>, Condvar)>,
    merge: Arc<dyn Fn(V, V) -> V + Send + Sync>,
}

impl<K: Eq + Hash + Clone + Send + 'static, V: Send + 'static> KeyedCoalescingWorker<K, V> {
    pub fn new(merge: impl Fn(V, V) -> V + Send + Sync + 'static, processar: impl Fn(K, V) + Send + 'static) -> Self {
        let estado = Arc::new((
            Mutex::new(EstadoCoalescente::<K, V> { ultimo: HashMap::new(), na_fila: HashSet::new(), ativas: HashSet::new(), fila: VecDeque::new(), encerrado: false }),
            Condvar::new(),
        ));
        let e2 = estado.clone();
        thread::spawn(move || loop {
            let item = {
                let (m, cv) = &*e2;
                let mut s = m.lock().unwrap();
                loop {
                    if s.encerrado {
                        return;
                    }
                    if let Some(k) = s.fila.pop_front() {
                        s.na_fila.remove(&k);
                        if let Some(v) = s.ultimo.remove(&k) {
                            s.ativas.insert(k.clone());
                            break (k, v);
                        }
                        cv.notify_all();
                        continue;
                    }
                    s = cv.wait(s).unwrap();
                }
            };
            let chave = item.0.clone();
            let _ = catch_unwind(AssertUnwindSafe(|| processar(item.0, item.1)));
            let (m, cv) = &*e2;
            let mut s = m.lock().unwrap();
            s.ativas.remove(&chave);
            if s.ultimo.contains_key(&chave) && !s.na_fila.contains(&chave) {
                s.na_fila.insert(chave.clone());
                s.fila.push_back(chave);
            }
            cv.notify_all();
        });
        Self { estado, merge: Arc::new(merge) }
    }

    pub fn enqueue(&self, chave: K, valor: V) {
        let (m, cv) = &*self.estado;
        let mut s = m.lock().unwrap();
        let novo = match s.ultimo.remove(&chave) {
            Some(atual) => (self.merge)(atual, valor),
            None => valor,
        };
        s.ultimo.insert(chave.clone(), novo);
        if !s.na_fila.contains(&chave) && !s.ativas.contains(&chave) {
            s.na_fila.insert(chave.clone());
            s.fila.push_back(chave);
        }
        cv.notify_all();
    }

    /// Espera a chave não ter valor pendente, nem estar na fila, nem em processamento.
    pub fn drain_key(&self, chave: &K) {
        let (m, cv) = &*self.estado;
        let mut s = m.lock().unwrap();
        while s.ultimo.contains_key(chave) || s.na_fila.contains(chave) || s.ativas.contains(chave) {
            s = cv.wait(s).unwrap();
        }
    }
}

impl<K: Send + 'static, V: Send + 'static> Drop for KeyedCoalescingWorker<K, V> {
    fn drop(&mut self) {
        let (m, cv) = &*self.estado;
        m.lock().unwrap().encerrado = true;
        cv.notify_all();
    }
}
