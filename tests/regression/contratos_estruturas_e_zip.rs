// Zip da prévia, LRU, cor, texto de busca, armazém adiado, traceId, colar texto, ref base e concorrência por chave.
use crate::contratos::colar_e_refs::*;
use crate::contratos::concorrencia::*;
use crate::contratos::estruturas_cliente::*;
use crate::contratos::zip_previa::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// ZIP mínimo com as entradas dadas (diretório central sem dados reais; basta para o diretório).
fn zip_com(nomes: &[&str], comentario: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; 30];
    let ini = b.len() as u32;
    for n in nomes {
        let mut r = vec![0u8; 46];
        r[..4].copy_from_slice(&0x0201_4b50u32.to_le_bytes());
        r[28..30].copy_from_slice(&(n.len() as u16).to_le_bytes());
        r.extend_from_slice(n.as_bytes());
        b.extend(r);
    }
    let tam = b.len() as u32 - ini;
    let mut fim = vec![0u8; 22];
    fim[..4].copy_from_slice(&0x0605_4b50u32.to_le_bytes());
    fim[8..10].copy_from_slice(&(nomes.len() as u16).to_le_bytes());
    fim[10..12].copy_from_slice(&(nomes.len() as u16).to_le_bytes());
    fim[12..16].copy_from_slice(&tam.to_le_bytes());
    fim[16..20].copy_from_slice(&ini.to_le_bytes());
    fim[20..22].copy_from_slice(&(comentario.len() as u16).to_le_bytes());
    b.extend(fim);
    b.extend_from_slice(comentario);
    b
}

#[test]
fn diretorio_do_zip() {
    assert_eq!(check_zip_directory(&zip_com(&["a.txt", "b/"], b"oi"), 2048), Ok(()));
    assert_eq!(check_zip_directory(b"isto nao e um zip, so texto comprido o bastante", 2048), Err(ZipErrorCode::ZipUnreadable));
    assert_eq!(check_zip_directory(&zip_com(&["a", "b", "c"], b""), 2), Err(ZipErrorCode::ArchiveTooManyEntries));
    let longo = "x".repeat(1025);
    assert_eq!(check_zip_directory(&zip_com(&[&longo], b""), 2048), Err(ZipErrorCode::ArchivePathTooLong));
    // Comentário com tamanho errado: o fim não bate com o tamanho do arquivo.
    let mut z = zip_com(&["a"], b"");
    z.push(0);
    assert_eq!(check_zip_directory(&z, 2048), Err(ZipErrorCode::ZipUnreadable));
    // Diretório que aponta para depois do fim.
    let mut z = zip_com(&["a"], b"");
    let n = z.len();
    z[n - 6..n - 2].copy_from_slice(&9999u32.to_le_bytes());
    assert_eq!(check_zip_directory(&z, 2048), Err(ZipErrorCode::ZipDirectoryDamaged));
    // Marcador de ZIP64 sem os registros: não suportado.
    let mut z = zip_com(&["a"], b"");
    let n = z.len();
    z[n - 12..n - 10].copy_from_slice(&0xffffu16.to_le_bytes());
    assert_eq!(check_zip_directory(&z, 2048), Err(ZipErrorCode::Zip64Unsupported));
    assert_eq!(ZipErrorCode::Zip64Damaged.codigo(), "zip64-damaged");
    assert!(zip_error_text(ZipErrorCode::FileTooLarge).contains("50 MB"));
    assert_eq!(ZipErrorCode::ZipUnreadable.mensagem_log(), "This is not a readable ZIP archive.");
}

#[test]
fn expansao_do_zip_limitada() {
    let z = zip_com(&["word/document.xml"], b"");
    let mut c = ContadorExpansao::abrir(&z, ARCHIVE_ENTRY_MAX_BYTES, LimitesZip { marcacao: Some(2), ..Default::default() }).unwrap();
    c.nova_entrada("word/document.xml").unwrap();
    assert!(c.pedaco(b"<a><b>").is_ok());
    assert_eq!(c.pedaco(b"<c>"), Err(ZipErrorCode::ArchiveExpandedTooLarge));
    // Razão de compressão: mais de 200x o tamanho do zip.
    let mut c = ContadorExpansao::abrir(&z, u64::MAX, LimitesZip::default()).unwrap();
    c.nova_entrada("a.bin").unwrap();
    assert_eq!(c.pedaco(&vec![0u8; z.len() * 200 + 1]), Err(ZipErrorCode::ArchiveExpandedTooLarge));
    assert_eq!(c.nova_entrada(&"y".repeat(1025)), Err(ZipErrorCode::ArchivePathTooLong));
    let grande = vec![0u8; ARCHIVE_MAX_BYTES as usize + 1];
    assert_eq!(ContadorExpansao::abrir(&grande, 1, LimitesZip::default()).err(), Some(ZipErrorCode::FileTooLarge));
}

#[test]
fn cache_lru_por_entradas_e_memoria() {
    let mut c = CacheLru::new(2, 100);
    c.set("a", 1, 10);
    c.set("b", 2, 10);
    assert_eq!(c.get("a"), Some(1));
    c.set("c", 3, 10);
    assert_eq!(c.get("b"), None, "b era o menos usado");
    assert_eq!(c.get("a"), Some(1));
    c.set("d", 4, 95);
    assert_eq!((c.len(), c.tamanho_total()), (1, 95));
    c.set("e", 5, 101);
    assert_eq!(c.get("e"), None, "maior que a memória toda não entra");
    c.set("d", 6, 50);
    assert_eq!((c.get("d"), c.tamanho_total()), (Some(6), 50));
    c.clear();
    assert!(c.is_empty());
}

#[test]
fn cor_hex_e_hsv() {
    let h = hex_to_hsv("#ff0000");
    assert_eq!((h.h, h.s, h.v), (0.0, 1.0, 1.0));
    assert_eq!(hex_to_hsv("#000000").s, 0.0);
    assert_eq!(hsv_to_hex(120.0, 1.0, 1.0), "#00ff00");
    assert_eq!(hsv_to_hex(-120.0, 1.0, 1.0), "#0000ff");
    for hex in ["#123456", "#abcdef", "#808080"] {
        let h = hex_to_hsv(hex);
        assert_eq!(hsv_to_hex(h.h, h.s, h.v), hex);
    }
}

#[test]
fn plataforma_e_texto_de_busca() {
    assert!(is_windows_platform("Win32"));
    assert!(is_windows_platform("windows"));
    assert!(!is_windows_platform("Linux"));
    assert_eq!(normalize_search_text("  Ação   RÁPIDA\tﬁm "), "acao rapida fim");
    assert_eq!(get_local_file_manager_name("Win32"), "Explorador de Arquivos");
    assert_eq!(get_local_file_manager_name("MacIntel"), "Finder");
    assert_eq!(get_local_file_manager_name("Linux x86_64"), "Arquivos");
    let u = random_uuid();
    assert_eq!(u.len(), 36);
    assert_eq!(&u[14..15], "4");
    assert!(matches!(&u[19..20], "8" | "9" | "a" | "b"));
    assert_ne!(u, random_uuid());
}

#[test]
fn armazem_adiado_grava_depois_da_pausa() {
    let mut a = ArmazemAdiado::new(ArmazemMemoria::default(), 300);
    a.set_item("k", "1".into(), 0);
    a.set_item("k", "2".into(), 100);
    a.tique(399);
    assert_eq!(a.get_item("k"), None);
    a.tique(400);
    assert_eq!(a.get_item("k").as_deref(), Some("2"));
    a.set_item("k", "3".into(), 500);
    a.remove_item("k");
    a.tique(10_000);
    assert_eq!(a.get_item("k"), None, "remover cancela a escrita pendente");
    a.set_item("k", "4".into(), 0);
    a.flush();
    assert_eq!(a.get_item("k").as_deref(), Some("4"));
}

// Porte de packages/client-runtime/src/errors/errorTrace.test.ts.
#[test]
fn acha_trace_id_em_causas() {
    let e = json!({"message": "x", "cause": {"errors": [{"traceId": "  "}, {"cause": {"traceId": "abc"}}]}});
    assert_eq!(find_error_trace_id(&e).as_deref(), Some("abc"));
    let causa = json!({"reasons": [{"_tag": "Interrupt"}, {"_tag": "Die", "defect": {"traceId": "die-1"}}, {"_tag": "Fail", "error": {"traceId": "fail-1"}}]});
    assert_eq!(find_error_trace_id(&causa).as_deref(), Some("die-1"));
    let mut fundo = json!({"traceId": "fundo"});
    for _ in 0..200 {
        fundo = json!({"cause": fundo});
    }
    assert_eq!(find_error_trace_id(&fundo), None, "para depois de 128 nós");
    assert_eq!(find_error_trace_id(&json!("texto")), None);
}

// Porte de packages/client-runtime/src/textPaste.test.ts.
#[test]
fn colar_como_texto_e_anexo() {
    let ctrl_shift = Modificadores { ctrl: true, shift: true, ..Default::default() };
    assert!(is_paste_as_text_shortcut("V", Some("KeyV"), ctrl_shift, false));
    assert!(is_paste_as_text_shortcut("м", Some("KeyV"), ctrl_shift, false), "layout cirílico usa a tecla física");
    assert!(!is_paste_as_text_shortcut("b", Some("KeyV"), ctrl_shift, false), "layout latino segue a letra");
    assert!(!is_paste_as_text_shortcut("v", Some("KeyV"), Modificadores { alt: true, ..ctrl_shift }, false));
    assert!(is_paste_as_text_shortcut("v", None, Modificadores { meta: true, shift: true, ..Default::default() }, true));
    assert!(!is_paste_as_text_shortcut("v", None, ctrl_shift, true));
    assert_eq!(pasted_text_disposition("oi", true, false, false), DestinoColagem::Inline);
    assert_eq!(pasted_text_disposition(&"a".repeat(32 * 1024), true, false, false), DestinoColagem::Attachment);
    assert_eq!(pasted_text_disposition(&"€".repeat(11_000), true, false, false), DestinoColagem::Attachment, "conta bytes");
    assert_eq!(pasted_text_disposition(&"a".repeat(40_000), false, false, false), DestinoColagem::Inline);
    assert_eq!(pasted_text_disposition("oi", true, false, true), DestinoColagem::Attachment);
    assert_eq!(pasted_text_disposition("oi", true, true, true), DestinoColagem::Inline);
    assert_eq!(next_pasted_text_file_name(&[]), "pasted-text.txt");
    assert_eq!(next_pasted_text_file_name(&["Pasted-Text.txt", "pasted-text-2.txt"]), "pasted-text-3.txt");
    assert_eq!(replace_text_selection("olá mundo", 4, 9, "você"), ("olá você".to_string(), 8));
    assert_eq!(replace_text_selection("abc", 9, 2, "X"), ("abcX".to_string(), 4));
    assert!(would_text_paste_exceed_limit(10, 0, 0, 1, 10));
    assert!(!would_text_paste_exceed_limit(10, 0, 5, 5, 10));
}

#[test]
fn escolhas_de_ref_base() {
    let r = |n: &str, rn: Option<&str>| RefVcs { name: n.into(), remote_name: rn.map(Into::into) };
    let locais = [r("main", None), r("feat", None)];
    let remotas = [r("fork/main", Some("fork")), r("origin/main", Some("origin")), r("origin/so-remota", Some("origin"))];
    let e = build_base_ref_choices(&locais, &remotas);
    assert_eq!(e.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["local:main", "local:feat", "remote:fork/main", "remote:origin/so-remota"]);
    assert_eq!(e[0].remote.as_ref().unwrap().name, "origin/main", "origin primeiro");
    assert!(e[1].remote.is_none());
    assert_eq!(filter_base_ref_choices(&e, " SO-REM ").len(), 1);
    assert_eq!(filter_base_ref_choices(&e, "").len(), 4);
}

// Porte de packages/shared/src/KeyedLock.test.ts.
#[test]
fn trava_por_chave() {
    let trava = Arc::new(KeyedLock::<String>::default());
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut fios = vec![];
    for i in 0..4 {
        let (t, l) = (trava.clone(), log.clone());
        fios.push(std::thread::spawn(move || {
            t.with_lock("k".into(), || {
                l.lock().unwrap().push(format!("in{i}"));
                std::thread::sleep(Duration::from_millis(5));
                l.lock().unwrap().push(format!("out{i}"));
            })
        }));
    }
    for f in fios {
        f.join().unwrap();
    }
    let l = log.lock().unwrap();
    for par in l.chunks(2) {
        assert_eq!(par[0].replace("in", ""), par[1].replace("out", ""), "um titular por vez: {l:?}");
    }
    assert!(trava.active_keys().is_empty(), "sem trava sobrando");
    // Chaves diferentes rodam juntas: segurando "a", "b" entra.
    let t2 = trava.clone();
    let r = trava.with_lock("a".into(), move || std::thread::spawn(move || t2.with_lock("b".into(), || 7)).join().unwrap());
    assert_eq!(r, 7);
}

#[test]
fn executor_por_chave_mantem_a_ordem() {
    let run = KeyedRunner::<&'static str>::default();
    let log = Arc::new(Mutex::new(Vec::new()));
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let rx = Arc::new(Mutex::new(rx));
    {
        let (l, rx) = (log.clone(), rx.clone());
        run.run("lenta", move || {
            rx.lock().unwrap().recv().unwrap();
            l.lock().unwrap().push("lenta1");
        });
    }
    for i in 0..3 {
        let l = log.clone();
        run.run("lenta", move || l.lock().unwrap().push(["lenta2", "lenta3", "lenta4"][i]));
    }
    let l = log.clone();
    run.run("rapida", move || l.lock().unwrap().push("rapida"));
    for _ in 0..200 {
        if log.lock().unwrap().contains(&"rapida") {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(*log.lock().unwrap(), vec!["rapida"], "a chave ocupada não segura a outra");
    tx.send(()).unwrap();
    for _ in 0..200 {
        if log.lock().unwrap().len() == 5 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(*log.lock().unwrap(), vec!["rapida", "lenta1", "lenta2", "lenta3", "lenta4"]);
}

// Porte de packages/shared/src/DrainableWorker.test.ts.
#[test]
fn trabalhador_drena_e_pula_falha() {
    let feitos = Arc::new(Mutex::new(Vec::new()));
    let f = feitos.clone();
    let w = DrainableWorker::new(move |i: u32| {
        if i == 2 {
            panic!("item 2 quebrou");
        }
        std::thread::sleep(Duration::from_millis(2));
        f.lock().unwrap().push(i);
    });
    for i in 1..=4 {
        assert!(w.enqueue(i));
    }
    w.drain();
    assert_eq!(*feitos.lock().unwrap(), vec![1, 3, 4]);
    assert_eq!(w.falhas.lock().unwrap().len(), 1);
    assert!(w.falhas.lock().unwrap()[0].contains("item 2 quebrou"));
}

// Porte de packages/shared/src/KeyedCoalescingWorker.test.ts.
#[test]
fn trabalhador_coalescente_mescla_por_chave() {
    let lotes = Arc::new(Mutex::new(Vec::new()));
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let rx = Mutex::new(rx);
    // ENCAIXE paridade-b: o processador avisa que pegou "a"=[1]; os 20 ms de espera perdiam a corrida sob carga.
    let (iniciou_tx, iniciou_rx) = std::sync::mpsc::channel::<()>();
    let iniciou_tx = Mutex::new(iniciou_tx);
    let l = lotes.clone();
    let w = KeyedCoalescingWorker::new(
        |a: Vec<u32>, b: Vec<u32>| [a, b].concat(),
        move |k: &'static str, v: Vec<u32>| {
            if k == "a" && v == vec![1] {
                iniciou_tx.lock().unwrap().send(()).unwrap();
                rx.lock().unwrap().recv().unwrap();
            }
            if v.contains(&99) {
                panic!("falha no processador");
            }
            l.lock().unwrap().push((k, v));
        },
    );
    w.enqueue("a", vec![1]);
    iniciou_rx.recv_timeout(Duration::from_secs(30)).expect("o processador pegou \"a\"=[1]");
    // Enquanto "a" processa, as novas atualizações de "a" se juntam.
    w.enqueue("a", vec![2]);
    w.enqueue("a", vec![3]);
    w.enqueue("b", vec![9]);
    tx.send(()).unwrap();
    w.drain_key(&"a");
    w.drain_key(&"b");
    let l = lotes.lock().unwrap().clone();
    assert!(l.contains(&("a", vec![1])));
    assert!(l.contains(&("a", vec![2, 3])), "{l:?}");
    assert!(l.contains(&("b", vec![9])));
    // Falha do processador não trava a chave.
    w.enqueue("c", vec![99]);
    w.drain_key(&"c");
    w.enqueue("c", vec![5]);
    w.drain_key(&"c");
    assert!(lotes.lock().unwrap().contains(&("c", vec![5])));
}
