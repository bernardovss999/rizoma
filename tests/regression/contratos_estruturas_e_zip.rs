// Zip da prévia, LRU, cor, texto de busca, armazém adiado, traceId, colar texto, ref base e concorrência por chave.
use crate::contratos::colar_e_refs::*;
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

