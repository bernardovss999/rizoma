// Índice fora da tabela de ids (mergedId) tem de falhar; número internado volta igual.
use serde_json::{json, Value};

use crate::contratos::tabela_ids::{decode_id_table, encode_id_table, RecordContainer};

fn page() -> Value {
    json!({
        "rows": [
            {"id": "row:a", "count": 7, "parentIds": ["row:b"], "item": {"ownerId": "row:b", "legacyId": 3}},
            {"id": "row:b", "count": 3, "parentIds": [], "item": {"ownerId": null, "legacyId": 0}}
        ]
    })
}

#[test]
fn indice_fora_da_tabela_de_ids() {
    let mut marked = page();
    marked.as_object_mut().unwrap().insert("idTable".into(), Value::Bool(true));
    let mut wire = encode_id_table(&marked, RecordContainer::Root);
    decode_id_table(&mut wire, RecordContainer::Root).unwrap();
    assert_eq!(wire, page());
    decode_id_table(&mut wire, RecordContainer::Root).unwrap();
    assert_eq!(wire, page());

    let mut t3_wire = json!({
        "rows": [
            {"id": 0, "count": 7, "parentIds": [1], "item": {"ownerId": 1, "legacyId": 2}},
            {"id": 1, "count": 3, "parentIds": [], "item": {"ownerId": null, "legacyId": 3}}
        ],
        "ids": ["row:a", "row:b", 3, 0]
    });
    decode_id_table(&mut t3_wire, RecordContainer::Root).unwrap();
    assert_eq!(t3_wire, page());

    let mut broken = json!({
        "rows": [{"id": 0, "count": 1, "parentIds": [], "mergedId": 5, "item": {"ownerId": null, "legacyId": 0}}],
        "ids": ["row:a"]
    });
    let err = decode_id_table(&mut broken, RecordContainer::Root).unwrap_err();
    assert!(err.contains("mergedId"), "{err}");

    let plain = page();
    assert_eq!(encode_id_table(&plain, RecordContainer::Root), plain);
}

#[test]
fn forma_plana_sem_marcador_nao_mexe_no_objeto() {
    let plain = page();
    let mut round = plain.clone();
    decode_id_table(&mut round, RecordContainer::Root).unwrap();
    assert_eq!(round, plain);
}
