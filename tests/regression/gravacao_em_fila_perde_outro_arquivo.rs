// Bug (v0.1.0, revisão da integração): a fila de gravação das threads juntava gravações seguidas mesmo de arquivos
// diferentes e só gravava o último caminho; o primeiro arquivo nunca chegava ao disco.
use crate::threads::{Thread, flush_saves, queue_save};

#[test]
fn duas_gravacoes_seguidas_em_arquivos_diferentes_chegam_as_duas_ao_disco() {
    let dir = std::env::temp_dir().join(format!("rizoma-fila-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.json"), dir.join("b.json"));
    let list: Vec<Thread> = Vec::new();
    for _ in 0..20 {
        let _ = std::fs::remove_file(&a);
        let _ = std::fs::remove_file(&b);
        queue_save(&a, &list).unwrap();
        queue_save(&b, &list).unwrap();
        flush_saves();
        assert!(a.exists() && b.exists(), "um dos arquivos ficou sem gravar: a={} b={}", a.exists(), b.exists());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
