// Log com rotação: poda só sufixos canônicos acima do limite, gira sem passar de maxBytes, retoma arquivo existente, escrita concorrente serializada, falha de rotação depois de anexar (porte de logging.test.ts).
use std::fs;
use std::path::PathBuf;

use crate::contratos::log_rotativo::*;

fn pasta(nome: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rz-log-rotativo-{nome}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn configuracao_invalida_e_recusada() {
    let d = pasta("config");
    let e = RotatingFileSink::new(d.join("a.log"), 0, 1, false).err().unwrap();
    assert_eq!(e.to_string(), "maxBytes must be >= 1 (received 0)");
    let e = RotatingFileSink::new(d.join("a.log"), 1, 0, false).err().unwrap();
    assert_eq!(e.to_string(), "maxFiles must be >= 1 (received 0)");
}

#[test]
fn inicio_poda_so_sufixos_canonicos() {
    let d = pasta("poda");
    let f = d.join("debug.log");
    let retidos = ["1", "3", "04", "4.0", "4e0", "0x4", "+4", "notes"];
    for s in retidos.iter().chain(["4", "50"].iter()) {
        fs::write(format!("{}.{s}", f.display()), s).unwrap();
    }
    let mut sink = RotatingFileSink::new(&f, 100, 3, false).unwrap();
    sink.write_str("current").unwrap();
    let mut nomes: Vec<String> = fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    nomes.sort();
    let mut esperado: Vec<String> = std::iter::once("debug.log".to_string()).chain(retidos.iter().map(|s| format!("debug.log.{s}"))).collect();
    esperado.sort();
    assert_eq!(nomes, esperado);
    assert_eq!(fs::read_to_string(&f).unwrap(), "current");
    for s in retidos {
        assert_eq!(fs::read_to_string(format!("{}.{s}", f.display())).unwrap(), s);
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn escrita_concorrente_gira_e_retoma_arquivo_existente() {
    let d = pasta("concorrente");
    let f = d.join("async.log");
    fs::write(format!("{}.50", f.display()), "obsolete").unwrap();
    let linhas: Vec<String> = (0..100).map(|i| format!("{i:03}\n")).collect();
    let sink = SinkCompartilhado::new(&f, 32, 20).unwrap();
    // Concorrência real, mas em ordem: cada linha espera a anterior pela trava + barreira de vez.
    let vez = std::sync::Arc::new((std::sync::Mutex::new(0usize), std::sync::Condvar::new()));
    let mut fios = Vec::new();
    for (i, linha) in linhas.iter().cloned().enumerate() {
        let sink = sink.clone();
        let vez = vez.clone();
        fios.push(std::thread::spawn(move || {
            let (m, cv) = &*vez;
            let mut atual = m.lock().unwrap();
            while *atual != i {
                atual = cv.wait(atual).unwrap();
            }
            sink.write(linha.as_bytes()).unwrap();
            *atual += 1;
            cv.notify_all();
        }));
    }
    for t in fios {
        t.join().unwrap();
    }
    let retomado = SinkCompartilhado::new(&f, 32, 20).unwrap();
    retomado.write(b"100\n").unwrap();
    assert!(!PathBuf::from(format!("{}.50", f.display())).exists());
    let mut backups: Vec<(u32, String)> = fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|n| n.strip_prefix("async.log.").and_then(|s| s.parse().ok()).map(|k| (k, n.clone())))
        .collect();
    backups.sort_by(|a, b| b.0.cmp(&a.0));
    let mut conteudos: Vec<String> = backups.iter().map(|(_, n)| fs::read_to_string(d.join(n)).unwrap()).collect();
    conteudos.push(fs::read_to_string(&f).unwrap());
    assert!(conteudos.iter().all(|c| c.len() <= 32));
    assert_eq!(conteudos.concat(), linhas.concat() + "100\n");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn falha_de_rotacao_so_depois_de_anexar() {
    let d = pasta("falha");
    let f = d.join("log.ndjson");
    fs::create_dir_all(format!("{}.1", f.display())).unwrap();
    let mut sink = RotatingFileSink::new(&f, 1, 1, true).unwrap();
    sink.write_str("oversized").unwrap();
    assert_eq!(fs::read_to_string(&f).unwrap(), "oversized");
    let e = sink.write_str("next").err().unwrap();
    assert!(matches!(&e, ErroLogRotativo::Operacao { operation: "rotate", file_path, .. } if *file_path == f));
    assert_eq!(fs::read_to_string(&f).unwrap(), "oversized");
    // Sem throwOnError a falha é engolida e o tamanho relido.
    let mut quieto = RotatingFileSink::new(&f, 1, 1, false).unwrap();
    assert_eq!(quieto.current_size(), 9);
    quieto.write_str("x").unwrap();
    let _ = fs::remove_dir_all(&d);
}
