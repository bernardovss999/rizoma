//! v0.1.0, pedidos agendados numa conversa (as tarefas agendadas do t3code): "toda manhã às 7h, rode isto aqui".
//!
//! - Com o app aberto, uma thread própria confere a cada 20 s o que venceu e manda para a janela, que dispara o turno
//!   pelo caminho normal (mesma conta, projeto, instruções e verificação da conversa).
//! - Com "rodar também com o app fechado", o Rizoma registra uma tarefa no Agendador do Windows
//!   (`schtasks`, pasta `Rizoma\`) que chama `Rizoma.exe --agendado <id>`. Esse comando marca o pedido como pendente e,
//!   se o app não estiver aberto, abre o Rizoma minimizado; o app dispara o pendente ao abrir.
//! - Nada roda sem a pessoa ter criado o agendamento; remover apaga também a tarefa do Windows.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "agenda.json";
pub const PENDING: &str = "agenda-pendentes.txt";
pub const APP_ALIVE: &str = "app-vivo";
const DAY_MS: i64 = 86_400_000;
/// Um horário diário perdido (app fechado sem a tarefa do Windows) ainda roda se o app abrir em até 12 h.
const LATE_LIMIT_MS: i64 = 12 * 3_600_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agendado {
    pub id: String,
    pub thread: String,
    pub prompt: String,
    pub hour: u8,
    pub minute: u8,
    /// 0 = uma vez por dia no horário; N = a cada N minutos.
    #[serde(default)]
    pub every_minutes: u32,
    #[serde(default)]
    pub weekdays_only: bool,
    #[serde(default)]
    pub closed_too: bool,
    #[serde(default)]
    pub last_ms: i64,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

impl Agendado {
    pub fn describe(&self) -> String {
        let when = if self.every_minutes > 0 {
            format!("a cada {} min", self.every_minutes)
        } else {
            format!("{} às {:02}:{:02}", if self.weekdays_only { "dias úteis" } else { "todo dia" }, self.hour, self.minute)
        };
        if self.closed_too { format!("{when} · também com o app fechado") } else { when }
    }
}

pub fn load(path: &Path) -> Vec<Agendado> {
    std::fs::read(path).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default()
}

pub fn save(path: &Path, list: &[Agendado]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(list).unwrap_or_default())?;
    std::fs::rename(tmp, path)
}

/// Dia da semana (0 = domingo) de um instante local em ms desde a época.
fn weekday(local_ms: i64) -> i64 {
    (local_ms.div_euclid(DAY_MS) + 4).rem_euclid(7)
}

/// O horário diário de hoje (em ms UTC) para quem está em `offset_secs`.
fn today_slot(a: &Agendado, now_ms: i64, offset_secs: i64) -> i64 {
    let local = now_ms + offset_secs * 1000;
    let day_start = local - local.rem_euclid(DAY_MS);
    day_start + (a.hour as i64 * 60 + a.minute as i64) * 60_000 - offset_secs * 1000
}

/// Venceu agora? (`offset_secs`: fuso local, ex.: -10800 em Brasília.)
pub fn due(a: &Agendado, now_ms: i64, offset_secs: i64) -> bool {
    if !a.enabled || a.prompt.trim().is_empty() {
        return false;
    }
    if a.every_minutes > 0 {
        return now_ms - a.last_ms >= a.every_minutes as i64 * 60_000;
    }
    let slot = today_slot(a, now_ms, offset_secs);
    if a.weekdays_only && matches!(weekday(slot + offset_secs * 1000), 0 | 6) {
        return false;
    }
    now_ms >= slot && a.last_ms < slot && now_ms - slot < LATE_LIMIT_MS
}

pub fn task_name(id: &str) -> String {
    format!("Rizoma\\{id}")
}

/// Argumentos do `schtasks /Create` para o agendamento (sem executar nada).
pub fn schtasks_create(a: &Agendado, exe: &Path) -> Vec<String> {
    let mut args: Vec<String> = vec!["/Create".into(), "/F".into(), "/TN".into(), task_name(&a.id), "/TR".into(), format!("\"{}\" --agendado {}", exe.display(), a.id)];
    if a.every_minutes > 0 {
        args.extend(["/SC".into(), "MINUTE".into(), "/MO".into(), a.every_minutes.min(1439).to_string()]);
    } else if a.weekdays_only {
        args.extend(["/SC".into(), "WEEKLY".into(), "/D".into(), "MON,TUE,WED,THU,FRI".into()]);
    } else {
        args.extend(["/SC".into(), "DAILY".into()]);
    }
    args.extend(["/ST".into(), format!("{:02}:{:02}", a.hour, a.minute)]);
    args
}

pub fn schtasks_delete(id: &str) -> Vec<String> {
    vec!["/Delete".into(), "/F".into(), "/TN".into(), task_name(id)]
}

fn schtasks(args: &[String]) -> Result<(), String> {
    let mut cmd = std::process::Command::new("schtasks");
    cmd.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let out = crate::local::hidden(&mut cmd).output().map_err(|e| format!("Agendador do Windows indisponível: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// Registra (ou apaga) a tarefa do Windows conforme `closed_too`. Rodar fora da thread da janela.
pub fn sync_windows_task(a: &Agendado, exe: &Path) -> Result<(), String> {
    if a.closed_too && a.enabled {
        schtasks(&schtasks_create(a, exe))
    } else {
        let _ = schtasks(&schtasks_delete(&a.id));
        Ok(())
    }
}

pub fn remove_windows_task(id: &str) {
    let _ = schtasks(&schtasks_delete(id));
}

pub fn mark_pending(dir: &Path, id: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(PENDING))?;
    writeln!(f, "{id}")
}

/// Lê e esvazia a lista de pendentes (ids únicos, na ordem).
pub fn take_pending(dir: &Path) -> Vec<String> {
    let path = dir.join(PENDING);
    let Ok(raw) = std::fs::read_to_string(&path) else { return Vec::new() };
    let _ = std::fs::remove_file(&path);
    let mut out: Vec<String> = Vec::new();
    for id in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !out.iter().any(|o| o == id) {
            out.push(id.to_owned());
        }
    }
    out
}

/// O app está aberto (carimbo de vida com menos de 10 s).
pub fn app_alive(dir: &Path) -> bool {
    std::fs::metadata(dir.join(APP_ALIVE))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age.as_secs() < 10)
}

/// Na janela: o carimbo de vida do app, a cada 3 s, numa thread própria.
pub fn start_heartbeat(dir: PathBuf) {
    let _ = std::thread::Builder::new().name("agenda-vivo".into()).spawn(move || {
        loop {
            let _ = std::fs::write(dir.join(APP_ALIVE), crate::threads::now_ms().to_string());
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
    });
}

/// Uma conferência: o que venceu (marcando a hora da execução) mais os pendentes do Agendador do Windows.
/// Devolve `(conversa, pedido, id)`.
pub fn collect(dir: &Path, now_ms: i64, offset_secs: i64) -> Vec<(String, String, String)> {
    let path = dir.join(FILE);
    let mut list = load(&path);
    let pending = take_pending(dir);
    let mut out = Vec::new();
    let mut changed = false;
    for a in list.iter_mut() {
        if due(a, now_ms, offset_secs) || (a.enabled && pending.contains(&a.id)) {
            a.last_ms = now_ms;
            changed = true;
            out.push((a.thread.clone(), a.prompt.clone(), a.id.clone()));
        }
    }
    if changed {
        let _ = save(&path, &list);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRT: i64 = -3 * 3600;
    /// 2026-11-19 (quinta) 10:00 UTC = 07:00 em Brasília.
    const QUI_7H_BRT: i64 = 1_795_082_400_000;

    fn diario(h: u8, m: u8) -> Agendado {
        Agendado { id: "a1".into(), thread: "t1".into(), prompt: "rode os testes".into(), hour: h, minute: m, enabled: true, ..Default::default() }
    }

    #[test]
    fn diario_vence_no_horario_local_uma_vez_por_dia() {
        let mut a = diario(7, 0);
        assert!(!due(&a, QUI_7H_BRT - 60_000, BRT), "06:59 ainda não");
        assert!(due(&a, QUI_7H_BRT, BRT), "07:00 vence");
        a.last_ms = QUI_7H_BRT;
        assert!(!due(&a, QUI_7H_BRT + 3_600_000, BRT), "já rodou hoje");
        assert!(due(&a, QUI_7H_BRT + DAY_MS, BRT), "amanhã vence de novo");
    }

    #[test]
    fn horario_perdido_roda_ate_12h_depois_e_nao_depois_disso() {
        let a = diario(7, 0);
        assert!(due(&a, QUI_7H_BRT + 5 * 3_600_000, BRT));
        assert!(!due(&a, QUI_7H_BRT + 13 * 3_600_000, BRT));
    }

    #[test]
    fn dias_uteis_pula_sabado_e_domingo() {
        let mut a = diario(7, 0);
        a.weekdays_only = true;
        assert!(due(&a, QUI_7H_BRT, BRT), "quinta");
        assert!(!due(&a, QUI_7H_BRT + 2 * DAY_MS, BRT), "sábado");
        assert!(!due(&a, QUI_7H_BRT + 3 * DAY_MS, BRT), "domingo");
        assert!(due(&a, QUI_7H_BRT + 4 * DAY_MS, BRT), "segunda");
    }

    #[test]
    fn a_cada_n_minutos_e_desligado_e_pedido_vazio() {
        let mut a = diario(0, 0);
        a.every_minutes = 30;
        a.last_ms = QUI_7H_BRT;
        assert!(!due(&a, QUI_7H_BRT + 29 * 60_000, BRT));
        assert!(due(&a, QUI_7H_BRT + 30 * 60_000, BRT));
        a.enabled = false;
        assert!(!due(&a, QUI_7H_BRT + 60 * 60_000, BRT));
        let mut b = diario(7, 0);
        b.prompt = "  ".into();
        assert!(!due(&b, QUI_7H_BRT, BRT));
    }

    #[test]
    fn argumentos_do_agendador_do_windows() {
        let mut a = diario(7, 5);
        let exe = Path::new(r"C:\Users\x\AppData\Local\Rizoma\desktop\Rizoma.exe");
        assert_eq!(
            schtasks_create(&a, exe),
            ["/Create", "/F", "/TN", r"Rizoma\a1", "/TR", r#""C:\Users\x\AppData\Local\Rizoma\desktop\Rizoma.exe" --agendado a1"#, "/SC", "DAILY", "/ST", "07:05"]
        );
        a.weekdays_only = true;
        assert!(schtasks_create(&a, exe).windows(4).any(|w| w == ["/SC", "WEEKLY", "/D", "MON,TUE,WED,THU,FRI"]));
        a.every_minutes = 90;
        assert!(schtasks_create(&a, exe).windows(4).any(|w| w == ["/SC", "MINUTE", "/MO", "90"]));
        assert_eq!(schtasks_delete("a1"), ["/Delete", "/F", "/TN", r"Rizoma\a1"]);
        assert_eq!(a.describe(), "a cada 90 min");
    }

    #[test]
    fn pendentes_do_windows_disparam_uma_vez_e_a_lista_e_gravada() {
        let dir = std::env::temp_dir().join(format!("rizoma-agenda-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = diario(23, 59);
        a.closed_too = true;
        save(&dir.join(FILE), &[a]).unwrap();
        mark_pending(&dir, "a1").unwrap();
        mark_pending(&dir, "a1").unwrap();
        mark_pending(&dir, "sumiu").unwrap();
        let fired = collect(&dir, QUI_7H_BRT, BRT);
        assert_eq!(fired, [("t1".to_owned(), "rode os testes".to_owned(), "a1".to_owned())]);
        assert!(collect(&dir, QUI_7H_BRT + 1000, BRT).is_empty(), "pendente já consumido");
        assert_eq!(load(&dir.join(FILE))[0].last_ms, QUI_7H_BRT);
        assert!(!app_alive(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
