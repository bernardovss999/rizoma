// Em 19/11 o Rizoma caiu com "failed printing to stdout (os error 232)": `println!` entra em pânico quando a saída foi fechada.
use std::io::{self, Write};

struct SaidaFechada;

impl Write for SaidaFechada {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from_raw_os_error(232))
    }
    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::from_raw_os_error(232))
    }
}

#[test]
fn escrever_em_saida_fechada_nao_entra_em_panico() {
    crate::say_to(&mut SaidaFechada, "Rizoma 0.0.0");
}

#[test]
fn codigo_do_app_nao_usa_println() {
    let main = include_str!("../../src/main.rs");
    let app = main.split("#[cfg(test)]").next().unwrap_or(main);
    for (n, line) in app.lines().enumerate() {
        let code = line.trim_start();
        assert!(
            !(code.starts_with("println!(") || code.starts_with("print!(")),
            "main.rs:{} usa println!/print!, que entra em pânico com a saída fechada",
            n + 1
        );
    }
}
