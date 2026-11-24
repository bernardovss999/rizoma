// Bug: o pid do CLI não era guardado; com o executor morto, o claude/codex seguia editando arquivos sem como pará-lo.
use super::*;

fn dorminhoco() -> std::process::Child {
    let mut c = std::process::Command::new(if cfg!(windows) { "ping" } else { "sleep" });
    if cfg!(windows) { c.args(["-n", "60", "127.0.0.1"]); } else { c.arg("60"); }
    c.stdout(std::process::Stdio::null()).spawn().unwrap()
}

#[test]
fn matar_orfao_encerra_o_cli_registrado_na_pasta() {
    let dir = std::env::temp_dir().join(format!("rizoma-orfao-{}-{}", std::process::id(), crate::threads::now_ms()));
    fs::create_dir_all(&dir).unwrap();
    let mut filho = dorminhoco();
    fs::write(dir.join("cli.pid"), crate::sessions::job::registro(filho.id())).unwrap();
    assert!(matar_orfao(&dir));
    let limite = Instant::now() + Duration::from_secs(8);
    let mut saiu = false;
    while Instant::now() < limite {
        if filho.try_wait().unwrap().is_some() { saiu = true; break; }
        thread::sleep(Duration::from_millis(50));
    }
    if !saiu { let _ = filho.kill(); }
    assert!(saiu, "o CLI órfão continuou vivo");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reabrir_o_app_com_o_executor_morto_encerra_o_cli() {
    let dir = std::env::temp_dir().join(format!("rizoma-orfao3-{}-{}", std::process::id(), crate::threads::now_ms()));
    fs::create_dir_all(&dir).unwrap();
    let mut filho = dorminhoco();
    fs::write(dir.join("cli.pid"), crate::sessions::job::registro(filho.id())).unwrap();
    assert!(!recoverable(&dir), "sem executor vivo nem log, não há o que reabrir");
    let limite = Instant::now() + Duration::from_secs(8);
    while Instant::now() < limite && filho.try_wait().unwrap().is_none() {
        thread::sleep(Duration::from_millis(50));
    }
    let saiu = filho.try_wait().unwrap().is_some();
    if !saiu { let _ = filho.kill(); }
    assert!(saiu, "o CLI órfão continuou vivo");
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn pid_reaproveitado_por_outro_processo_nao_e_morto() {
    let dir = std::env::temp_dir().join(format!("rizoma-orfao2-{}-{}", std::process::id(), crate::threads::now_ms()));
    fs::create_dir_all(&dir).unwrap();
    let mut filho = dorminhoco();
    fs::write(dir.join("cli.pid"), format!("{} 12345", filho.id())).unwrap();
    assert!(!matar_orfao(&dir));
    assert!(filho.try_wait().unwrap().is_none(), "matou um processo que não era o CLI");
    let _ = filho.kill();
    let _ = filho.wait();
    let _ = fs::remove_dir_all(&dir);
}
