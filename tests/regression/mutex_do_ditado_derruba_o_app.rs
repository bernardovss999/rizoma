// Ditado: `lock().unwrap()` na thread da janela derrubava o app se uma thread dava pânico com o cadeado, e `lock()` esperava
// um trabalho em segundo plano que segurava o motor.
use crate::desktop::carga_bg::{com_prazo, tentar, trava};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[test]
fn cadeado_envenenado_nao_derruba_e_cadeado_ocupado_nao_espera() {
    let m = Arc::new(Mutex::new(7));
    let m2 = m.clone();
    let _ = std::thread::spawn(move || {
        let _g = m2.lock().unwrap();
        panic!("transcrição deu pânico com o cadeado");
    })
    .join();
    assert!(m.is_poisoned());
    assert_eq!(*trava(&m), 7, "o valor que ficou continua acessível");
    assert_eq!(tentar(&m).map(|g| *g), Some(7));
    // Outro trabalho segura o cadeado por um tempo: o quadro não espera.
    let ocupado = Arc::new(Mutex::new(1));
    let (preso, solto) = (ocupado.clone(), std::sync::mpsc::channel::<()>());
    let (avisa, espera) = std::sync::mpsc::channel::<()>();
    let t = std::thread::spawn(move || {
        let _g = preso.lock().unwrap();
        avisa.send(()).unwrap();
        let _ = solto.1.recv_timeout(Duration::from_secs(10));
    });
    espera.recv().unwrap();
    let ini = Instant::now();
    assert!(tentar(&ocupado).is_none(), "ocupado: tenta no próximo quadro");
    assert!(ini.elapsed() < Duration::from_millis(500));
    solto.0.send(()).unwrap();
    t.join().unwrap();
}

#[test]
fn colar_com_prazo_nao_espera_a_area_de_transferencia_lenta() {
    let ini = Instant::now();
    let r = com_prazo(Duration::from_millis(100), || {
        std::thread::sleep(Duration::from_secs(3));
        1
    });
    assert!(r.is_none());
    assert!(ini.elapsed() < Duration::from_secs(2), "o prazo valeu: {:?}", ini.elapsed());
    assert_eq!(com_prazo(Duration::from_secs(5), || 2), Some(2), "trabalho rápido devolve na hora");
}
