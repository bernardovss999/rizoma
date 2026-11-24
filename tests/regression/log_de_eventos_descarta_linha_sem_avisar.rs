// Bug: linhas ilegíveis do log de eventos das threads eram descartadas em silêncio; a interface nunca soube.
use super::*;

#[test]
fn linha_ilegivel_no_meio_do_log_vira_aviso_e_copia() {
    let dir = std::env::temp_dir().join(format!("rizoma-log-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let json = dir.join("harness-threads.json");
    let log = caminho_log(&json);
    std::fs::write(&log, "{\"seq\":1,\"isso\":\"não é um registro\"\nlixo total\n").unwrap();
    let _ = carregar(&json);
    assert_eq!(descartadas_de(&json), 2);
    let copias: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("corrompido")).collect();
    assert_eq!(copias.len(), 1, "o log ruim devia ser guardado antes de qualquer reconciliação");
    let _ = std::fs::remove_dir_all(&dir);
}
