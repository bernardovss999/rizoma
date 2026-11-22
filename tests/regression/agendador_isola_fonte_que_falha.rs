// Porte de Scheduler.test.ts e do DueHint do T3: uma fonte que falha ou demora não segura as outras, e a conferência ociosa não relê a agenda.
use crate::agendador::{Agendador, DueHint, DUE_HINT_MAX_AGE_MS};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ESPERA: Duration = Duration::from_secs(5);

fn receber<T>(rx: &mpsc::Receiver<T>) -> T {
    rx.recv_timeout(ESPERA).expect("a fonte não rodou a tempo")
}

/// Espera até sobrarem `n` fontes rodando (a thread do trabalho termina logo depois de avisar). Uma espera fixa
/// falhava com a máquina carregada: o `tick` chegava antes de a fonte ficar livre e a pulava.
fn esperar_ocupadas(agendador: &Agendador, n: usize) {
    let limite = std::time::Instant::now() + ESPERA;
    while agendador.ocupadas() != n {
        assert!(std::time::Instant::now() < limite, "a fonte não ficou livre a tempo");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn outras_fontes_seguem_depois_de_uma_que_entra_em_panico() {
    let agendador = Agendador::novo();
    let (tx, rx) = mpsc::channel::<&'static str>();
    let tx_quebrada = Mutex::new(tx.clone());
    let _quebrada = agendador.register("quebrada", move |_| {
        let _ = tx_quebrada.lock().unwrap().send("quebrada");
        panic!("falha de propósito");
    });
    let tx_saudavel = Mutex::new(tx);
    let _saudavel = agendador.register("saudavel", move |_| {
        let _ = tx_saudavel.lock().unwrap().send("saudavel");
    });
    for volta in 0..3 {
        if volta > 0 {
            esperar_ocupadas(&agendador, 0);
            agendador.tick();
        }
        let mut vistos = vec![receber(&rx), receber(&rx)];
        vistos.sort();
        assert_eq!(vistos, ["quebrada", "saudavel"]);
    }
    esperar_ocupadas(&agendador, 0);
    assert_eq!(agendador.falhas(), 3);
}

#[test]
fn trabalho_lento_nao_se_sobrepoe_nem_segura_outra_fonte() {
    let agendador = Agendador::novo();
    let runs = Arc::new(AtomicUsize::new(0));
    let (comecou_tx, comecou) = mpsc::channel::<()>();
    let (soltar_tx, soltar) = mpsc::channel::<()>();
    let soltar = Mutex::new(soltar);
    let comecou_tx = Mutex::new(comecou_tx);
    let contador = runs.clone();
    let _lenta = agendador.register("lenta", move |_| {
        contador.fetch_add(1, Ordering::SeqCst);
        let _ = comecou_tx.lock().unwrap().send(());
        let _ = soltar.lock().unwrap().recv_timeout(ESPERA);
    });
    let (recibo_tx, recibos) = mpsc::channel::<()>();
    let recibo_tx = Mutex::new(recibo_tx);
    let _saudavel = agendador.register("saudavel", move |_| {
        let _ = recibo_tx.lock().unwrap().send(());
    });
    receber(&comecou);
    receber(&recibos);
    for _ in 0..2 {
        esperar_ocupadas(&agendador, 1);
        agendador.tick();
        receber(&recibos);
    }
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    soltar_tx.send(()).unwrap();
    esperar_ocupadas(&agendador, 0);
    agendador.tick();
    receber(&recibos);
    receber(&comecou);
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    soltar_tx.send(()).unwrap();
}

#[test]
fn registro_solto_sai_do_relogio_e_cancela_o_trabalho_em_andamento() {
    let agendador = Agendador::novo();
    let runs = Arc::new(AtomicUsize::new(0));
    let (comecou_tx, comecou) = mpsc::channel::<()>();
    let (parou_tx, parou) = mpsc::channel::<()>();
    let (comecou_tx, parou_tx) = (Mutex::new(comecou_tx), Mutex::new(parou_tx));
    let contador = runs.clone();
    let registro = agendador.register("escopo", move |cancelado| {
        contador.fetch_add(1, Ordering::SeqCst);
        let _ = comecou_tx.lock().unwrap().send(());
        while !cancelado.sim() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = parou_tx.lock().unwrap().send(());
    });
    receber(&comecou);
    drop(registro);
    receber(&parou);
    let (recibo_tx, recibos) = mpsc::channel::<()>();
    let recibo_tx = Mutex::new(recibo_tx);
    let _restante = agendador.register("restante", move |_| {
        let _ = recibo_tx.lock().unwrap().send(());
    });
    receber(&recibos);
    esperar_ocupadas(&agendador, 0);
    agendador.tick();
    receber(&recibos);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[test]
fn nada_roda_antes_da_ativacao() {
    let agendador = Agendador::parado();
    let runs = Arc::new(AtomicUsize::new(0));
    let (rodou_tx, rodou) = mpsc::channel::<()>();
    let rodou_tx = Mutex::new(rodou_tx);
    let contador = runs.clone();
    let _vence = agendador.register("vence", move |_| {
        contador.fetch_add(1, Ordering::SeqCst);
        let _ = rodou_tx.lock().unwrap().send(());
    });
    agendador.tick();
    agendador.tick();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    agendador.ativar();
    receber(&rodou);
    assert!(runs.load(Ordering::SeqCst) >= 1);
}

#[test]
fn aviso_de_vencimento_so_vale_sem_escrita_no_meio_e_por_dez_minutos() {
    let hint = DueHint::default();
    assert!(!hint.is_idle(0));
    let lida = hint.version();
    hint.record(lida, 1_000, 0);
    assert!(hint.is_idle(999));
    assert!(!hint.is_idle(1_000));
    // Uma escrita entre a leitura e o registro descarta o aviso.
    let lida = hint.version();
    hint.invalidate();
    hint.record(lida, 5_000, 10);
    assert!(!hint.is_idle(20));
    // O aviso velho deixa de valer mesmo sem invalidação.
    let lida = hint.version();
    hint.record(lida, i64::MAX, 0);
    assert!(hint.is_idle(DUE_HINT_MAX_AGE_MS - 1));
    assert!(!hint.is_idle(DUE_HINT_MAX_AGE_MS));
}

#[test]
fn conferencia_ociosa_da_agenda_nao_rele_o_arquivo() {
    use crate::agenda::{self, Agendado};
    let dir = std::env::temp_dir().join(format!("rizoma-agendador-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(agenda::FILE);
    let hora = 3_600_000_i64;
    let agora = Arc::new(Mutex::new(10 * hora));
    // A cada 60 minutos, rodou agora: a próxima é daqui a uma hora.
    let item = Agendado { id: "a1".into(), thread: "t".into(), prompt: "resumo".into(), every_minutes: 60, last_ms: 10 * hora, enabled: true, ..Default::default() };
    agenda::save(&path, &[item.clone()]).unwrap();
    let disparos = Arc::new(Mutex::new(Vec::new()));
    let (relogio, recebidos) = (agora.clone(), disparos.clone());
    let fonte = crate::agendador::fonte_da_agenda(dir.clone(), 0, move || *relogio.lock().unwrap(), move |d| recebidos.lock().unwrap().push(d.item.id));
    let cancelado = crate::agendador::Cancelado::default();
    fonte(&cancelado);
    assert!(disparos.lock().unwrap().is_empty());

    // Alguém regrava a lista com a mesma data de arquivo: a conferência confia no aviso e não lê.
    let antes = std::fs::metadata(&path).unwrap().modified().unwrap();
    agenda::save(&path, &[Agendado { last_ms: 0, ..item.clone() }]).unwrap();
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(antes).unwrap();
    *agora.lock().unwrap() = 10 * hora + 60_000;
    fonte(&cancelado);
    assert!(disparos.lock().unwrap().is_empty());

    // A escrita que muda a data invalida o aviso e a automação atrasada dispara.
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(antes + Duration::from_secs(2)).unwrap();
    fonte(&cancelado);
    assert_eq!(*disparos.lock().unwrap(), ["a1"]);
    let _ = std::fs::remove_dir_all(&dir);
}
