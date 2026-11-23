// O aviso de limite de uso passa a dizer "Reiniciou às 15:00" quando o horário já passou (T3 #39889).
use crate::t3::estado_conversa::{banner_limite, Recuperacao};

const H15: u64 = 15 * 3_600_000;

#[test]
fn antes_e_depois_do_reset() {
    let parado = H15 - 3_600_000;
    let antes = banner_limite(true, Some(H15), parado, H15 - 3 * 60_000, false, None, false).unwrap();
    assert_eq!(antes.descricao, "Reinicia em 15:00");
    let depois = banner_limite(true, Some(H15), parado, H15 + 14 * 60_000, false, None, false).unwrap();
    assert_eq!(depois.descricao, "Reiniciou às 15:00");
}

#[test]
fn retomada_marcada_tambem_vai_para_o_passado() {
    let parado = H15 - 3_600_000;
    let rec = Recuperacao { turno: "limite".into(), reset_ms: H15, auto: true, soneca: false };
    assert_eq!(banner_limite(true, Some(H15), parado, H15 - 60_000, false, Some(&rec), false).unwrap().descricao, "Retoma em 15:00");
    assert_eq!(banner_limite(true, Some(H15), parado, H15 + 60_000, false, Some(&rec), false).unwrap().descricao, "Reiniciou às 15:00");
}
