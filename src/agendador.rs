//! O relógio único das tarefas que vencem: cada fonte registra o seu trabalho e o relógio confere todas a cada
//! poucos segundos, sem servidor. Uma fonte lenta não se sobrepõe a ela mesma nem segura as outras; uma fonte que
//! entra em pânico não derruba as demais; nada roda antes da ativação (a recuperação da abertura).
//!
//! `DueHint` lembra quando a fonte terá trabalho, para que a conferência ociosa não releia o disco.
//!
//! Portions adapted from t3code, Copyright (c) 2026 T3 Tools Inc., MIT —
//! `apps/server/src/scheduling/Scheduler.ts` e `apps/server/src/scheduling/DueHint.ts`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::Duration;

/// O intervalo do T3 entre as conferências.
pub const PERIODO: Duration = Duration::from_secs(5);

/// Teto de confiança no aviso: mesmo sem invalidação, a fonte volta a ler depois de 10 minutos.
pub const DUE_HINT_MAX_AGE_MS: i64 = 10 * 60 * 1_000;

/// Sinal de cancelamento entregue ao trabalho: liga quando o registro da fonte é desfeito.
#[derive(Clone, Default)]
pub struct Cancelado(Arc<AtomicBool>);

impl Cancelado {
    pub fn sim(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

type Trabalho = Arc<dyn Fn(&Cancelado) + Send + Sync>;

struct Fonte {
    id: u64,
    nome: String,
    trabalho: Trabalho,
    ocupada: Arc<AtomicBool>,
    cancelado: Cancelado,
}

struct Interno {
    fontes: Mutex<Vec<Fonte>>,
    ativo: Mutex<bool>,
    acordar: Condvar,
    proximo: AtomicU64,
    falhas: AtomicU64,
}

/// O relógio das fontes. `tick` é público para os testes conferirem sem esperar.
#[derive(Clone)]
pub struct Agendador {
    interno: Arc<Interno>,
}

/// Mantém a fonte registrada; ao ser solto, tira a fonte do relógio e cancela o trabalho em andamento.
pub struct Registro {
    id: u64,
    interno: Weak<Interno>,
    cancelado: Cancelado,
}

impl Registro {
    /// A fonte vive enquanto o app viver.
    pub fn manter(self) {
        std::mem::forget(self);
    }
}

impl Drop for Registro {
    fn drop(&mut self) {
        self.cancelado.0.store(true, Ordering::SeqCst);
        if let Some(interno) = self.interno.upgrade() {
            interno.fontes.lock().unwrap_or_else(|e| e.into_inner()).retain(|f| f.id != self.id);
        }
    }
}

impl Agendador {
    /// Já ativo: o trabalho roda desde o registro.
    pub fn novo() -> Self {
        let agendador = Self::parado();
        agendador.ativar();
        agendador
    }

    /// Segura o trabalho até `ativar` (a recuperação da abertura cancelaria execuções começadas antes dela).
    pub fn parado() -> Self {
        Self {
            interno: Arc::new(Interno {
                fontes: Mutex::new(Vec::new()),
                ativo: Mutex::new(false),
                acordar: Condvar::new(),
                proximo: AtomicU64::new(1),
                falhas: AtomicU64::new(0),
            }),
        }
    }

    pub fn ativar(&self) {
        let mut ativo = self.interno.ativo.lock().unwrap_or_else(|e| e.into_inner());
        if *ativo {
            return;
        }
        *ativo = true;
        drop(ativo);
        self.interno.acordar.notify_all();
        self.tick();
    }

    pub fn ativo(&self) -> bool {
        *self.interno.ativo.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Quantas execuções terminaram em pânico (cada uma é registrada e as outras fontes seguem).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn falhas(&self) -> u64 {
        self.interno.falhas.load(Ordering::SeqCst)
    }

    /// Quantas fontes estão rodando agora (os testes esperam por isso em vez de dormir um tempo fixo).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn ocupadas(&self) -> usize {
        self.interno.fontes.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|f| f.ocupada.load(Ordering::SeqCst)).count()
    }

    /// Registra a fonte e roda a primeira vez já (ou na ativação).
    pub fn register(&self, nome: &str, trabalho: impl Fn(&Cancelado) + Send + Sync + 'static) -> Registro {
        let id = self.interno.proximo.fetch_add(1, Ordering::SeqCst);
        let cancelado = Cancelado::default();
        let fonte = Fonte { id, nome: nome.to_owned(), trabalho: Arc::new(trabalho), ocupada: Arc::new(AtomicBool::new(false)), cancelado: cancelado.clone() };
        let primeira = self.ativo().then(|| clonar(&fonte));
        self.interno.fontes.lock().unwrap_or_else(|e| e.into_inner()).push(fonte);
        if let Some(fonte) = primeira {
            disparar(&self.interno, fonte);
        }
        Registro { id, interno: Arc::downgrade(&self.interno), cancelado }
    }

    /// Uma conferência: cada fonte livre roda numa thread própria; a ocupada é pulada.
    pub fn tick(&self) {
        if !self.ativo() {
            return;
        }
        let fontes: Vec<Fonte> = self.interno.fontes.lock().unwrap_or_else(|e| e.into_inner()).iter().map(clonar).collect();
        for fonte in fontes {
            disparar(&self.interno, fonte);
        }
    }

    /// O relógio em segundo plano: espera a ativação, depois confere a cada `periodo`. Termina quando o
    /// agendador é solto.
    pub fn iniciar_relogio(&self, periodo: Duration) {
        let fraco = Arc::downgrade(&self.interno);
        let _ = std::thread::Builder::new().name("agendador".into()).spawn(move || {
            loop {
                let Some(interno) = fraco.upgrade() else { return };
                {
                    let mut ativo = interno.ativo.lock().unwrap_or_else(|e| e.into_inner());
                    while !*ativo {
                        let (guarda, _) = interno.acordar.wait_timeout(ativo, periodo).unwrap_or_else(|e| e.into_inner());
                        ativo = guarda;
                    }
                }
                drop(interno);
                std::thread::sleep(periodo);
                let Some(interno) = fraco.upgrade() else { return };
                Agendador { interno }.tick();
            }
        });
    }
}

fn clonar(fonte: &Fonte) -> Fonte {
    Fonte { id: fonte.id, nome: fonte.nome.clone(), trabalho: fonte.trabalho.clone(), ocupada: fonte.ocupada.clone(), cancelado: fonte.cancelado.clone() }
}

fn disparar(interno: &Arc<Interno>, fonte: Fonte) {
    if fonte.cancelado.sim() || fonte.ocupada.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    let fraco = Arc::downgrade(interno);
    let nome = fonte.nome.clone();
    let rodou = std::thread::Builder::new().name(format!("agendador-{nome}")).spawn(move || {
        let resultado = catch_unwind(AssertUnwindSafe(|| (fonte.trabalho)(&fonte.cancelado)));
        if resultado.is_err() {
            eprintln!("agendador: a fonte {} falhou", fonte.nome);
            if let Some(interno) = fraco.upgrade() {
                interno.falhas.fetch_add(1, Ordering::SeqCst);
            }
        }
        fonte.ocupada.store(false, Ordering::SeqCst);
    });
    if rodou.is_err() {
        eprintln!("agendador: não consegui abrir a thread de {nome}");
    }
}

/// Lembra quando a fonte terá trabalho, para pular a leitura nas conferências ociosas. `invalidate` depois de
/// toda escrita que possa adiantar trabalho; a conferência só grava o aviso se nenhuma escrita veio depois da
/// `version` que ela leu.
#[derive(Default)]
pub struct DueHint {
    estado: Mutex<(u64, Option<(i64, i64)>)>,
}

impl DueHint {
    pub fn invalidate(&self) {
        let mut estado = self.estado.lock().unwrap_or_else(|e| e.into_inner());
        estado.0 += 1;
        estado.1 = None;
    }

    pub fn version(&self) -> u64 {
        self.estado.lock().unwrap_or_else(|e| e.into_inner()).0
    }

    pub fn is_idle(&self, now_ms: i64) -> bool {
        let estado = self.estado.lock().unwrap_or_else(|e| e.into_inner());
        estado.1.is_some_and(|(due, checked)| due > now_ms && now_ms - checked < DUE_HINT_MAX_AGE_MS)
    }

    pub fn record(&self, read_version: u64, due_at_ms: i64, now_ms: i64) {
        let mut estado = self.estado.lock().unwrap_or_else(|e| e.into_inner());
        if estado.0 == read_version {
            estado.1 = Some((due_at_ms, now_ms));
        }
    }
}

/// O relógio do app (um só, ativo desde a abertura).
pub fn global() -> &'static Agendador {
    static GLOBAL: OnceLock<Agendador> = OnceLock::new();
    GLOBAL.get_or_init(|| {
        let agendador = Agendador::novo();
        agendador.iniciar_relogio(PERIODO);
        agendador
    })
}

/// O carimbo do que pode adiantar trabalho na agenda: a data do arquivo e o tamanho dos pendentes do Windows.
fn carimbo_da_agenda(dir: &Path) -> (Option<std::time::SystemTime>, u64) {
    let arquivo = std::fs::metadata(dir.join(crate::agenda::FILE)).and_then(|m| m.modified()).ok();
    let pendentes = std::fs::metadata(dir.join(crate::agenda::PENDING)).map(|m| m.len() + 1).unwrap_or(0);
    (arquivo, pendentes)
}

/// A fonte da agenda: confere o que venceu e entrega cada disparo; com o aviso válido e nada escrito desde a
/// última leitura, não toca no arquivo.
pub fn fonte_da_agenda(
    dir: PathBuf,
    offset_secs: i64,
    agora: impl Fn() -> i64 + Send + Sync + 'static,
    entregar: impl Fn(crate::agenda::Disparo) + Send + Sync + 'static,
) -> impl Fn(&Cancelado) + Send + Sync + 'static {
    fonte_da_agenda_no_fuso(dir, move |_| offset_secs, agora, entregar)
}

/// Como [`fonte_da_agenda`], com o fuso de cada conferência (`fuso(agora) -> segundos`): o horário de verão que
/// começa ou termina com o app aberto muda os horários fixos na hora certa, como o relógio local do T3.
pub fn fonte_da_agenda_no_fuso(
    dir: PathBuf,
    fuso: impl Fn(i64) -> i64 + Send + Sync + 'static,
    agora: impl Fn() -> i64 + Send + Sync + 'static,
    entregar: impl Fn(crate::agenda::Disparo) + Send + Sync + 'static,
) -> impl Fn(&Cancelado) + Send + Sync + 'static {
    let hint = DueHint::default();
    let visto = Mutex::new(None);
    move |_cancelado: &Cancelado| {
        let carimbo = carimbo_da_agenda(&dir);
        {
            let mut visto = visto.lock().unwrap_or_else(|e| e.into_inner());
            if visto.as_ref() != Some(&carimbo) {
                *visto = Some(carimbo);
                hint.invalidate();
            }
        }
        let now = agora();
        if hint.is_idle(now) {
            return;
        }
        let offset_secs = fuso(now);
        let versao = hint.version();
        for disparo in crate::agenda::collect_runs(&dir, now, offset_secs) {
            entregar(disparo);
        }
        // Se a conferência acima escreveu, o carimbo muda e a próxima conferência relê uma vez.
        let proxima = crate::agenda::load(&dir.join(crate::agenda::FILE))
            .iter()
            .filter(|a| a.enabled)
            .filter_map(|a| a.next_run(now, offset_secs))
            .min()
            .unwrap_or(now + DUE_HINT_MAX_AGE_MS);
        hint.record(versao, proxima, now);
    }
}
