//! v0.1.0, o vigia da janela. Em 19/11/2026 o Windows fechou o Rizoma por "parar de responder" (AppHang) e não ficou
//! rastro: o app roda sem console, então nem um pânico deixa mensagem. O vigia resolve os dois casos:
//! - **Travamento:** cada quadro avisa quando começa e termina, e cada etapa do quadro diz o seu nome. Uma thread
//!   própria confere a cada 250 ms; se o quadro passa do limite (2 s), grava em `travamentos.log` a etapa em curso.
//!   Quando o quadro enfim termina, grava quanto durou. Assim o próximo travamento já vem com o lugar exato.
//! - **Pânico:** o gancho grava mensagem, local e backtrace em `falhas.log` antes de o processo cair.
//!
//! Na abertura seguinte, [`last_incident`] devolve o último registro para o app avisar a pessoa.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const HANG_LOG: &str = "travamentos.log";
pub const PANIC_LOG: &str = "falhas.log";

/// Um vigia: relógio do quadro atual e a etapa em curso. O app usa o global [`global`]; os testes criam o seu.
pub struct Vigia {
    origin: Instant,
    /// Milissegundos desde `origin` em que o quadro atual começou.
    frame_start: AtomicU64,
    in_frame: AtomicBool,
    /// Já registrou este quadro como travado (para escrever uma vez só, e a duração no fim).
    reported: AtomicBool,
    stage: Mutex<&'static str>,
    limit: Duration,
    dir: PathBuf,
}

static GLOBAL: OnceLock<&'static Vigia> = OnceLock::new();

impl Vigia {
    pub fn new(dir: &Path, limit: Duration) -> Self {
        Self {
            origin: Instant::now(),
            frame_start: AtomicU64::new(0),
            in_frame: AtomicBool::new(false),
            reported: AtomicBool::new(false),
            stage: Mutex::new("abertura"),
            limit,
            dir: dir.to_path_buf(),
        }
    }

    fn now_ms(&self) -> u64 {
        self.origin.elapsed().as_millis() as u64
    }

    pub fn frame_begin(&self) {
        self.frame_start.store(self.now_ms(), Ordering::SeqCst);
        self.reported.store(false, Ordering::SeqCst);
        self.set_stage("quadro");
        self.in_frame.store(true, Ordering::SeqCst);
    }

    pub fn frame_end(&self) {
        self.in_frame.store(false, Ordering::SeqCst);
        if self.reported.swap(false, Ordering::SeqCst) {
            let took = self.now_ms().saturating_sub(self.frame_start.load(Ordering::SeqCst));
            let stage = self.stage_name();
            self.append(HANG_LOG, &format!("{} fim do travamento: a janela voltou depois de {:.1} s (última etapa: {stage})", stamp(), took as f64 / 1000.0));
        }
    }

    pub fn set_stage(&self, name: &'static str) {
        if let Ok(mut s) = self.stage.lock() {
            *s = name;
        }
    }

    pub fn stage_name(&self) -> &'static str {
        self.stage.lock().map(|s| *s).unwrap_or("?")
    }

    /// Uma conferência: registra se o quadro atual passou do limite. Devolve `true` quando registrou agora.
    pub fn check(&self) -> bool {
        if !self.in_frame.load(Ordering::SeqCst) || self.reported.load(Ordering::SeqCst) {
            return false;
        }
        let took = self.now_ms().saturating_sub(self.frame_start.load(Ordering::SeqCst));
        if took < self.limit.as_millis() as u64 {
            return false;
        }
        self.reported.store(true, Ordering::SeqCst);
        let stage = self.stage_name();
        self.append(HANG_LOG, &format!("{} TRAVOU: a janela está parada há {:.1} s na etapa \"{stage}\"", stamp(), took as f64 / 1000.0));
        true
    }

    fn append(&self, file: &str, line: &str) {
        let _ = std::fs::create_dir_all(&self.dir);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(self.dir.join(file)) {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Liga o vigia global e o gancho de pânico. Chamar uma vez, antes de abrir a janela.
pub fn install(dir: &Path) {
    let vigia: &'static Vigia = Box::leak(Box::new(Vigia::new(dir, Duration::from_secs(2))));
    if GLOBAL.set(vigia).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("vigia".into()).spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(250));
            vigia.check();
        }
    });
    let panic_dir = dir.to_path_buf();
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current().name().unwrap_or("sem nome").to_owned();
        let stage = global().map(|v| v.stage_name()).unwrap_or("?");
        let backtrace = std::backtrace::Backtrace::force_capture();
        let text = format!("{} PÂNICO na thread \"{thread}\" (etapa da janela: {stage}): {info}\n{backtrace}\n", stamp());
        let _ = std::fs::create_dir_all(&panic_dir);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(panic_dir.join(PANIC_LOG)) {
            let _ = f.write_all(text.as_bytes());
        }
        default(info);
    }));
}

pub fn global() -> Option<&'static Vigia> {
    GLOBAL.get().copied()
}

/// Marca a etapa em curso no vigia global (sem efeito se o vigia não foi ligado, como nos testes).
pub fn stage(name: &'static str) {
    if let Some(v) = global() {
        v.set_stage(name);
    }
}

pub fn frame_begin() {
    if let Some(v) = global() {
        v.frame_begin();
    }
}

pub fn frame_end() {
    if let Some(v) = global() {
        v.frame_end();
    }
}

/// O último incidente (travamento ou pânico) registrado depois de `since_ms` (época Unix em ms), para avisar na abertura.
pub fn last_incident(dir: &Path, since_ms: u128) -> Option<String> {
    let mut best: Option<(u128, String)> = None;
    for file in [HANG_LOG, PANIC_LOG] {
        let path = dir.join(file);
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        if modified <= since_ms {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let line = text.lines().rev().find(|l| l.contains("TRAVOU") || l.contains("PÂNICO")).map(|l| l.chars().take(220).collect::<String>());
        if let Some(line) = line
            && best.as_ref().is_none_or(|(m, _)| modified > *m)
        {
            best = Some((modified, line));
        }
    }
    best.map(|(_, l)| l)
}

/// Na abertura: o incidente que a pessoa ainda não viu, em frase curta e com o arquivo de registro à parte
/// (o rodapé mostra a frase elidida e um botão que abre o arquivo). Marca como visto.
pub fn unseen_incident_parts(dir: &Path) -> Option<(String, PathBuf)> {
    let seen = dir.join("vigia-visto");
    let since = std::fs::metadata(&seen)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let line = last_incident(dir, since)?;
    let _ = std::fs::write(&seen, line.as_bytes());
    let kind = if line.contains("PÂNICO") { "caiu por um erro interno" } else { "travou" };
    let file = if line.contains("PÂNICO") { PANIC_LOG } else { HANG_LOG };
    Some((format!("Da última vez o Rizoma {kind}."), dir.join(file)))
}

/// Como `unseen_incident_parts`, numa frase só (com o caminho do registro).
pub fn unseen_incident(dir: &Path) -> Option<String> {
    unseen_incident_parts(dir).map(|(text, log)| format!("{text} Detalhes em {}", log.display()))
}

fn stamp() -> String {
    crate::local::now_stamp()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rizoma-vigia-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn quadro_lento_fica_registrado_com_a_etapa_e_a_duracao() {
        let dir = temp("lento");
        let v = Vigia::new(&dir, Duration::from_millis(80));
        v.frame_begin();
        v.set_stage("leitura de nota no Drive");
        assert!(!v.check(), "antes do limite não registra");
        std::thread::sleep(Duration::from_millis(120));
        assert!(v.check(), "passou do limite: registra");
        assert!(!v.check(), "registra uma vez por quadro");
        v.frame_end();
        let log = std::fs::read_to_string(dir.join(HANG_LOG)).unwrap();
        assert!(log.contains("TRAVOU") && log.contains("leitura de nota no Drive"), "{log}");
        assert!(log.contains("fim do travamento"), "{log}");
        assert!(last_incident(&dir, 0).unwrap().contains("leitura de nota no Drive"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn aviso_de_travamento_aparece_uma_vez_na_abertura() {
        let dir = temp("aviso");
        let v = Vigia::new(&dir, Duration::from_millis(20));
        v.frame_begin();
        v.set_stage("poll_runs");
        std::thread::sleep(Duration::from_millis(40));
        v.check();
        v.frame_end();
        let first = unseen_incident(&dir).expect("primeira abertura avisa");
        assert!(first.contains("travou") && first.contains(HANG_LOG), "{first}");
        assert!(unseen_incident(&dir).is_none(), "a segunda abertura não repete o aviso");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quadro_rapido_nao_escreve_nada() {
        let dir = temp("rapido");
        let v = Vigia::new(&dir, Duration::from_millis(500));
        for _ in 0..5 {
            v.frame_begin();
            v.set_stage("compositor");
            v.check();
            v.frame_end();
        }
        assert!(!dir.join(HANG_LOG).exists());
        assert!(last_incident(&dir, 0).is_none());
    }

    #[test]
    fn fora_do_quadro_nao_conta_como_travamento() {
        let dir = temp("ocioso");
        let v = Vigia::new(&dir, Duration::from_millis(10));
        v.frame_begin();
        v.frame_end();
        std::thread::sleep(Duration::from_millis(30));
        assert!(!v.check(), "janela ociosa entre quadros não é travamento");
        assert!(!dir.join(HANG_LOG).exists());
    }
}
