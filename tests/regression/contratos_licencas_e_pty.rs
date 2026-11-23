// Manifesto de licenças de terceiros e adaptador de PTY (porte do thirdPartyLicenses.test.ts e do PtyAdapter.ts).
use crate::contratos::licencas_e_pty::*;
use serde_json::json;

fn entradas() -> serde_json::Value {
    json!([
        {"bundles": ["web"], "kind": "package", "license": "MIT", "name": "react", "noticeText": "React license", "sourceUrl": "https://react.dev", "version": "19.2.6"},
        {"bundles": ["assets", "mobile"], "kind": "custom", "license": "CC-BY-4.0", "name": "sample-icons", "noticeText": "Icon notice", "sourceUrl": null, "version": null}
    ])
}

#[test]
fn manifesto_de_licencas_recusa_link_inseguro_e_repetido() {
    let ok = decode_third_party_license_manifest(&json!({"schemaVersion": 1, "entries": entradas()})).unwrap();
    assert_eq!(ok.len(), 2);
    let mut ruim = entradas();
    ruim[0]["sourceUrl"] = json!("javascript:alert(1)");
    let e = decode_third_party_license_manifest(&json!({"schemaVersion": 1, "entries": ruim})).unwrap_err();
    assert!(e.contains("formato inválido"), "{e}");
    let rep = json!({"schemaVersion": 1, "entries": [entradas()[0].clone(), entradas()[0].clone()]});
    assert!(decode_third_party_license_manifest(&rep).unwrap_err().contains("repetida"));
    assert!(decode_third_party_license_manifest(&json!({"schemaVersion": 2, "entries": []})).unwrap_err().contains("sem suporte"));
    let sem_pacote = json!({"schemaVersion": 1, "entries": [{"bundles": [], "kind": "package", "license": "MIT", "name": "x", "noticeText": "", "sourceUrl": null, "version": null}]});
    assert!(decode_third_party_license_manifest(&sem_pacote).is_err());
}

#[test]
fn licencas_filtro_rotulos_e_chave() {
    let es = decode_third_party_license_manifest(&json!({"schemaVersion": 1, "entries": entradas()})).unwrap();
    assert_eq!(filter_third_party_license_entries(&es, "  ").len(), 2);
    assert_eq!(filter_third_party_license_entries(&es, "MIT 19").iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["react"]);
    assert_eq!(filter_third_party_license_entries(&es, "mobile cc-by").iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["sample-icons"]);
    assert_eq!(format_license_bundles(&["assets".into(), "ios".into(), "extra".into()]), "Recursos, iOS, extra");
    let mut a = es[0].clone();
    a.name = "a:1".into();
    a.version = None;
    let mut b = es[0].clone();
    b.name = "a".into();
    b.version = Some("1:custom".into());
    assert_ne!(third_party_license_entry_key(&a), third_party_license_entry_key(&b));
    let k = third_party_license_entry_key(&es[1]);
    assert_eq!(k, "%5B%22custom%22%2C%22sample-icons%22%2Cnull%5D");
    assert_eq!(find_third_party_license_entry(&es, &k).unwrap().name, "sample-icons");
}

#[test]
fn pty_erro_e_entrada_binaria() {
    let e = ErroAberturaPty { adapter: "portable-pty".into(), shell: Some("pwsh".into()), attempted_shells: vec!["pwsh".into(), "cmd".into()] };
    assert_eq!(e.to_string(), "Não foi possível abrir o processo do PTY 'pwsh' com portable-pty. Shells tentados: pwsh, cmd.");
    let e = ErroAberturaPty { adapter: "x".into(), shell: None, attempted_shells: vec![] };
    assert_eq!(e.to_string(), "Não foi possível abrir o processo do PTY com x.");
    assert_eq!(pty_input("\u{00ff}\u{0001}", true), vec![0xff, 0x01]);
    assert_eq!(pty_input("é", false), "é".as_bytes());
}
