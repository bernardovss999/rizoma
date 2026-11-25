// Bug: threads/contas/agenda/ledger/projetos gravavam em `<nome>.tmp` fixo, sem fsync e sem retentativa; dois gravadores se atropelavam.
use std::path::PathBuf;

fn pasta(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rizoma-atomico-{tag}-{}-{}", std::process::id(), crate::threads::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Um diretório no lugar do `.tmp` fixo: qualquer gravação que use esse nome falha.
fn bloquear_tmp_fixo(arquivo: &std::path::Path) {
    std::fs::create_dir_all(arquivo.with_extension("tmp")).unwrap();
}

#[test]
fn escrever_atomico_usa_nome_unico_e_nao_deixa_sobras() {
    let dir = pasta("helper");
    let arquivo = dir.join("dados.json");
    bloquear_tmp_fixo(&arquivo);
    crate::contratos::escrita_atomica::escrever_atomico(&arquivo, b"um").unwrap();
    crate::contratos::escrita_atomica::escrever_atomico(&arquivo, b"dois").unwrap();
    assert_eq!(std::fs::read_to_string(&arquivo).unwrap(), "dois");
    let sobras: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().is_file() && e.path() != arquivo).collect();
    assert!(sobras.is_empty(), "sobraram temporários: {sobras:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn escritas_simultaneas_sempre_deixam_um_arquivo_inteiro() {
    let dir = pasta("corrida");
    let arquivo = dir.join("dados.json");
    let fios: Vec<_> = (0..8)
        .map(|i| {
            let a = arquivo.clone();
            std::thread::spawn(move || {
                for n in 0..20 {
                    crate::contratos::escrita_atomica::escrever_atomico(&a, format!("{{\"quem\":{i},\"n\":{n}}}").as_bytes()).unwrap();
                }
            })
        })
        .collect();
    for f in fios {
        f.join().unwrap();
    }
    let lido: serde_json::Value = serde_json::from_slice(&std::fs::read(&arquivo).unwrap()).unwrap();
    assert!(lido["n"].as_i64().is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn contas_agenda_ledger_e_threads_gravam_mesmo_com_o_tmp_fixo_ocupado() {
    let dir = pasta("modulos");
    let contas = dir.join("contas.json");
    bloquear_tmp_fixo(&contas);
    crate::contas::save(&contas, &[]).expect("contas");
    let agenda = dir.join("agenda.json");
    bloquear_tmp_fixo(&agenda);
    crate::agenda::save(&agenda, &[]).expect("agenda");
    let ledger = dir.join("ledger.json");
    bloquear_tmp_fixo(&ledger);
    crate::ledger::save_json(&ledger, &serde_json::json!({"a": 1})).expect("ledger");
    let threads = dir.join("threads.json");
    bloquear_tmp_fixo(&threads);
    crate::threads::save(&threads, &[]).expect("threads");
    let _ = std::fs::remove_dir_all(&dir);
}
