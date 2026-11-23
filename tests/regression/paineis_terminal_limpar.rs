// Terminal "Limpar": sessão real (PTY com cmd.exe) mostra o eco do comando e, depois de limpar, a tela fica sem ele.
use std::time::{Duration, Instant};

fn texto_da_tela(s: &crate::term::Session) -> String {
    let f = s.screen_frame();
    f.cells.iter().map(|c| if c.text.is_empty() { " " } else { c.text.as_str() }).collect()
}

fn esperar(s: &crate::term::Session, quer_presente: bool, marca: &str) -> bool {
    let fim = Instant::now() + Duration::from_secs(15);
    while Instant::now() < fim {
        if texto_da_tela(s).contains(marca) == quer_presente {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

#[test]
fn limpar_apaga_a_tela_da_sessao_real() {
    let dir = std::env::temp_dir();
    let s = crate::term::start_session_with(Some("cmd.exe".into()), &dir, || {}).expect("abre o cmd");
    s.send_line("echo MARCA_PARA_LIMPAR");
    assert!(esperar(&s, true, "MARCA_PARA_LIMPAR"), "o eco aparece na tela");
    assert!(s.clear());
    assert!(esperar(&s, false, "MARCA_PARA_LIMPAR"), "depois de limpar o texto sumiu");
    s.kill();
}
