// Bug: consulta de cursor que fechava uma leitura do PTY ficava na cauda e era contada (e respondida) de novo.
use super::*;

#[test]
fn consulta_no_fim_da_leitura_e_contada_uma_vez_so() {
    for (consulta, esperado) in [(&b"\x1b[6n"[..], (1, 0)), (&b"\x1b[?6n"[..], (0, 1))] {
        let mut tail = Vec::new();
        assert_eq!(cursor_report_queries(&mut tail, consulta), esperado);
        assert_eq!(cursor_report_queries(&mut tail, b"abc"), (0, 0), "{consulta:?} respondida duas vezes");
        assert_eq!(cursor_report_queries(&mut tail, b""), (0, 0));
    }
}

#[test]
fn consulta_partida_em_qualquer_ponto_e_contada_uma_vez() {
    for (consulta, esperado) in [(&b"\x1b[6n"[..], (1, 0)), (&b"\x1b[?6n"[..], (0, 1))] {
        let texto = [b"PS> ".as_slice(), consulta, b" fim"].concat();
        for corte in 0..=texto.len() {
            let mut tail = Vec::new();
            let a = cursor_report_queries(&mut tail, &texto[..corte]);
            let b = cursor_report_queries(&mut tail, &texto[corte..]);
            assert_eq!((a.0 + b.0, a.1 + b.1), esperado, "cortada em {corte}");
        }
        let mut tail = Vec::new();
        let mut total = (0, 0);
        for byte in &texto {
            let n = cursor_report_queries(&mut tail, std::slice::from_ref(byte));
            total = (total.0 + n.0, total.1 + n.1);
        }
        assert_eq!(total, esperado, "um byte por leitura");
    }
}
