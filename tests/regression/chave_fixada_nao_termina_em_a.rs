// Chave de fixação corrompida ou fora de ordem não gera o meio.
use crate::contratos::copia_ordenada::copy_sorted;
use crate::contratos::ordem_fixacao::{generate_spread_pin_order_keys, pin_order_key_between, top_of_pinned_run_order_key};
use crate::contratos::plano_proposto::{proposed_plan_title, strip_displayed_plan_markdown};
use crate::contratos::png_extraido::extract_png;

#[test]
fn meio_topo_e_espalhamento() {
    assert_eq!(pin_order_key_between(None, None).as_deref(), Some("n"));
    assert_eq!(pin_order_key_between(None, Some("n")).as_deref(), Some("h"));
    assert_eq!(pin_order_key_between(Some("na"), None), None);
    assert_eq!(pin_order_key_between(Some("n"), Some("h")), None);
    assert_eq!(top_of_pinned_run_order_key([Some("n"), None, Some("z")]).as_deref(), Some("h"));
    assert_eq!(generate_spread_pin_order_keys(1), vec!["nb".to_owned()]);
}

#[test]
fn copia_nao_mexe_na_lista() {
    let values = vec![3, 1, 2];
    assert_eq!(copy_sorted(&values, |a, b| a.cmp(b)), vec![1, 2, 3]);
    assert_eq!(values, vec![3, 1, 2]);
}

#[test]
fn plano_tira_o_titulo_e_o_summary() {
    assert_eq!(proposed_plan_title("#  Ship it\nbody").as_deref(), Some("Ship it"));
    assert_eq!(strip_displayed_plan_markdown("# Ship it\n\n## Summary\n\nDo the thing\n"), "Do the thing");
    assert_eq!(strip_displayed_plan_markdown("plain"), "plain");
}

#[test]
fn png_ignora_aviso_antes_da_assinatura() {
    let mut bytes = b"warning\n".to_vec();
    bytes.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    bytes.extend_from_slice(&0u32.to_be_bytes());
    bytes.extend_from_slice(b"IEND");
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    bytes.extend_from_slice(b"TAIL");
    let png = extract_png(&bytes).expect("png");
    assert!(png.starts_with(&[137, 80, 78, 71]));
    assert!(png.ends_with(b"IEND\0\0\0\0"));
    assert!(extract_png(b"nope").is_none());
}
